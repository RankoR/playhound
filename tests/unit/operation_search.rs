use super::*;
use crate::{
    Error, ErrorKind,
    test_support::fixtures::{
        current_search_hero_html, rejected_rpc, rpc_calls, search_card, search_page_rpc, search_rpc,
    },
};

/// Feeds the outcomes to the operation and returns its result with the requests it made.
fn drive(
    limit: usize,
    outcomes: impl IntoIterator<Item = Result<String>>,
) -> (Result<Vec<AppOverview>>, Vec<HttpRequest>) {
    let query = SearchQuery::new("example").limit(limit);
    let mut operation = SearchOperation::new(query, Locale::default());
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

#[test]
fn follows_tokens_up_to_the_limit() {
    let (apps, requests) = drive(
        2,
        [
            Ok(search_rpc(
                vec![search_card("com.example.one", "First")],
                Some("NEXT"),
            )),
            Ok(search_page_rpc(
                vec![
                    search_card("com.example.two", "Second"),
                    search_card("com.example.three", "Third"),
                ],
                Some("UNUSED"),
            )),
        ],
    );
    assert_eq!(ids(&apps.unwrap()), ["com.example.one", "com.example.two"]);
    assert_eq!(rpc_calls(&requests[0])[0].0, "lGYRle");
    let (rpc_id, arguments) = &rpc_calls(&requests[1])[0];
    assert_eq!(rpc_id, "qnKhOb");
    assert_eq!(arguments[0][3], "NEXT");
}

#[test]
fn a_full_first_page_needs_no_second_request() {
    let first = search_rpc(vec![search_card("com.example.one", "First")], Some("NEXT"));
    let (apps, requests) = drive(1, [Ok(first)]);
    assert_eq!(ids(&apps.unwrap()), ["com.example.one"]);
    assert_eq!(requests.len(), 1);
}

#[test]
fn removes_duplicates_and_stops_when_a_page_adds_nothing() {
    let (apps, requests) = drive(
        5,
        [
            Ok(search_rpc(
                vec![search_card("com.example.one", "First")],
                Some("PAGE_2"),
            )),
            Ok(search_page_rpc(
                vec![
                    search_card("com.example.one", "First Duplicate"),
                    search_card("com.example.two", "Second"),
                ],
                Some("PAGE_3"),
            )),
            Ok(search_page_rpc(
                vec![search_card("com.example.two", "Second Duplicate")],
                Some("PAGE_4"),
            )),
        ],
    );
    assert_eq!(ids(&apps.unwrap()), ["com.example.one", "com.example.two"]);
    assert_eq!(requests.len(), 3);
}

#[test]
fn stops_when_a_token_repeats() {
    let (apps, requests) = drive(
        5,
        [
            Ok(search_rpc(
                vec![search_card("com.example.one", "First")],
                Some("REPEATED"),
            )),
            Ok(search_page_rpc(
                vec![search_card("com.example.two", "Second")],
                Some("REPEATED"),
            )),
        ],
    );
    assert_eq!(apps.unwrap().len(), 2);
    assert_eq!(requests.len(), 2);
}

#[test]
fn falls_back_to_the_search_page_when_the_call_is_refused_or_changed() {
    for refused in [
        Ok(rejected_rpc("lGYRle", 3)),
        Ok("not an envelope".to_owned()),
        // Cards in an unknown format, not an empty result.
        Ok(search_rpc(vec![unreadable_card()], Some("NEXT"))),
        Err(Error::HttpStatus { status: 404 }),
    ] {
        let html = current_search_hero_html(
            "com.example.hero",
            true,
            "com.example.card",
            Some("PAGE_2"),
            Some("TRACKING"),
        );
        let second = search_page_rpc(
            vec![
                search_card("com.example.hero", "Hero Duplicate"),
                search_card("com.example.next", "Next App"),
            ],
            None,
        );
        let (apps, requests) = drive(5, [refused, Ok(html), Ok(second)]);
        let apps = apps.unwrap();
        assert_eq!(
            ids(&apps),
            ["com.example.hero", "com.example.card", "com.example.next"]
        );
        assert_eq!(apps[0].developer_id.as_deref(), Some("1000000000000000002"));
        assert_eq!(requests[1].path, "/store/search");
    }
}

#[test]
fn connection_failures_limits_and_blocks_do_not_cause_a_second_request() {
    for error in [
        Error::RateLimited { retry_after: None },
        Error::Blocked,
        Error::Transport {
            message: "timed out".into(),
        },
        Error::ResponseTooLarge { limit: 1 },
    ] {
        let kind = error.kind();
        let (apps, requests) = drive(5, [Err(error)]);
        assert_eq!(apps.unwrap_err().kind(), kind);
        assert_eq!(requests.len(), 1);
    }
}

#[test]
fn a_failed_search_page_after_a_refused_call_is_an_error() {
    let refused = Ok(rejected_rpc("lGYRle", 3));
    let (apps, requests) = drive(5, [refused, Err(Error::HttpStatus { status: 500 })]);
    assert_eq!(apps.unwrap_err().kind(), ErrorKind::HttpStatus);
    assert_eq!(requests.len(), 2);
}

#[test]
fn an_empty_continuation_page_ends_the_search() {
    let first = search_rpc(vec![search_card("com.example.one", "First")], Some("NEXT"));
    let (apps, requests) = drive(5, [Ok(first), Ok(search_page_rpc(vec![], Some("MORE")))]);
    assert_eq!(ids(&apps.unwrap()), ["com.example.one"]);
    assert_eq!(requests.len(), 2);
}

#[test]
fn a_failed_or_unreadable_continuation_page_is_an_error() {
    for (second, kind) in [
        (
            Err(Error::HttpStatus { status: 500 }),
            ErrorKind::HttpStatus,
        ),
        (
            Ok(search_page_rpc(vec![unreadable_card()], Some("MORE"))),
            ErrorKind::UnexpectedResponse,
        ),
    ] {
        let first = search_rpc(vec![search_card("com.example.one", "First")], Some("NEXT"));
        let (apps, _) = drive(5, [Ok(first), second]);
        assert_eq!(apps.unwrap_err().kind(), kind);
    }
}

fn unreadable_card() -> serde_json::Value {
    serde_json::json!([["moved"]])
}

#[test]
fn without_the_fallback_a_refused_call_is_the_error() {
    for (refused, kind) in [
        (Ok(rejected_rpc("lGYRle", 5)), ErrorKind::RpcStatus),
        (
            Ok("not an envelope".to_owned()),
            ErrorKind::UnexpectedResponse,
        ),
        (
            Err(Error::HttpStatus { status: 404 }),
            ErrorKind::HttpStatus,
        ),
    ] {
        let mut operation = SearchOperation::new(SearchQuery::new("example"), Locale::default())
            .web_page_fallback(false);
        assert_eq!(operation.accept(refused).unwrap_err().kind(), kind);
    }
}
