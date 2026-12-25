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
fn keeps_a_header_image_among_the_screenshots_of_a_chart_card() {
    use crate::test_support::fixtures::{image, rpc, search_card, set_path};

    let header = "https://example.invalid/header.png";
    let mut card = search_card("com.example.listed", "Listed App");
    set_path(&mut card, &[0, 2], serde_json::json!([image(header)]));
    let mut inner = serde_json::json!([]);
    set_path(&mut inner, &[0, 1, 0, 28, 0], serde_json::json!([card]));
    let apps = parse_list(&rpc("vyAe2", inner)).unwrap();
    assert_eq!(apps[0].header_image_url.as_ref().unwrap().as_str(), header);
    assert_eq!(apps[0].screenshot_urls.len(), 1);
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
