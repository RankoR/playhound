//! Writes the Markdown report. It is public, so it holds only names of checks
//! and fields, counts, limits, and kinds of errors.

use std::fmt::Write as _;

use super::rounds::Outcome;

/// Renders the report. Its last line lists the keys of the breaks for programs.
#[must_use]
pub fn render(outcome: &Outcome) -> String {
    let mut text = format!("{}\n", summary(outcome));
    if !outcome.breaks.is_empty() {
        text.push_str("\n## Confirmed breaks\n\n| Key | Expected | Found |\n| --- | --- | --- |\n");
        for problem in &outcome.breaks {
            let _ = writeln!(
                text,
                "| `{}` | {} | {} |",
                problem.key,
                cell(&problem.expected),
                cell(&problem.found)
            );
        }
    }
    if !outcome.unfinished.is_empty() {
        text.push_str("\n## Checks without a result\n\n| Check | Reason |\n| --- | --- |\n");
        for (check, reason) in &outcome.unfinished {
            let _ = writeln!(text, "| `{check}` | {} |", cell(reason));
        }
    }
    if !outcome.passed.is_empty() {
        let names = outcome
            .passed
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>();
        let _ = write!(text, "\n## Passed\n\n{}\n", names.join(", "));
    }
    let _ = write!(text, "\n{}\n", marker(outcome));
    text
}

fn summary(outcome: &Outcome) -> String {
    let result = match outcome.exit_code() {
        0 => "Everything works.",
        2 => "Google Play and the library do not fit together any more.",
        _ => "The check could not be completed. No break is confirmed.",
    };
    format!(
        "{result} Breaks: {}, checks without a result: {}, passed: {}, rounds: {}.",
        outcome.breaks.len(),
        outcome.unfinished.len(),
        outcome.passed.len(),
        outcome.rounds
    )
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\r', '\n'], " ")
}

fn marker(outcome: &Outcome) -> String {
    let mut keys = outcome
        .breaks
        .iter()
        .map(|problem| problem.key.as_str())
        .collect::<Vec<_>>();
    keys.sort_unstable();
    keys.dedup();
    let keys = keys
        .into_iter()
        .fold(String::new(), |line, key| line + key + " ");
    format!("<!-- live-check: {keys}-->")
}
