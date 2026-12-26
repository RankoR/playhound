//! Tests for the repetition of checks and the final result.

use std::{
    collections::{HashMap, VecDeque},
    future::ready,
    time::Duration,
};

use playhound_xtask::live::{
    asking::{CHECK_LIMIT, CONTROL_LIMIT},
    outcome::{Break, CheckResult, Obstacle},
    rounds::{Outcome, PAUSE, RATE_LIMIT_PAUSE, Runner, TIME_LIMIT, run},
};

/// Answers each check from a list, and with a pass when the list is empty.
#[derive(Default)]
struct Script {
    results: HashMap<&'static str, VecDeque<CheckResult>>,
    /// Time that each check takes.
    check_time: Duration,
    now: Duration,
    /// Google blocks the client at the end.
    is_blocked: bool,
    controls: usize,
    calls: Vec<String>,
    pauses: Vec<Duration>,
    lines: Vec<String>,
}

impl Runner for Script {
    fn check(&mut self, name: &'static str, round: usize) -> impl Future<Output = CheckResult> {
        self.calls.push(format!("{name}{round}"));
        self.now += self.check_time;
        let results = self.results.get_mut(name);
        ready(results.and_then(VecDeque::pop_front).unwrap_or_default())
    }

    fn is_answered(&mut self) -> impl Future<Output = bool> {
        self.controls += 1;
        ready(!self.is_blocked)
    }

    fn pause(&mut self, duration: Duration) -> impl Future<Output = ()> {
        self.pauses.push(duration);
        self.now += duration;
        ready(())
    }

    fn elapsed(&self) -> Duration {
        self.now
    }

    fn log(&mut self, line: &str) {
        self.lines.push(line.to_owned());
    }
}

fn pass() -> CheckResult {
    CheckResult::default()
}

/// A result of the check `a` with a break for each word.
fn broken(problems: &str) -> CheckResult {
    let breaks = problems.split(' ');
    CheckResult {
        breaks: breaks
            .map(|problem| Break::new("a", problem, "something", "nothing"))
            .collect(),
        obstacle: None,
    }
}

fn blocked(obstacle: Obstacle) -> CheckResult {
    CheckResult {
        breaks: Vec::new(),
        obstacle: Some(obstacle),
    }
}

fn limited() -> CheckResult {
    blocked(Obstacle::RateLimited)
}

fn refused() -> CheckResult {
    blocked(Obstacle::Refused(500))
}

fn unreachable() -> CheckResult {
    blocked(Obstacle::Unreachable)
}

fn needs(source: &'static str) -> CheckResult {
    blocked(Obstacle::Needs(source))
}

fn script<const N: usize>(results: [(&'static str, Vec<CheckResult>); N]) -> Script {
    let results = results.into_iter();
    Script {
        results: results.map(|(name, list)| (name, list.into())).collect(),
        ..Script::default()
    }
}

async fn play<const N: usize>(
    names: &[&'static str],
    results: [(&'static str, Vec<CheckResult>); N],
) -> (Outcome, Script) {
    let mut script = script(results);
    let outcome = run(names, &mut script).await;
    (outcome, script)
}

fn keys(outcome: &Outcome) -> String {
    let keys = outcome.breaks.iter().map(|b| b.key.as_str());
    keys.collect::<Vec<_>>().join(" ")
}

fn unfinished(outcome: &Outcome) -> String {
    let checks = outcome.unfinished.iter();
    let checks = checks.map(|(name, reason)| format!("{name}: {reason}"));
    checks.collect::<Vec<_>>().join("; ")
}

#[tokio::test]
async fn one_round_is_enough_when_everything_passes() {
    let (outcome, script) = play(&["a", "b"], []).await;
    assert_eq!(outcome.exit_code(), 0);
    assert_eq!(outcome.passed, ["a", "b"]);
    assert_eq!(outcome.rounds, 1);
    assert_eq!(script.calls, ["a0", "b0"]);
    assert_eq!(script.pauses, Vec::new());
}

#[tokio::test]
async fn a_break_in_every_round_is_confirmed() {
    let (outcome, script) = play(&["a", "b"], [("a", vec![broken("x"); 3])]).await;
    assert_eq!(outcome.exit_code(), 2);
    assert_eq!(keys(&outcome), "a.x");
    assert_eq!(outcome.passed, ["b"]);
    assert_eq!(script.calls, ["a0", "b0", "a1", "a2"]);
    assert_eq!(script.pauses, [PAUSE, PAUSE]);
}

#[tokio::test]
async fn a_check_that_passes_later_passes() {
    let (outcome, script) = play(&["a"], [("a", vec![broken("x"), broken("x"), pass()])]).await;
    assert_eq!(outcome.exit_code(), 0);
    assert_eq!(outcome.passed, ["a"]);
    assert_eq!(script.calls.len(), 3);
}

#[tokio::test]
async fn only_a_key_that_comes_back_is_confirmed() {
    let results = vec![broken("x y"), broken("z"), broken("z x v")];
    let (outcome, _) = play(&["a"], [("a", results)]).await;
    assert_eq!(keys(&outcome), "a.x a.z");
    assert_eq!(outcome.unfinished, []);

    // The same key twice in one round is one round.
    let results = vec![broken("x x"), broken("y"), broken("z")];
    let (outcome, _) = play(&["a"], [("a", results)]).await;
    assert_eq!(outcome.exit_code(), 3);
    assert_eq!(unfinished(&outcome), "a: another problem in each round");
}

#[tokio::test]
async fn a_break_needs_two_rounds() {
    let results = vec![broken("x"), refused(), refused()];
    let (outcome, _) = play(&["a"], [("a", results)]).await;
    assert_eq!(outcome.exit_code(), 3);
    assert_eq!(
        unfinished(&outcome),
        "a: a problem in one round is not confirmed: HTTP status 500"
    );

    let results = vec![refused(), broken("x"), broken("x")];
    let (outcome, _) = play(&["a"], [("a", results)]).await;
    assert_eq!(outcome.exit_code(), 2);
    assert_eq!(keys(&outcome), "a.x");
}

#[tokio::test]
async fn a_break_with_an_obstacle_counts_and_still_stops_the_round() {
    let both = CheckResult {
        obstacle: Some(Obstacle::RateLimited),
        ..broken("fallback")
    };
    let (outcome, script) = play(&["a", "b"], [("a", vec![both; 3])]).await;
    assert_eq!(keys(&outcome), "a.fallback");
    assert_eq!(outcome.passed, ["b"]);
    assert_eq!(script.calls, ["a0", "b1", "a1", "a2"]);
}

#[tokio::test]
async fn a_break_before_the_obstacle_does_not_hide_a_call_without_an_answer() {
    let both = CheckResult {
        obstacle: Some(Obstacle::Refused(500)),
        ..broken("x")
    };
    let results = vec![both.clone(), refused(), refused()];
    let (outcome, _) = play(&["a", "b", "c"], [("a", results)]).await;
    assert_eq!(keys(&outcome), "a.no_answer");
    // A confirmed break says more.
    let results = vec![both.clone(), both, refused()];
    let (outcome, _) = play(&["a", "b", "c"], [("a", results)]).await;
    assert_eq!(keys(&outcome), "a.x");
}

#[tokio::test]
async fn a_limit_or_a_captcha_stops_the_round_and_waits_longer() {
    for obstacle in [Obstacle::RateLimited, Obstacle::Blocked] {
        let (outcome, script) = play(&["a", "b", "c"], [("b", vec![blocked(obstacle)])]).await;
        assert_eq!(script.calls, ["a0", "b0", "c1", "b1"]);
        assert_eq!(script.pauses, [RATE_LIMIT_PAUSE]);
        assert_eq!(outcome.exit_code(), 0);
    }
}

#[tokio::test]
async fn a_check_that_stops_every_round_does_not_hide_the_others() {
    let results = [
        ("a", vec![limited(); 3]),
        ("b", vec![broken("x"), broken("x")]),
    ];
    let (outcome, script) = play(&["a", "b", "c"], results).await;
    assert_eq!(script.calls, ["a0", "b1", "c1", "a1", "b2", "a2"]);
    assert_eq!(keys(&outcome), "a.x");
    assert_eq!(unfinished(&outcome), "a: rate limit");
    assert_eq!(outcome.passed, ["c"]);
}

#[tokio::test]
async fn two_checks_without_a_connection_stop_the_round() {
    let results = [
        ("a", vec![unreachable()]),
        ("c", vec![unreachable()]),
        ("d", vec![unreachable()]),
    ];
    let (outcome, script) = play(&["a", "b", "c", "d", "e"], results).await;
    // `b` answers in between, so the first failure does not count for `c`.
    assert_eq!(
        script.calls,
        ["a0", "b0", "c0", "d0", "a1", "c1", "e1", "d1"]
    );
    assert_eq!(script.pauses, [PAUSE]);
    assert_eq!(outcome.exit_code(), 0);
}

#[tokio::test]
async fn checks_wait_for_their_data_when_its_check_comes_last() {
    let results = [("a", vec![limited()]), ("b", vec![needs("a")])];
    let (outcome, script) = play(&["a", "b", "c"], results).await;
    assert_eq!(script.calls, ["a0", "b1", "c1", "a1", "b1"]);
    assert_eq!(outcome.exit_code(), 0);
}

#[tokio::test]
async fn checks_without_their_data_are_not_reported_as_broken() {
    let results = [("a", vec![broken("error"); 3]), ("b", vec![needs("a"); 3])];
    let (outcome, _) = play(&["a", "b"], results).await;
    assert_eq!(outcome.exit_code(), 2);
    assert_eq!(keys(&outcome), "a.error");
    assert_eq!(unfinished(&outcome), "b: not run, needs the data of `a`");
}

#[tokio::test]
async fn a_call_that_google_always_refuses_is_broken_when_the_others_work() {
    let results = || {
        [
            ("a", vec![refused(); 3]),
            // It never ran, so it is not one of the others.
            ("b", vec![needs("a"); 3]),
            ("c", vec![needs("a"); 3]),
        ]
    };
    let (outcome, script) = play(&["a", "b", "c", "d", "e"], results()).await;
    assert_eq!(script.controls, 1);
    assert_eq!(keys(&outcome), "a.no_answer");
    assert_eq!(
        outcome.breaks[0].found,
        "none in 3 rounds, at last HTTP status 500"
    );

    // Half of the checks is not most of them.
    let (outcome, script) = play(&["a", "b", "c", "d"], results()).await;
    assert_eq!(script.controls, 0);
    assert_eq!(outcome.exit_code(), 3);
}

#[tokio::test]
async fn a_call_without_an_answer_needs_all_rounds() {
    let names = ["a", "b", "c", "d"];
    let slow = blocked(Obstacle::TooSlow);
    let endings = [limited(), unreachable(), slow];
    for ending in endings {
        // Google answers some broken calls in different ways.
        let mixed = vec![refused(), ending.clone(), ending.clone()];
        for results in [vec![ending.clone(); 3], mixed] {
            let (outcome, _) = play(&names, [("a", results)]).await;
            assert_eq!(keys(&outcome), "a.no_answer");
            assert_eq!(outcome.passed, ["b", "c", "d"]);
        }
        // One round went to a break that did not come back.
        let results = vec![ending.clone(), broken("x"), ending];
        let (outcome, _) = play(&names, [("a", results)]).await;
        assert_eq!(outcome.exit_code(), 3);
    }

    // A limited check does not run in a round that another one stopped.
    let results = [("a", vec![limited(); 3]), ("b", vec![limited(); 3])];
    let (outcome, script) = play(&names, results).await;
    assert_eq!(script.calls, ["a0", "b1", "c2", "d2", "a2"]);
    assert_eq!(outcome.exit_code(), 3);
}

#[tokio::test]
async fn a_client_that_is_blocked_in_the_middle_of_a_run_is_no_break() {
    // The connection is lost after half of the checks.
    let lost = ["f", "g", "h", "i", "j"].map(|name| (name, vec![unreachable(); 3]));
    let mut script = Script {
        is_blocked: true,
        ..script(lost)
    };
    let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
    let outcome = run(&names, &mut script).await;
    assert_eq!(script.calls[5..], ["f0", "g0", "f1", "h1", "f2", "i2"]);
    assert_eq!(script.controls, 1);
    assert_eq!(outcome.exit_code(), 3);
    assert_eq!(outcome.breaks, []);

    // Google limits the client from the last check on.
    for ending in [limited(), refused()] {
        let mut script = Script {
            is_blocked: true,
            ..self::script([("d", vec![ending; 3])])
        };
        let outcome = run(&["a", "b", "c", "d"], &mut script).await;
        assert_eq!(script.calls[3..], ["d0", "d1", "d2"]);
        assert_eq!(outcome.exit_code(), 3);
    }
}

#[tokio::test]
async fn two_refusals_are_enough_without_time_for_more() {
    let mut script = script([("a", vec![refused(); 3])]);
    script.check_time = TIME_LIMIT / 4;
    let outcome = run(&["a", "b", "c"], &mut script).await;
    assert_eq!(script.calls, ["a0", "b0", "c0", "a1"]);
    assert_eq!(keys(&outcome), "a.no_answer");
}

#[tokio::test]
async fn a_blocked_client_is_no_break() {
    let results = [
        ("a", vec![refused(); 3]),
        ("b", vec![refused(); 3]),
        ("c", vec![refused(); 3]),
    ];
    let (outcome, script) = play(&["a", "b", "c", "d"], results).await;
    assert_eq!(outcome.exit_code(), 3);
    assert_eq!(outcome.breaks, []);
    assert_eq!(outcome.passed, ["d"]);
    assert_eq!(script.pauses, [PAUSE, PAUSE]);
}

#[tokio::test]
async fn no_check_starts_after_the_time_limit() {
    let mut script = script([("a", vec![broken("x"); 3])]);
    script.check_time = TIME_LIMIT / 2;
    let outcome = run(&["a", "b", "c"], &mut script).await;
    assert_eq!(script.calls, ["a0", "b0"]);
    assert_eq!(script.pauses, Vec::new());
    assert_eq!(outcome.exit_code(), 3);
    assert_eq!(
        unfinished(&outcome),
        "a: a problem in one round is not confirmed: no time left; c: no time left"
    );
}

#[tokio::test]
async fn no_pause_starts_that_would_cross_the_time_limit() {
    let mut script = script([("a", vec![broken("x"); 3])]);
    script.check_time = TIME_LIMIT.saturating_sub(PAUSE) / 2;
    let outcome = run(&["a"], &mut script).await;
    // The second pause would end at the limit.
    assert_eq!(script.calls, ["a0", "a1"]);
    assert_eq!(script.pauses, [PAUSE]);
    assert_eq!(outcome.rounds, 2);
    assert_eq!(keys(&outcome), "a.x");
}

#[test]
fn the_longest_run_fits_into_the_workflow() {
    assert!(TIME_LIMIT + CHECK_LIMIT + 2 * CONTROL_LIMIT <= Duration::from_secs(170 * 60));
}

#[tokio::test]
async fn every_check_and_round_has_a_line() {
    let both = CheckResult {
        obstacle: Some(Obstacle::RateLimited),
        ..broken("y")
    };
    let (_, script) = play(&["a", "b"], [("a", vec![broken("x"), both])]).await;
    assert_eq!(
        script.lines,
        [
            "round 1: 2 checks",
            "a: BROKEN a.x (expected something, found nothing)",
            "b: ok",
            "1 checks did not pass, next round in 10 minutes",
            "round 2: 1 checks",
            "a: BROKEN a.y (expected something, found nothing), then rate limit",
            "1 checks did not pass, next round in 30 minutes",
            "round 3: 1 checks",
            "a: ok",
        ]
    );
}
