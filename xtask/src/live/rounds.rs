//! Repeats checks, so that a bad moment of Google is not reported as a break.

use std::{
    collections::{BTreeMap, VecDeque},
    fmt::Write as _,
    time::Duration,
};

use super::outcome::{Break, CheckResult, Obstacle};

/// Rounds before the result is final.
const MAX_ROUNDS: usize = 3;
/// Rounds in which a break must be there. A round that could not run the check
/// says nothing, but one round alone is not enough.
const MIN_BROKEN_ROUNDS: usize = 2;
/// Checks in a row without a connection after which the round ends.
const MAX_UNREACHABLE: usize = 2;
/// Pause before the checks that did not pass run again.
pub const PAUSE: Duration = Duration::from_secs(10 * 60);
/// Pause after a rate limit or a captcha.
pub const RATE_LIMIT_PAUSE: Duration = Duration::from_secs(30 * 60);
/// Time after which nothing new starts. The workflow stops the program after 180
/// minutes, the last check can take 30, and the control requests 10.
pub const TIME_LIMIT: Duration = Duration::from_secs(130 * 60);

/// Runs checks and waits.
pub trait Runner {
    /// Runs one check. The first round is 0.
    fn check(&mut self, name: &'static str, round: usize) -> impl Future<Output = CheckResult>;
    /// Reports whether Google still answers the client.
    fn is_answered(&mut self) -> impl Future<Output = bool>;
    /// Waits between two rounds.
    fn pause(&mut self, duration: Duration) -> impl Future<Output = ()>;
    /// Returns the time since the start.
    fn elapsed(&self) -> Duration;
    /// Reports progress.
    fn log(&mut self, line: &str);
}

/// Final result of all checks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Outcome {
    /// Rounds that ran.
    pub rounds: usize,
    /// Confirmed breaks.
    pub breaks: Vec<Break>,
    /// Checks without a result, and the reason.
    pub unfinished: Vec<(&'static str, String)>,
    /// Checks that passed.
    pub passed: Vec<&'static str>,
}

impl Outcome {
    /// Returns the exit status of the program.
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        if !self.breaks.is_empty() {
            2
        } else if !self.unfinished.is_empty() {
            3
        } else {
            0
        }
    }
}

/// A check that has not passed yet.
struct Pending {
    name: &'static str,
    /// Results of the rounds in which the check sent requests.
    results: Vec<CheckResult>,
    /// Why the check did not finish the last time.
    obstacle: Option<Obstacle>,
}

/// Runs all checks, and those that did not pass again, up to three rounds.
pub async fn run(names: &[&'static str], runner: &mut impl Runner) -> Outcome {
    let mut pending = names
        .iter()
        .map(|name| Pending {
            name,
            results: Vec::new(),
            obstacle: None,
        })
        .collect::<Vec<_>>();
    let mut rounds = 0;
    loop {
        runner.log(&format!("round {}: {} checks", rounds + 1, pending.len()));
        let stop = run_round(&mut pending, rounds, runner).await;
        rounds += 1;
        if pending.is_empty() || rounds == MAX_ROUNDS {
            break;
        }
        let pause = if stop.as_ref().is_some_and(is_limit) {
            RATE_LIMIT_PAUSE
        } else {
            PAUSE
        };
        let count = pending.len();
        if runner.elapsed() + pause >= TIME_LIMIT {
            runner.log(&format!("{count} checks did not pass, no time left"));
            for check in &mut pending {
                check.obstacle.get_or_insert(Obstacle::NoTime);
            }
            break;
        }
        runner.log(&format!(
            "{count} checks did not pass, next round in {} minutes",
            pause.as_secs() / 60
        ));
        runner.pause(pause).await;
    }
    let passed = names.len() - pending.len();
    let ran = pending.iter().filter(|check| !check.results.is_empty());
    let is_suspect = passed > ran.count() && pending.iter().any(|c| unanswered(c).is_some());
    // The others can have passed before Google blocked the client.
    let is_client_fine = is_suspect && runner.is_answered().await;
    if is_suspect {
        let answer = if is_client_fine {
            "answers"
        } else {
            "does not answer"
        };
        runner.log(&format!("control: Google {answer}"));
    }
    conclude(names, &pending, rounds, is_client_fine)
}

/// Reports whether Google wants no more requests from the client for now.
fn is_limit(obstacle: &Obstacle) -> bool {
    matches!(obstacle, Obstacle::RateLimited | Obstacle::Blocked)
}

/// Runs every pending check once, keeps those that did not pass, and returns the
/// reason when the round ended early.
async fn run_round(
    pending: &mut Vec<Pending>,
    round: usize,
    runner: &mut impl Runner,
) -> Option<Obstacle> {
    let mut queue = VecDeque::from(std::mem::take(pending));
    let mut stop = None;
    let mut stopper = None;
    let mut unreachable = 0;
    while let Some(mut check) = queue.pop_front() {
        if stop.is_none() && runner.elapsed() >= TIME_LIMIT {
            stop = Some(Obstacle::NoTime);
        }
        // More requests after a rate limit or a captcha would only make it worse.
        if stop.is_some() {
            check.obstacle.clone_from(&stop);
            log(runner, check.name, &[], stop.as_ref());
            pending.push(check);
            continue;
        }
        let result = runner.check(check.name, round).await;
        let obstacle = result.obstacle.clone();
        if let Some(Obstacle::Needs(source)) = obstacle
            && queue.iter().any(|other| other.name == source)
        {
            // It stopped the round before, so it comes last now.
            queue.push_back(check);
            continue;
        }
        log(runner, check.name, &result.breaks, obstacle.as_ref());
        if result.passed() {
            unreachable = 0;
            continue;
        }
        if !matches!(obstacle, Some(Obstacle::Needs(_))) {
            check.results.push(result);
        }
        if obstacle.is_some() {
            check.obstacle.clone_from(&obstacle);
        }
        unreachable = if obstacle == Some(Obstacle::Unreachable) {
            unreachable + 1
        } else {
            0
        };
        if obstacle.as_ref().is_some_and(is_limit) || unreachable == MAX_UNREACHABLE {
            stop = obstacle;
            stopper = Some(check);
        } else {
            pending.push(check);
        }
    }
    // At the end of the next round it cannot hide the others again.
    pending.extend(stopper);
    stop
}

fn log(runner: &mut impl Runner, name: &str, breaks: &[Break], obstacle: Option<&Obstacle>) {
    let mut line = format!("{name}: ");
    if !breaks.is_empty() {
        line += "BROKEN";
    }
    for problem in breaks {
        let _ = write!(
            line,
            " {} (expected {}, found {})",
            problem.key, problem.expected, problem.found
        );
    }
    match obstacle {
        Some(obstacle) if breaks.is_empty() => {
            let _ = write!(line, "no result, {obstacle}");
        }
        Some(obstacle) => {
            let _ = write!(line, ", then {obstacle}");
        }
        None if breaks.is_empty() => line += "ok",
        None => {}
    }
    runner.log(&line);
}

fn conclude(
    names: &[&'static str],
    pending: &[Pending],
    rounds: usize,
    is_client_fine: bool,
) -> Outcome {
    let is_pending = |name: &str| pending.iter().any(|check| check.name == name);
    let passed = names.iter().copied().filter(|name| !is_pending(name));
    let mut outcome = Outcome {
        rounds,
        passed: passed.collect(),
        ..Outcome::default()
    };
    for check in pending {
        let mut breaks = confirmed(&check.results);
        if breaks.is_empty() && is_client_fine {
            breaks.extend(unanswered(check));
        }
        if breaks.is_empty() {
            outcome.unfinished.push((check.name, reason(check)));
        }
        outcome.breaks.extend(breaks);
    }
    outcome.breaks.sort_by(|a, b| a.key.cmp(&b.key));
    outcome
}

/// Returns the breaks that were there in enough rounds, as the last one saw them.
fn confirmed(results: &[CheckResult]) -> Vec<Break> {
    let mut seen = BTreeMap::new();
    for result in results {
        let breaks = result.breaks.iter().map(|problem| (&problem.key, problem));
        for (key, problem) in breaks.collect::<BTreeMap<_, _>>() {
            let (rounds, last) = seen.entry(key).or_insert((0, problem));
            *rounds += 1;
            *last = problem;
        }
    }
    seen.into_values()
        .filter(|(rounds, _)| *rounds >= MIN_BROKEN_ROUNDS)
        .map(|(_, problem)| problem.clone())
        .collect()
}

/// Returns a break when a check never got its answers. The client can be the
/// reason too, so this counts only when most other checks passed and Google still
/// answers.
///
/// Two calls that are always limited stop the rounds in turn, so neither runs in
/// all of them. The result is then that the checks could not be completed.
fn unanswered(check: &Pending) -> Option<Break> {
    let is_refusal = |r: &CheckResult| matches!(r.obstacle, Some(Obstacle::Refused(_)));
    // A slow or limited client can be bad luck twice.
    let min_rounds = if check.results.iter().all(is_refusal) {
        MIN_BROKEN_ROUNDS
    } else {
        MAX_ROUNDS
    };
    let rounds = check.results.len();
    let last = check.results.last()?.obstacle.as_ref()?;
    // A break that was found before the obstacle does not make it an answer.
    let never_finished = check.results.iter().all(|r| r.obstacle.is_some());
    (rounds >= min_rounds && never_finished).then(|| {
        Break::new(
            check.name,
            "no_answer",
            "an answer",
            format!("none in {rounds} rounds, at last {last}"),
        )
    })
}

fn reason(check: &Pending) -> String {
    let broken = check.results.iter().filter(|r| !r.breaks.is_empty());
    let obstacle = check.obstacle.as_ref().map(ToString::to_string);
    let obstacle = obstacle.unwrap_or_default();
    match broken.count() {
        0 => obstacle,
        1 => format!("a problem in one round is not confirmed: {obstacle}"),
        _ => "another problem in each round".into(),
    }
}
