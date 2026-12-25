use serde_json::json;

use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{home_chart_block, home_row, home_rpc, rejected_rpc, rpc},
};

const PHONE: DeviceType = DeviceType::Phone;

#[test]
fn reads_rows_with_applications_and_the_link_to_the_full_list() {
    let sections = vec![
        home_row("First row", &["com.example.one", "com.example.two"]),
        home_row("Second row", &["com.example.three"]),
    ];
    let page = parse_home(&home_rpc("w3QCWb", sections, Some("NEXT")), PHONE).unwrap();
    let rows = &page.rows;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].title, "First row");
    assert_eq!(rows[0].apps.len(), 2);
    assert_eq!(rows[0].apps[1].app_id.as_str(), "com.example.two");
    assert_eq!(
        rows[0].apps[1].developer.as_deref(),
        Some("Example Developer")
    );
    assert_eq!(
        rows[0].more_url.as_ref().unwrap().as_str(),
        "https://play.google.com/store/apps/collection/cluster?gsr=EXAMPLE"
    );
    assert_eq!(page.next_page_token.unwrap().expose(), "NEXT");
}

#[test]
fn a_row_without_a_link_is_complete() {
    let mut row = home_row("Row", &["com.example.one"]);
    row[21][1][2] = Value::Null;
    let page = parse_home(&home_rpc("di6f4", vec![row], None), DeviceType::Tv).unwrap();
    assert_eq!(page.rows[0].more_url, None);
    assert_eq!(page.next_page_token, None);
}

#[test]
fn unknown_rows_are_skipped_when_others_are_readable() {
    let sections = vec![
        json!([null, null, null, ["TRACKING"], { "54": ["unknown"] }]),
        home_chart_block(),
        home_row("Row", &["com.example.one"]),
        json!(["moved"]),
    ];
    let page = parse_home(&home_rpc("w3QCWb", sections, None), PHONE).unwrap();
    assert_eq!(page.rows.len(), 1);
    assert!(page.has_unreadable_rows);
}

#[test]
fn reports_unreadable_rows_and_rejects_unknown_pages() {
    let mut unreadable_cards = home_row("Row", &["com.example.one"]);
    unreadable_cards[21][0] = json!([["moved"], ["moved"]]);
    let mut untitled = home_row("Row", &["com.example.one"]);
    untitled[21][1] = Value::Null;
    for section in [unreadable_cards, untitled, json!(["moved"])] {
        let body = home_rpc("w3QCWb", vec![home_chart_block(), section], Some("NEXT"));
        let page = parse_home(&body, PHONE).unwrap();
        assert_eq!(page.rows, []);
        assert!(page.has_unreadable_rows);
        assert_eq!(page.next_page_token.unwrap().expose(), "NEXT");
    }
    for payload in [
        json!([]),
        json!([[]]),
        json!([null]),
        json!([["moved"]]),
        json!([[null, "moved"]]),
    ] {
        let error = parse_home(&rpc("w3QCWb", payload), PHONE).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
}

#[test]
fn a_page_without_rows_is_empty() {
    // Without anything, with a token only, and with the chart block only.
    for (body, token) in [
        (
            rpc(
                "w3QCWb",
                json!([[null, null, null, [], true, ["TRACKING"]]]),
            ),
            None,
        ),
        (
            rpc("w3QCWb", json!([[null, null, null, [null, "NEXT"], false]])),
            Some("NEXT"),
        ),
        (home_rpc("w3QCWb", vec![home_chart_block()], None), None),
    ] {
        let page = parse_home(&body, PHONE).unwrap();
        assert_eq!(page.rows, []);
        assert!(!page.has_unreadable_rows);
        assert_eq!(page.next_page_token.as_ref().map(PageToken::expose), token);
    }
}

#[test]
fn an_unknown_category_is_an_rpc_status() {
    let error = parse_home(&rejected_rpc("w3QCWb", 13), PHONE).unwrap_err();
    assert!(matches!(error, Error::RpcStatus { code: 13, .. }));
}
