//! Tests of the checks themselves, against a store without a network.

#[path = "support/google.rs"]
mod google;

use std::sync::atomic::{AtomicUsize, Ordering};

use playhound::{Error, Result as StoreResult};
use playhound_xtask::live::{
    checks::{self, Checks},
    rounds::{self, Outcome},
    warnings::Warnings,
};
use serde_json::{Value, json};
use tracing_subscriber::layer::SubscriberExt;

use google::{Answer, Google, Kind, put};

/// Runs all rounds. The pauses take no time, because the runtime skips them.
fn play<C, R>(google: Google<C, R>) -> Outcome
where
    C: Fn(Kind<'_>, &mut Value) + Send + Sync + 'static,
    R: Fn(usize, &str) -> Option<Answer> + Send + Sync + 'static,
{
    let warnings = Warnings::default();
    let subscriber = tracing_subscriber::registry().with(warnings.clone());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .unwrap();
    tracing::subscriber::with_default(subscriber, || {
        let mut checks = Checks::new(google.client(), warnings);
        runtime.block_on(rounds::run(&checks::names(), &mut checks))
    })
}

fn no_change(_: Kind<'_>, _: &mut Value) {}

fn no_other_answer(_: usize, _: &str) -> Option<Answer> {
    None
}

/// Runs the checks after a change of the records.
fn changed(change: impl Fn(Kind<'_>, &mut Value) + Send + Sync + 'static) -> Outcome {
    play(Google {
        change,
        replace: no_other_answer,
    })
}

/// Runs the checks with other answers to some requests.
fn replaced(replace: impl Fn(usize, &str) -> Option<Answer> + Send + Sync + 'static) -> Outcome {
    play(Google {
        change: no_change,
        replace,
    })
}

fn status(status: u16) -> (u16, String) {
    (status, String::new())
}

fn keys(outcome: &Outcome) -> Vec<&str> {
    outcome.breaks.iter().map(|b| b.key.as_str()).collect()
}

/// Whether a request asks for this chart.
fn is_chart(name: &str, collection: &str) -> bool {
    name.starts_with("vyAe2") && name.contains(collection)
}

/// Removes a field of a record.
fn remove(record: &mut Value, path: &[usize]) {
    put(record, path, Value::Null);
}

#[test]
fn a_store_without_a_fault_passes_in_one_round() {
    let outcome = replaced(no_other_answer);
    assert_eq!(keys(&outcome), [""; 0]);
    assert_eq!(outcome.passed, checks::names());
    assert_eq!(outcome.rounds, 1);
}

/// Runs a test for many numbers at the same time, because each one plays a whole
/// check.
fn for_each(numbers: std::ops::RangeInclusive<usize>, test: impl Fn(usize) + Sync) {
    let (first, last) = numbers.into_inner();
    let next = AtomicUsize::new(first);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    if number > last {
                        break;
                    }
                    test(number);
                }
            });
        }
    });
}

/// Makes the answer to a request that fails.
type Failure = fn() -> StoreResult<(u16, String)>;

#[test]
fn one_failed_request_is_no_break_whichever_it_is() {
    let failures: [Failure; 3] = [
        || Ok(status(500)),
        || Ok(status(429)),
        || {
            Err(Error::Transport {
                message: "lost".into(),
            })
        },
    ];
    // A round has fewer requests.
    let requests = 120;
    for_each(0..=failures.len() * requests - 1, |index| {
        let failure = failures[index % failures.len()];
        let failed = index / failures.len() + 1;
        let outcome = replaced(move |number, _| (number == failed).then(|| Some(failure())));
        let case = format!("request {failed}: {:?}", failure());
        assert_eq!(keys(&outcome), [""; 0], "{case}");
        assert_eq!(outcome.unfinished, [], "{case}");
    });
}

#[test]
fn a_moved_field_of_games_is_found_although_a_chart_failed_once() {
    for_each(1..=10, |failed| {
        let outcome = play(Google {
            change: |kind: Kind<'_>, record: &mut Value| {
                if kind == Kind::Details {
                    remove(record, &[118]);
                }
            },
            replace: move |number, _: &str| (number == failed).then(|| Some(Ok(status(500)))),
        });
        let expected = [
            // The page still has them.
            "app_page.tags",
            "apps.tags.category",
            "apps.tags.id",
            "apps.tags.name",
            "apps.tags.store_url",
        ];
        assert_eq!(keys(&outcome), expected, "request {failed}");
    });
}

#[test]
fn a_field_that_moved_on_all_cards_is_found_in_every_kind_of_list() {
    let outcome = changed(|kind, card| {
        if matches!(kind, Kind::Card(_)) {
            remove(card, &[1]);
        }
    });
    let lists = [
        "developer_apps",
        "home.phone",
        "home.tv",
        "list",
        "promotion",
        "search",
        "search_page",
        "similar",
    ];
    assert_eq!(keys(&outcome), lists.map(|list| format!("{list}.icon_url")));
}

#[test]
fn a_field_that_moved_on_the_details_page_only_is_found() {
    let outcome = changed(|kind, record| {
        if kind == Kind::Page {
            remove(record, &[73]);
        }
    });
    assert_eq!(keys(&outcome), ["app_page.summary"]);
}

#[test]
fn moved_fields_of_the_other_records_are_found() {
    let find = |changed_kind: Kind<'static>, path: &'static [usize]| {
        let outcome = changed(move |kind, record| {
            if kind == changed_kind {
                remove(record, path);
            }
        });
        keys(&outcome).join(" ")
    };
    assert_eq!(
        find(Kind::Details, &[71]),
        "apps.signing_certificates.sha1 apps.signing_certificates.sha256"
    );
    assert_eq!(find(Kind::Review, &[10]), "reviews.app_version");
    assert_eq!(find(Kind::Version, &[10]), "review_history.app_version");
    assert_eq!(find(Kind::FoundReview, &[5]), "reviews.keyword.date");
    assert_eq!(find(Kind::Device, &[78]), "device_details.screenshot_urls");
}

#[test]
fn ratings_of_another_device_type_are_found() {
    let outcome = changed(|kind, record| {
        if kind == Kind::Device {
            remove(record, &[51, 5]);
        }
    });
    assert_eq!(keys(&outcome), ["device_details.own_ratings"]);
}

#[test]
fn a_keyword_that_google_ignores_is_found() {
    let outcome = changed(|kind, review| {
        if kind == Kind::FoundReview {
            put(review, &[4], json!("Text"));
        }
    });
    assert_eq!(keys(&outcome), ["reviews.keyword_filter"]);
}

#[test]
fn a_break_is_found_although_a_later_request_of_its_check_always_fails() {
    for failure in [500, 429] {
        let outcome = play(Google {
            change: |kind: Kind<'_>, card: &mut Value| {
                if matches!(kind, Kind::Card(_)) {
                    remove(card, &[1]);
                }
            },
            replace: move |_, name: &str| {
                is_chart(name, "movers").then(|| Some(Ok(status(failure))))
            },
        });
        assert!(keys(&outcome).contains(&"list.icon_url"), "{failure}");
    }
}

#[test]
fn a_chart_that_never_loads_is_the_only_break() {
    let outcome = replaced(|_, name| is_chart(name, "movers").then(|| Some(Ok(status(404)))));
    assert_eq!(keys(&outcome).len(), 1, "{:?}", keys(&outcome));
    assert!(keys(&outcome)[0].starts_with("list.application."));
}

#[test]
fn a_call_that_never_ends_is_found_although_it_is_the_control_request() {
    let outcome = replaced(|_, name| name.starts_with("vyAe2").then_some(None));
    assert_eq!(keys(&outcome), ["list.no_answer"]);
}

#[test]
fn one_card_without_a_title_in_many_charts_is_no_break() {
    // The same three charts have it in every round.
    let has_no_title = |app_ids: &'static [&'static str]| {
        changed(move |kind, card| {
            if matches!(kind, Kind::Card(app_id) if app_ids.contains(&app_id)) {
                remove(card, &[3]);
            }
        })
    };
    // Four promotions and two pages of search results share these.
    let outcome = has_no_title(&["com.example.promoted1"]);
    assert_eq!(keys(&outcome), [""; 0]);
    let three = &[
        "com.example.promoted1",
        "com.example.promoted2",
        "com.example.promoted3",
    ];
    let outcome = has_no_title(three);
    assert_eq!(
        keys(&outcome),
        ["promotion.skipping-card-without-required-identity"]
    );
}
