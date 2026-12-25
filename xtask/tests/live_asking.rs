//! Tests for what a check makes of answers, errors, and warnings.

use std::{cell::RefCell, future::pending, time::Duration};

use playhound::{AppDetails, AppId, Error, Result as StoreResult};
use playhound_xtask::live::{
    asking::{
        CHECK_LIMIT, Checked, Stop, ask_details, ask_lists, ask_most, ask_pages, ask_part, choose,
        finish, limited, needs, part,
    },
    outcome::{Break, Obstacle},
    subjects::Charts,
    warnings::{Seen, Warnings},
};
use serde_json::json;
use tracing_subscriber::layer::SubscriberExt;

fn gone() -> Error {
    Error::RpcStatus {
        operation: "events",
        code: 5,
    }
}

fn refused() -> Error {
    Error::HttpStatus { status: 500 }
}

fn keys(breaks: &[Break]) -> String {
    let keys = breaks.iter().map(|problem| problem.key.as_str());
    keys.collect::<Vec<_>>().join(" ")
}

fn blocked<T>() -> Checked<T> {
    Err(Stop::Obstacle(Obstacle::Refused(500)))
}

fn broken(problem: &str) -> Break {
    Break::new("a", problem, "something", "nothing")
}

/// Asks for most of the answers and returns their number and the problems.
async fn most(answers: Vec<StoreResult<u8>>) -> Checked<(Option<usize>, String)> {
    let mut problems = Vec::new();
    let found = ask_most("a", "part", &mut problems, answers, async |answer| answer).await?;
    Ok((found.map(|found| found.len()), keys(&problems)))
}

/// Asks for lists of the given lengths, which need `min` entries. Returns the
/// lengths of those that came and the problems.
async fn lists(answers: Vec<StoreResult<usize>>, min: usize) -> Checked<(Vec<usize>, String)> {
    let mut problems = Vec::new();
    let subjects = (answers, min);
    let found = ask_lists("a", "error", &mut problems, subjects, async |answer| {
        Ok(vec!["entry"; answer?])
    })
    .await?;
    Ok((found.iter().map(Vec::len).collect(), keys(&problems)))
}

#[tokio::test]
async fn the_majority_of_the_answers_decides() {
    let one_of_three = vec![Ok(1), Err(gone()), Ok(1)];
    assert_eq!(most(one_of_three).await, Ok((Some(2), String::new())));
    let two_of_three = vec![Err(gone()), Err(gone()), Ok(1)];
    assert_eq!(most(two_of_three).await, Ok((None, "a.part".into())));
    assert_eq!(most(vec![Ok(1), Err(refused())]).await, blocked());
}

#[tokio::test]
async fn lists_are_asked_for_until_three_are_long_enough() {
    let answers = || vec![Ok(0), Ok(2), Ok(1), Err(gone()), Ok(3), Ok(2), Ok(9)];
    let none = String::new();
    assert_eq!(
        lists(answers(), 1).await,
        Ok((vec![0, 2, 1, 3], none.clone()))
    );
    assert_eq!(lists(answers(), 2).await, Ok((vec![0, 2, 1, 3, 2], none)));
}

#[tokio::test]
async fn errors_for_lists_count_unless_more_lists_have_entries() {
    let error = || Ok::<_, Stop>("a.error".to_owned());
    let more_lists = vec![Err(gone()), Ok(1), Ok(0), Ok(1)];
    assert_eq!(
        lists(more_lists, 1).await,
        Ok((vec![1, 0, 1], String::new()))
    );
    for answers in [
        vec![Err(gone()), Ok(1)],
        // An empty list proves nothing.
        vec![Ok(0), Err(gone()), Ok(0), Ok(1)],
        vec![Err(gone()), Err(gone())],
    ] {
        assert_eq!(lists(answers, 1).await.map(|(_, keys)| keys), error());
    }
    assert_eq!(lists(vec![Ok(0)], 1).await, Ok((vec![0], String::new())));
    assert_eq!(lists(vec![Ok(1), Err(refused())], 1).await, blocked());
}

#[test]
fn a_part_of_a_check_can_fail_alone() {
    let mut problems = Vec::new();
    assert_eq!(ask_part("a", "one", &mut problems, Ok(1)), Ok(Some(1)));
    let answer = Err::<u8, _>(gone());
    assert_eq!(ask_part("a", "two", &mut problems, answer), Ok(None));
    let subjects = choose::<u8>("a", &[], 3, 0);
    assert_eq!(part(&mut problems, subjects), Ok(None));
    assert_eq!(keys(&problems), "a.two a.subjects");
    let answer = Err::<u8, _>(refused());
    assert_eq!(ask_part("a", "three", &mut problems, answer), blocked());
}

#[test]
fn data_without_a_fitting_subject_is_a_break_and_no_data_is_not() {
    let problem = Break::new("a", "subjects", "a fitting record", "none");
    assert_eq!(choose::<u8>("a", &[], 3, 0), Err(Stop::Break(problem)));
    let missing = Err(Stop::Obstacle(Obstacle::Needs("apps")));
    assert_eq!(needs(None::<u8>, "apps"), missing);
    assert_eq!(choose("a", &[1, 2, 3], 1, 1), Ok(vec![2]));
}

fn ids(count: usize) -> Vec<AppId> {
    (0..count)
        .map(|index| AppId::new(format!("com.example.app{index}")).unwrap())
        .collect()
}

fn details(app_id: &AppId, from_web_page: bool) -> AppDetails {
    serde_json::from_value(json!({
        "app_id": app_id, "title": "Example App", "store_url": "https://example.invalid/x",
        "comments": [], "from_web_page": from_web_page
    }))
    .unwrap()
}

/// Loads details with an answer for each index. Returns the number of details,
/// the problem, and the sizes of the batches.
async fn load(
    count: usize,
    answer: impl Fn(usize, &AppId) -> StoreResult<AppDetails>,
) -> (Checked<(usize, String)>, Vec<usize>) {
    let batches = RefCell::new(Vec::new());
    let app_ids = ids(count);
    let found = ask_details("apps", &app_ids, async |batch: &[AppId]| {
        batches.borrow_mut().push(batch.len());
        let answers = batch.iter().enumerate();
        Ok(answers.map(|(index, id)| answer(index, id)).collect())
    });
    let found = found.await.map(|(details, fallback)| {
        let fallback = fallback.map_or_else(String::new, |problem| problem.key);
        (details.len(), fallback)
    });
    (found, batches.into_inner())
}

#[tokio::test]
async fn details_from_the_call_are_loaded_in_batches() {
    let (found, batches) = load(120, |_, id| Ok(details(id, false))).await;
    assert_eq!(found, Ok((120, String::new())));
    assert_eq!(batches, [50, 50, 20]);
}

#[tokio::test]
async fn one_refused_application_in_ten_is_no_fallback() {
    let (found, _) = load(50, |index, id| Ok(details(id, index < 5))).await;
    assert_eq!(found, Ok((50, String::new())));
    let (found, batches) = load(120, |index, id| Ok(details(id, index < 6))).await;
    assert_eq!(found, Ok((50, "apps.fallback".into())));
    // More batches would cost one page for each application.
    assert_eq!(batches, [50]);
}

#[tokio::test]
async fn one_missing_application_in_ten_is_no_break() {
    let answer = |missing: usize| {
        move |index: usize, id: &AppId| {
            if index < missing {
                return Err(gone());
            }
            Ok(details(id, false))
        }
    };
    assert_eq!(load(50, answer(5)).await.0, Ok((45, String::new())));
    let (found, _) = load(50, answer(6)).await;
    assert!(matches!(found, Err(Stop::Break(problem)) if problem.key == "apps.error"));
    let (found, batches) = load(120, answer(50)).await;
    assert!(matches!(found, Err(Stop::Break(problem)) if problem.key == "apps.error"));
    assert_eq!(batches, [50]);
}

#[tokio::test]
async fn a_blocked_details_page_ends_the_check() {
    let (found, _) = load(50, |_, _| Err(refused())).await;
    assert_eq!(found, blocked());
}

/// Reads the pages of four applications of each kind, except those that `is_bad`
/// names. Returns the applications that came and the problems.
async fn read_pages(
    round: usize,
    has_paid_chart: bool,
    kinds: &[&str],
    is_bad: impl Fn(&str) -> bool,
) -> (String, String) {
    let app = |kind: &str, index: usize| {
        let id = AppId::new(format!("com.example.{kind}{index}")).unwrap();
        let mut app = details(&id, false);
        app.overview.is_free = Some(kind != "paid");
        app.genre_id = Some(if kind == "game" { "GAME_WORD" } else { "TOOLS" }.into());
        app
    };
    let apps = kinds
        .iter()
        .flat_map(|kind| (0..4).map(|index| app(kind, index)))
        .collect::<Vec<_>>();
    let chart = vec![app("app", 0).overview];
    let charts = Charts {
        free: [chart.clone(), chart.clone()],
        paid: [if has_paid_chart { chart } else { Vec::new() }, Vec::new()],
        ..Charts::default()
    };
    let mut problems = Vec::new();
    let from = (apps.as_slice(), &charts, round);
    let pairs = ask_pages("page", &mut problems, from, async |id: &AppId| {
        if is_bad(id.as_str().trim_start_matches("com.example.")) {
            Err(gone())
        } else {
            Ok(details(id, true))
        }
    });
    let found = pairs.await.unwrap().into_iter().map(|(call, page)| {
        assert_eq!(call["app_id"], page["app_id"]);
        assert_eq!(page["from_web_page"], true);
        let id = call["app_id"].as_str().unwrap();
        id.trim_start_matches("com.example.").to_owned()
    });
    (found.collect::<Vec<_>>().join(" "), keys(&problems))
}

#[tokio::test]
async fn the_majority_of_each_kind_of_page_must_be_readable() {
    let kinds = ["app", "game", "paid"];
    let all = "app0 app1 app2 game0 game1 game2 paid0 paid1 paid2";
    let (found, problems) = read_pages(0, true, &kinds, |_| false).await;
    assert_eq!((found.as_str(), problems.as_str()), (all, ""));
    let (_, problems) = read_pages(0, true, &kinds, |id| id == "paid0").await;
    assert_eq!(problems, "");
    let (found, problems) = read_pages(0, true, &kinds, |id| id.starts_with("paid")).await;
    assert_eq!(found, "app0 app1 app2 game0 game1 game2");
    assert_eq!(problems, "page.paid");
    // The next round reads others.
    let (found, _) = read_pages(1, true, &kinds, |id| !id.starts_with("app")).await;
    assert_eq!(found, "app3 app0 app1");
}

#[tokio::test]
async fn a_kind_without_applications_is_a_break_unless_its_chart_is_missing() {
    let (found, problems) = read_pages(0, true, &["app", "game"], |_| false).await;
    assert_eq!(found, "app0 app1 app2 game0 game1 game2");
    assert_eq!(problems, "page.paid.subjects");
    let (_, problems) = read_pages(0, false, &["app", "game"], |_| false).await;
    assert_eq!(problems, "");
}

fn refused_call(error: &Error) -> Seen {
    let warnings = Warnings::default();
    let subscriber = tracing_subscriber::registry().with(warnings.clone());
    tracing::subscriber::with_default(subscriber, || {
        let message = "falling back to the details pages";
        tracing::warn!(target: "playhound::operation", operation = "app", %error, "{message}");
    });
    warnings.take()
}

#[test]
fn a_refused_call_is_reported_when_its_pages_are_out_of_reach() {
    for check in ["apps", "apps_kids", "search"] {
        let result = finish(check, blocked(), Vec::new(), &refused_call(&gone()));
        assert_eq!(keys(&result.breaks), format!("{check}.fallback"));
        // The next round still needs to know.
        assert_eq!(result.obstacle, Some(Obstacle::Refused(500)));

        let result = finish(check, blocked(), Vec::new(), &refused_call(&refused()));
        assert_eq!(result.breaks, []);
        assert_eq!(result.obstacle, Some(Obstacle::Refused(500)));
    }
}

#[test]
fn a_refused_call_is_reported_when_its_pages_are_broken_too() {
    let end = |check: &str| {
        let end = Err(Stop::Break(broken("error")));
        keys(&finish(check, end, Vec::new(), &refused_call(&gone())).breaks)
    };
    assert_eq!(end("apps"), "a.error apps.fallback");
    assert_eq!(end("app"), "a.error app.fallback");
}

#[test]
fn warnings_are_added_to_the_breaks_of_a_check() {
    let warnings = refused_call(&gone());
    assert!(finish("apps", Ok(()), Vec::new(), &warnings).passed());
    let result = finish("app", Ok(()), vec![broken("x")], &warnings);
    assert_eq!(keys(&result.breaks), "a.x app.fallback");
    assert_eq!(result.obstacle, None);
}

#[tokio::test(start_paused = true)]
async fn a_check_cannot_take_longer_than_its_limit() {
    let too_slow = Err(Stop::Obstacle(Obstacle::TooSlow));
    assert_eq!(limited(pending()).await, too_slow);
    let nearly = async {
        tokio::time::sleep(CHECK_LIMIT.saturating_sub(Duration::from_secs(1))).await;
        Ok(())
    };
    assert_eq!(limited(nearly).await, Ok(()));
}

#[test]
fn breaks_from_before_an_obstacle_are_kept() {
    let result = finish("list", blocked(), vec![broken("x")], &Seen::default());
    assert_eq!(keys(&result.breaks), "a.x");
    assert_eq!(result.obstacle, Some(Obstacle::Refused(500)));
}
