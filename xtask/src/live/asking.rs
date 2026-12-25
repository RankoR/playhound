//! How a check asks for data, and what it makes of answers, errors, and
//! warnings. The calls come from outside, so that tests need no connection.

use std::time::Duration;

use playhound::{AppDetails, AppId, Client, Error, Result as StoreResult};
use serde_json::Value;

use super::{
    outcome::{Break, CheckResult, Obstacle, describe},
    shares::{records, too_small_share},
    subjects::{Charts, fullest, is_game, is_paid, pick},
    warnings::Seen,
};

/// Longest time for one check.
pub const CHECK_LIMIT: Duration = Duration::from_secs(30 * 60);
/// Longest time for each of the two calls that ask whether Google still answers.
pub const CONTROL_LIMIT: Duration = Duration::from_secs(5 * 60);
/// Good answers after which [`ask_lists`] needs no more subjects.
const ENOUGH: usize = 3;
/// Applications in one details request of the library.
pub const BATCH: usize = Client::APPS_PER_REQUEST;
/// Share of the applications that must have details at all. Some of a chart can
/// be gone a moment later.
const MIN_ANSWERED: usize = 90;
/// Share of the applications that must come from the call and not from the page.
const MIN_DIRECT: usize = 90;

/// Why a check ended early.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Stop {
    /// The rest of the check makes no sense after this break.
    Break(Break),
    /// Google did not answer.
    Obstacle(Obstacle),
}

/// A value, or the reason why the check has to end. A check itself has no value:
/// it adds what it finds to a list that outlives it.
pub type Checked<T = ()> = Result<T, Stop>;

/// Decides what an error means.
#[must_use]
pub fn stop(check: &str, problem: &str, error: &Error) -> Stop {
    Obstacle::behind(error).map_or_else(
        || Stop::Break(Break::new(check, problem, "an answer", describe(error))),
        Stop::Obstacle,
    )
}

/// Takes an answer without which the check cannot go on.
///
/// # Errors
///
/// Every error ends the check.
pub fn ask<T>(check: &str, answer: StoreResult<T>) -> Checked<T> {
    answer.map_err(|error| stop(check, "error", &error))
}

/// Takes an answer that the rest of the check can do without. An error is added
/// to the problems, and there is no value then.
///
/// # Errors
///
/// An obstacle ends the check.
pub fn ask_part<T>(
    check: &str,
    problem: &str,
    problems: &mut Vec<Break>,
    answer: StoreResult<T>,
) -> Checked<Option<T>> {
    let answer = answer.map_err(|error| stop(check, problem, &error));
    part(problems, answer)
}

/// Goes on after a break in one part of a check: adds it to the problems, and
/// there is no value then.
///
/// # Errors
///
/// An obstacle ends the check.
pub fn part<T>(problems: &mut Vec<Break>, value: Checked<T>) -> Checked<Option<T>> {
    match value {
        Ok(value) => Ok(Some(value)),
        Err(Stop::Break(cause)) => {
            problems.push(cause);
            Ok(None)
        }
        Err(obstacle) => Err(obstacle),
    }
}

/// Takes data of another check.
///
/// # Errors
///
/// The check cannot run without the data.
pub fn needs<T>(data: Option<T>, source: &'static str) -> Checked<T> {
    data.ok_or(Stop::Obstacle(Obstacle::Needs(source)))
}

/// Takes the subjects of a round from all that fit.
///
/// # Errors
///
/// When there is data and nothing in it fits, a field that the choice needs is
/// broken.
pub fn choose<T: Clone>(check: &str, fitting: &[T], count: usize, round: usize) -> Checked<Vec<T>> {
    if fitting.is_empty() {
        let problem = Break::new(check, "subjects", "a fitting record", "none");
        return Err(Stop::Break(problem));
    }
    Ok(pick(fitting, count, round))
}

/// Sends one call for each subject until there are enough answers. Returns the
/// answers and the breaks behind the errors.
async fn ask_each<S, T>(
    (check, problem): (&str, &str),
    subjects: Vec<S>,
    call: impl AsyncFn(S) -> StoreResult<T>,
    is_enough: impl Fn(&[T]) -> bool,
) -> Checked<(Vec<T>, Vec<Break>)> {
    let mut answers = Vec::new();
    let mut failures = Vec::new();
    for subject in subjects {
        let answer = call(subject).await;
        answers.extend(ask_part(check, problem, &mut failures, answer)?);
        if is_enough(&answers) {
            break;
        }
    }
    Ok((answers, failures))
}

/// Sends one call for each subject. A few errors are normal, for example when an
/// application was removed. Without answers for the majority there is a problem
/// and no value.
///
/// # Errors
///
/// An obstacle ends the check.
pub async fn ask_most<S, T>(
    check: &str,
    problem: &str,
    problems: &mut Vec<Break>,
    subjects: Vec<S>,
    call: impl AsyncFn(S) -> StoreResult<T>,
) -> Checked<Option<Vec<T>>> {
    let (answers, mut failures) = ask_each((check, problem), subjects, call, |_| false).await?;
    if failures.len() < answers.len() {
        return Ok(Some(answers));
    }
    problems.extend(failures.pop());
    Ok(None)
}

/// Asks for lists that can be short or empty for a single subject, until enough
/// of them have `min` entries. The caller judges the lists. An empty list proves
/// nothing, so errors are a problem unless more lists have entries.
///
/// # Errors
///
/// An obstacle ends the check.
pub async fn ask_lists<S, T>(
    check: &str,
    problem: &str,
    problems: &mut Vec<Break>,
    (subjects, min): (Vec<S>, usize),
    call: impl AsyncFn(S) -> StoreResult<Vec<T>>,
) -> Checked<Vec<Vec<T>>> {
    let is_enough = |lists: &[Vec<T>]| lists.iter().filter(|l| l.len() >= min).count() == ENOUGH;
    let (lists, mut failures) = ask_each((check, problem), subjects, call, is_enough).await?;
    let filled = lists.iter().filter(|list| !list.is_empty()).count();
    if failures.len() >= filled {
        problems.extend(failures.pop());
    }
    Ok(lists)
}

/// Loads the details of many applications. A problem means that the call does
/// not work and that the details come from pages, which lack some fields.
///
/// # Errors
///
/// An obstacle ends the check, and so do errors for too many applications.
pub async fn ask_details(
    check: &str,
    app_ids: &[AppId],
    call: impl AsyncFn(&[AppId]) -> StoreResult<Vec<StoreResult<AppDetails>>>,
) -> Checked<(Vec<AppDetails>, Option<Break>)> {
    let mut details = Vec::new();
    let mut failures = Vec::new();
    let mut fallback = None;
    for batch in app_ids.chunks(BATCH) {
        for answer in ask(check, call(batch).await)? {
            details.extend(ask_part(check, "error", &mut failures, answer)?);
        }
        let direct = details.iter().filter(|app| !app.from_web_page).count();
        let wanted = "an answer from the details call";
        let counts = (direct, details.len());
        fallback = too_small_share(check, "fallback", wanted, counts, MIN_DIRECT);
        if fallback.is_some() {
            // The other batches would cost one page for each application.
            break;
        }
    }
    let asked = details.len() + failures.len();
    match failures.pop() {
        Some(problem) if details.len() * 100 < MIN_ANSWERED * asked => Err(Stop::Break(problem)),
        _ => Ok((details, fallback)),
    }
}

/// Name of a kind of application, whether its chart is missing, and the test.
type Kind = (&'static str, bool, fn(&AppDetails) -> bool);

/// Reads the pages of a few applications of each kind, because Google can change
/// those of one kind only. Returns pairs of details from the call and the page.
///
/// # Errors
///
/// An obstacle ends the check.
pub async fn ask_pages(
    check: &str,
    problems: &mut Vec<Break>,
    (details, charts, round): (&[AppDetails], &Charts, usize),
    call: impl AsyncFn(&AppId) -> StoreResult<AppDetails>,
) -> Checked<Vec<(Value, Value)>> {
    let [apps, games] = &charts.free;
    let kinds: [Kind; 3] = [
        ("free_app", apps.is_empty(), |app| {
            !is_paid(app) && !is_game(app)
        }),
        ("free_game", games.is_empty(), |app| {
            !is_paid(app) && is_game(app)
        }),
        ("paid", charts.paid.concat().is_empty(), is_paid),
    ];
    let record = |app: &AppDetails| records([app]).remove(0);
    let mut pairs = Vec::new();
    for (name, has_no_chart, is_kind) in kinds {
        if has_no_chart {
            continue;
        }
        let apps = fullest(details, |app| is_kind(app) && !app.from_web_page);
        let apps = choose(&format!("{check}.{name}"), &apps, 3, round);
        let Some(apps) = part(problems, apps)? else {
            continue;
        };
        let answers = ask_most(check, name, problems, apps, async |app: &AppDetails| {
            let page = call(&app.overview.app_id).await?;
            Ok((record(app), record(&page)))
        });
        pairs.extend(answers.await?.into_iter().flatten());
    }
    Ok(pairs)
}

/// Runs a check for a limited time, so that it cannot use up the time of the
/// others.
///
/// # Errors
///
/// Returns the obstacle when the time is over.
pub async fn limited(check: impl Future<Output = Checked>) -> Checked {
    tokio::time::timeout(CHECK_LIMIT, check)
        .await
        .unwrap_or(Err(Stop::Obstacle(Obstacle::TooSlow)))
}

/// Puts the end of a check, the breaks that it found, and the warnings during it
/// together.
///
/// Breaks from before an obstacle count, because Google answered these requests.
/// The warnings do not: the obstacle can be behind them too.
#[must_use]
pub fn finish(check: &str, end: Checked, found: Vec<Break>, warnings: &Seen) -> CheckResult {
    // A check that came to its end has judged the fallback itself.
    let is_early = end.is_err();
    let mut breaks = found;
    let obstacle = match end {
        Ok(()) => None,
        Err(Stop::Break(problem)) => {
            breaks.push(problem);
            None
        }
        Err(Stop::Obstacle(obstacle)) => Some(obstacle),
    };
    if obstacle.is_none() {
        breaks.extend(warnings.breaks(check));
    }
    let broken_call = warnings.broken_call(check);
    if is_early && !broken_call.iter().all(|call| breaks.contains(call)) {
        breaks.extend(broken_call);
    }
    CheckResult { breaks, obstacle }
}
