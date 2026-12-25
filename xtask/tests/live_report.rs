//! Tests for the report and its last line.

use playhound_xtask::live::{outcome::Break, report::render, rounds::Outcome};

fn last_line(outcome: &Outcome) -> String {
    let report = render(outcome);
    assert!(report.ends_with('\n'));
    report.lines().last().unwrap().to_owned()
}

fn problem(check: &str, problem: &str) -> Break {
    Break::new(check, problem, "`x` in at least 50 %", "0 of 10")
}

#[test]
fn a_clean_result_has_an_empty_key_list() {
    let outcome = Outcome {
        rounds: 1,
        passed: vec!["list", "apps"],
        ..Outcome::default()
    };
    assert_eq!(last_line(&outcome), "<!-- live-check: -->");
    let report = render(&outcome);
    assert!(report.starts_with("Everything works."));
    assert!(report.contains("`list`, `apps`"));
    assert!(!report.contains("Confirmed breaks"));
}

#[test]
fn the_last_line_has_sorted_keys_without_repeats() {
    let outcome = Outcome {
        breaks: vec![
            problem("search", "fallback"),
            problem("apps", "data_safety"),
            problem("search", "fallback"),
        ],
        ..Outcome::default()
    };
    assert_eq!(
        last_line(&outcome),
        "<!-- live-check: apps.data_safety search.fallback -->"
    );
}

#[test]
fn breaks_and_missing_results_have_a_table() {
    let outcome = Outcome {
        rounds: 3,
        breaks: vec![Break::new("apps", "score", "a | b\nc", "0 of 10")],
        unfinished: vec![("events", "rate limit".into())],
        passed: Vec::new(),
    };
    let report = render(&outcome);
    assert!(report.contains("| `apps.score` | a \\| b c | 0 of 10 |"));
    assert!(report.contains("| `events` | rate limit |"));
    assert!(!report.contains("## Passed"));
}

#[test]
fn an_unfinished_check_is_no_success() {
    let outcome = Outcome {
        unfinished: vec![("list", "connection failure".into())],
        ..Outcome::default()
    };
    assert!(render(&outcome).starts_with("The check could not be completed."));
    assert_eq!(last_line(&outcome), "<!-- live-check: -->");
}
