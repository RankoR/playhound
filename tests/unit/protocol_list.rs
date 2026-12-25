use super::*;

#[test]
fn parses_list_fixture() {
    let apps = parse_list(&crate::test_support::fixtures::list_rpc()).unwrap();
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].app_id.as_str(), "com.example.listed");
    assert_eq!(apps[0].price.as_ref().unwrap().micros, 0);
    assert_eq!(apps[0].developer_id, None);
    assert_eq!(apps[0].summary, None);
    assert_eq!(
        apps[0].description.as_deref(),
        Some("Listed & great\r\nApp")
    );
    assert_eq!(
        apps[0].description_html.as_deref(),
        Some("Listed &amp; great<br><b>App</b>")
    );
}

#[test]
fn empty_chart_returns_empty_vec() {
    for inner in [
        serde_json::json!([[null, null, null, [], false, ["TOKEN"]]]),
        serde_json::json!([[{"4": [], "5": false, "6": ["TOKEN"]}]]),
    ] {
        let apps = parse_list(&crate::test_support::fixtures::rpc("vyAe2", inner)).unwrap();
        assert_eq!(apps, Vec::new());
    }
}

#[test]
fn invalid_list_root_is_unexpected_response() {
    for inner in [
        serde_json::json!([]),
        serde_json::json!([[]]),
        serde_json::json!([[null, [[["unknown"]]]]]),
        // A chart whose cards are all in an unknown format.
        serde_json::json!([[null, [[{"29": [[["moved"], ["moved"]]]}]]]]),
    ] {
        let error = parse_list(&crate::test_support::fixtures::rpc("vyAe2", inner)).unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
    }
}
