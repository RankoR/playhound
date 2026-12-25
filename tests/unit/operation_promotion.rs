use super::*;
use crate::{
    Error, ErrorKind, Promotion,
    test_support::fixtures::{
        empty_promotion_rpc, promotion_page_rpc, promotion_rpc, rejected_rpc, rpc_calls,
        search_card,
    },
};

/// Feeds the outcomes to the operation and returns its result with the requests it made.
fn drive(
    limit: usize,
    outcomes: impl IntoIterator<Item = Result<String>>,
) -> (Result<Vec<AppOverview>>, Vec<HttpRequest>) {
    let query = PromotionQuery::new(Promotion::EarlyAccessGames).limit(limit);
    let mut operation = PromotionOperation::new(query, Locale::default());
    let mut outcomes = outcomes.into_iter();
    let mut requests = Vec::new();
    while let Some(request) = operation.next_request() {
        requests.push(request);
        if let Err(error) = operation.accept(outcomes.next().expect("scripted outcome")) {
            return (Err(error), requests);
        }
    }
    assert!(outcomes.next().is_none(), "unused scripted outcome");
    (Ok(operation.finish()), requests)
}

fn ids(apps: &[AppOverview]) -> Vec<&str> {
    apps.iter().map(|app| app.app_id.as_str()).collect()
}

fn cards(ids: &[&str]) -> Vec<serde_json::Value> {
    ids.iter().map(|id| search_card(id, "Example")).collect()
}

const ONE: &str = "com.example.one";
const TWO: &str = "com.example.two";
const THREE: &str = "com.example.three";

#[test]
fn follows_tokens_up_to_the_limit() {
    let first = promotion_rpc(cards(&[ONE]), Some("NEXT"));
    let second = promotion_page_rpc(cards(&[TWO, THREE]), Some("UNUSED"));
    let (apps, requests) = drive(2, [Ok(first), Ok(second)]);
    assert_eq!(ids(&apps.unwrap()), [ONE, TWO]);
    assert_eq!(rpc_calls(&requests[0])[0].0, "WY8VIe");
    let (rpc_id, arguments) = &rpc_calls(&requests[1])[0];
    assert_eq!(rpc_id, "qnKhOb");
    assert_eq!(arguments[0][3], "NEXT");
}

#[test]
fn a_full_first_page_needs_no_second_request() {
    let first = promotion_rpc(cards(&[ONE, TWO]), Some("NEXT"));
    let (apps, requests) = drive(1, [Ok(first)]);
    assert_eq!(ids(&apps.unwrap()), [ONE]);
    assert_eq!(requests.len(), 1);
}

#[test]
fn an_unknown_promotion_is_empty_after_one_request() {
    let (apps, requests) = drive(5, [Ok(empty_promotion_rpc())]);
    assert_eq!(apps.unwrap(), Vec::new());
    assert_eq!(requests.len(), 1);
}

#[test]
fn removes_duplicates_and_stops_when_a_page_adds_nothing() {
    let (apps, requests) = drive(
        5,
        [
            Ok(promotion_rpc(cards(&[ONE]), Some("PAGE_2"))),
            Ok(promotion_page_rpc(cards(&[ONE, TWO]), Some("PAGE_3"))),
            Ok(promotion_page_rpc(cards(&[TWO]), Some("PAGE_4"))),
        ],
    );
    assert_eq!(ids(&apps.unwrap()), [ONE, TWO]);
    assert_eq!(requests.len(), 3);
}

#[test]
fn stops_when_a_token_repeats() {
    let first = promotion_rpc(cards(&[ONE]), Some("REPEATED"));
    let second = promotion_page_rpc(cards(&[TWO]), Some("REPEATED"));
    let (apps, requests) = drive(5, [Ok(first), Ok(second)]);
    assert_eq!(ids(&apps.unwrap()), [ONE, TWO]);
    assert_eq!(requests.len(), 2);
}

#[test]
fn an_empty_continuation_page_ends_the_promotion() {
    let first = promotion_rpc(cards(&[ONE]), Some("NEXT"));
    let (apps, _) = drive(5, [Ok(first), Ok(promotion_page_rpc(vec![], Some("MORE")))]);
    assert_eq!(ids(&apps.unwrap()), [ONE]);
}

#[test]
fn a_failed_page_is_an_error_instead_of_a_partial_result() {
    let unreadable = vec![serde_json::json!([["moved"]])];
    for (second, kind) in [
        (
            Err(Error::HttpStatus { status: 500 }),
            ErrorKind::HttpStatus,
        ),
        (Ok(rejected_rpc("qnKhOb", 5)), ErrorKind::RpcStatus),
        (
            Ok(promotion_page_rpc(unreadable, None)),
            ErrorKind::UnexpectedResponse,
        ),
    ] {
        let first = promotion_rpc(cards(&[ONE]), Some("NEXT"));
        let (apps, _) = drive(5, [Ok(first), second]);
        assert_eq!(apps.unwrap_err().kind(), kind);
    }
    let (apps, requests) = drive(5, [Ok(rejected_rpc("WY8VIe", 5))]);
    assert_eq!(apps.unwrap_err().kind(), ErrorKind::RpcStatus);
    assert_eq!(requests.len(), 1);
}
