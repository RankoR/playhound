use serde_json::{Value, json};

use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{rejected_rpc, review_row, review_rpc, rpc, rpc_calls, set_path},
};

/// Feeds the outcomes to the operation and returns its result with the modes of
/// the calls it made: 4 asks for the history, 2 for the review.
fn drive(
    outcomes: impl IntoIterator<Item = Result<String>>,
) -> (Result<Vec<ReviewVersion>>, Vec<Value>) {
    let app_id = AppId::new("com.example.app").unwrap();
    let mut operation = ReviewHistoryOperation::new(app_id, "example-id".into(), Locale::default());
    let mut outcomes = outcomes.into_iter();
    let mut modes = Vec::new();
    while let Some(request) = operation.next_request() {
        let (rpc_id, arguments) = &rpc_calls(&request)[0];
        assert_eq!(rpc_id, "oCPfdb");
        assert_eq!(arguments[3], "example-id");
        modes.push(arguments[1][0].clone());
        if let Err(error) = operation.accept(outcomes.next().expect("scripted outcome")) {
            return (Err(error), modes);
        }
    }
    assert!(outcomes.next().is_none(), "unused scripted outcome");
    (Ok(operation.finish()), modes)
}

fn review(edited: bool) -> String {
    let mut row = review_row(4, "Current", Some(1_600_000_000));
    if edited {
        set_path(&mut row, &[14], json!([true, false]));
    }
    review_rpc(&json!([row]))
}

fn empty() -> String {
    rpc("oCPfdb", json!([null]))
}

#[test]
fn a_dated_history_needs_one_request() {
    let history = json!([
        review_row(1, "Current", Some(1_600_000_000)),
        review_row(5, "First", Some(1_500_000_000))
    ]);
    let (versions, modes) = drive([Ok(review_rpc(&history))]);
    let scores = versions
        .unwrap()
        .iter()
        .map(|v| v.score)
        .collect::<Vec<_>>();
    assert_eq!(scores, [1, 5]);
    assert_eq!(modes, [4]);
}

#[test]
fn a_history_without_dates_takes_the_current_one_from_the_review() {
    let history = json!([review_row(4, "Current", None), review_row(5, "First", None)]);
    let (versions, modes) = drive([Ok(review_rpc(&history)), Ok(review(true))]);
    let versions = versions.unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].date.unwrap().as_second(), 1_600_000_000);
    assert_eq!(versions[1].date, None);
    assert_eq!(modes, [4, 2]);
}

#[test]
fn a_refused_review_leaves_the_history_without_a_date() {
    let history = json!([review_row(4, "Current", None), review_row(5, "First", None)]);
    for refusal in [empty(), rejected_rpc("oCPfdb", 13)] {
        let (versions, modes) = drive([Ok(review_rpc(&history)), Ok(refusal)]);
        let versions = versions.unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].date, None);
        assert_eq!(modes, [4, 2]);
    }
    let limited = Err(Error::RateLimited { retry_after: None });
    let (result, _) = drive([Ok(review_rpc(&history)), limited]);
    assert_eq!(result.unwrap_err().kind(), ErrorKind::RateLimited);
}

#[test]
fn a_review_without_a_history_is_its_only_version() {
    for history in [rejected_rpc("oCPfdb", 13), empty()] {
        let (versions, modes) = drive([Ok(history), Ok(review(false))]);
        let versions = versions.unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].text.as_deref(), Some("Current"));
        assert_eq!(modes, [4, 2]);
    }
}

#[test]
fn a_missing_history_of_an_edited_review_is_an_error() {
    let (result, _) = drive([Ok(rejected_rpc("oCPfdb", 13)), Ok(review(true))]);
    assert!(matches!(
        result.unwrap_err(),
        Error::RpcStatus { code: 13, .. }
    ));
    let (result, _) = drive([Ok(empty()), Ok(review(true))]);
    assert_eq!(result.unwrap_err().kind(), ErrorKind::UnexpectedResponse);
}

#[test]
fn a_missing_review_is_not_found() {
    let (result, modes) = drive([Ok(empty()), Ok(empty())]);
    assert_eq!(result.unwrap_err().kind(), ErrorKind::NotFound);
    assert_eq!(modes, [4, 2]);
    let (result, modes) = drive([Ok(rejected_rpc("oCPfdb", 3))]);
    assert_eq!(result.unwrap_err().kind(), ErrorKind::NotFound);
    assert_eq!(modes, [4]);
}

#[test]
fn other_failures_end_the_operation() {
    for failure in [
        Err(Error::RateLimited { retry_after: None }),
        Ok(rejected_rpc("oCPfdb", 7)),
        Ok("broken".into()),
    ] {
        let (result, modes) = drive([failure]);
        assert!(result.is_err());
        assert_eq!(modes, [4]);
    }
}
