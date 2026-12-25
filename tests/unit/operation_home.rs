use super::*;
use crate::{
    Category, DeviceType, Error, ErrorKind,
    test_support::fixtures::{home_row, home_rpc, rpc_calls},
};

#[allow(clippy::unnecessary_wraps)]
fn page(titles: &[&str], token: Option<&str>) -> Result<String> {
    let rows = titles
        .iter()
        .map(|title| home_row(title, &["com.example.app"]))
        .collect();
    Ok(home_rpc("w3QCWb", rows, token))
}

/// Feeds the outcomes to the operation and returns the row titles with the number of requests.
fn drive(
    limit: usize,
    outcomes: impl IntoIterator<Item = Result<String>>,
) -> (Result<Vec<String>>, usize) {
    let query = HomeQuery::new(Category::Application).limit(limit);
    let mut operation = HomeOperation::new(query, Locale::default());
    let mut outcomes = outcomes.into_iter();
    let mut requests = 0;
    while operation.next_request().is_some() {
        requests += 1;
        if let Err(error) = operation.accept(outcomes.next().expect("scripted outcome")) {
            return (Err(error), requests);
        }
    }
    assert!(outcomes.next().is_none(), "unused scripted outcome");
    let titles = operation.finish().into_iter().map(|row| row.title);
    (Ok(titles.collect()), requests)
}

#[test]
fn follows_tokens_up_to_the_limit() {
    let pages = || [page(&["A", "B"], Some("P2")), page(&["C", "D"], Some("P3"))];
    let (rows, requests) = drive(3, pages());
    assert_eq!(rows.unwrap(), ["A", "B", "C"]);
    assert_eq!(requests, 2);
    let (rows, requests) = drive(9, pages().into_iter().chain([page(&["E"], None)]));
    assert_eq!(rows.unwrap(), ["A", "B", "C", "D", "E"]);
    assert_eq!(requests, 3);
}

#[test]
fn sends_the_token_with_the_same_query() {
    let query = HomeQuery::new(Category::Game).device(DeviceType::Tv);
    let mut operation = HomeOperation::new(query, Locale::default());
    let first = rpc_calls(&operation.next_request().unwrap());
    let rows = vec![home_row("A", &["com.example.app"])];
    operation
        .accept(Ok(home_rpc("di6f4", rows, Some("P2"))))
        .unwrap();
    let mut second = rpc_calls(&operation.next_request().unwrap());
    assert_eq!(second[0].1[0][1][0][3], "P2");
    second[0].1[0][1][0].as_array_mut().unwrap().truncate(2);
    assert_eq!(second, first);
}

#[test]
fn a_page_without_rows_does_not_end_the_list() {
    let (rows, requests) = drive(5, [page(&[], Some("P2")), page(&["A"], None)]);
    assert_eq!(rows.unwrap(), ["A"]);
    assert_eq!(requests, 2);
}

#[test]
fn repeated_tokens_and_endless_empty_pages_end_the_list() {
    let (rows, requests) = drive(9, [page(&["A"], Some("P2")), page(&["B"], Some("P2"))]);
    assert_eq!(rows.unwrap(), ["A", "B"]);
    assert_eq!(requests, 2);
    let (rows, requests) = drive(9, ["P2", "P3", "P4"].map(|token| page(&[], Some(token))));
    assert_eq!(rows.unwrap(), Vec::<String>::new());
    assert_eq!(requests, 3);
}

#[test]
fn unreadable_rows_fail_the_call_only_when_no_row_is_readable() {
    let unreadable = |token| {
        let rows = vec![serde_json::json!(["moved"])];
        Ok(home_rpc("w3QCWb", rows, token))
    };
    for pages in [
        [page(&["A"], Some("P2")), unreadable(None)],
        [unreadable(Some("P2")), page(&["A"], None)],
    ] {
        assert_eq!(drive(9, pages).0.unwrap(), ["A"]);
    }
    let (rows, requests) = drive(9, [unreadable(Some("P2")), unreadable(None)]);
    assert_eq!(rows.unwrap_err().kind(), ErrorKind::UnexpectedResponse);
    assert_eq!(requests, 2);
}

#[test]
fn a_failed_page_is_an_error() {
    let failed = Err(Error::HttpStatus { status: 500 });
    let (rows, _) = drive(9, [page(&["A"], Some("P2")), failed]);
    assert_eq!(rows.unwrap_err().kind(), ErrorKind::HttpStatus);
}
