use super::*;
use crate::test_support::fixtures::{search_html, search_item, search_rpc};

#[test]
fn parses_initial_and_continuation_search_pages() {
    let html = search_html(
        vec![search_item(Some("com.example.one"), "First")],
        Some("NEXT"),
    );
    let (items, token) = parse_initial_search(&html).unwrap();
    assert_eq!(items[0].title, "First");
    assert_eq!(token.unwrap().expose(), "NEXT");

    let body = search_rpc(vec![search_item(Some("com.example.two"), "Second")], None);
    let (items, token) = parse_search_page(&body).unwrap();
    assert_eq!(items[0].app_id.as_str(), "com.example.two");
    assert!(token.is_none());
}

#[test]
fn parses_current_store_search_cards_without_treating_tracking_data_as_a_token() {
    let html = crate::test_support::fixtures::current_search_html(Some("CURRENT_TOKEN"));
    let (items, token) = parse_initial_search(&html).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].app_id.as_str(), "com.example.current");
    assert_eq!(items[0].title, "Current Search App");
    assert!(token.is_none());
}

#[test]
fn discovers_current_results_after_a_featured_section() {
    let html = crate::test_support::fixtures::current_search_html_after_featured_section();
    let (items, token) = parse_initial_search(&html).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].app_id.as_str(), "com.example.current");
    assert!(token.is_none());
}

#[test]
fn skips_item_without_identity() {
    let html = search_html(vec![search_item(None, "Missing")], None);
    assert_eq!(parse_initial_search(&html).unwrap().0, Vec::new());
}

#[test]
fn parses_hero_section_before_cards_and_extracts_real_continuation_token() {
    let html = crate::test_support::fixtures::current_search_hero_html(
        "com.example.hero",
        true,
        "com.example.card",
        Some("REAL_CONT_TOKEN"),
        Some("IMPRESSION_TOKEN"),
    );
    let (items, token) = parse_initial_search(&html).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].app_id.as_str(), "com.example.hero");
    assert_eq!(items[0].developer_id.as_deref(), Some("HERO_DEV"));
    assert_eq!(items[0].price.as_ref().unwrap().micros, 4_990_000);
    assert_eq!(items[0].score_text.as_deref(), Some("4.7"));
    assert_eq!(items[0].summary.as_deref(), Some("Fast & simple"));
    assert_eq!(
        items[0].description.as_deref(),
        Some("Fast & simple, in full")
    );
    assert_eq!(
        items[0].description_html.as_deref(),
        Some("Fast &amp; simple, in full")
    );
    assert_eq!(items[1].app_id.as_str(), "com.example.card");
    assert_eq!(items[1].developer_id, None);
    assert_eq!(items[1].summary, None);
    assert_eq!(
        items[1].description.as_deref(),
        Some("Cards & more\r\nLine")
    );
    assert_eq!(
        items[1].description_html.as_deref(),
        Some("Cards &amp; more<br>Line")
    );
    assert_eq!(token.unwrap().expose(), "REAL_CONT_TOKEN");
}

#[test]
fn hero_falls_back_to_details_url_and_deduplicates_cards() {
    let html = crate::test_support::fixtures::current_search_hero_html(
        "com.example.hero",
        false,
        "com.example.hero",
        None,
        Some("IMPRESSION_TOKEN"),
    );
    let (items, token) = parse_initial_search(&html).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].app_id.as_str(), "com.example.hero");
    assert_eq!(items[0].title, "Example Hero App");
    assert_eq!(items[0].developer_id.as_deref(), Some("HERO_DEV"));
    assert_eq!(items[0].price.as_ref().unwrap().micros, 4_990_000);
    assert_eq!(items[0].summary.as_deref(), Some("Fast & simple"));
    assert!(token.is_none());
}

#[test]
fn empty_ds4_no_results_returns_empty_without_falling_back_to_ds1() {
    let html = crate::test_support::fixtures::current_empty_search_with_nav_ds1_html();
    let (items, token) = parse_initial_search(&html).unwrap();
    assert_eq!(items, Vec::new());
    assert!(token.is_none());
}

#[test]
fn unrecognized_ds4_without_legacy_ds1_is_unexpected_response() {
    let html = crate::test_support::fixtures::current_unknown_ds4_html();
    let error = parse_initial_search(&html).unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
}

#[test]
fn notice_above_unparsable_results_is_unexpected_response() {
    use crate::test_support::fixtures::{html_data, set_path};

    for (slot, value) in [
        (22, serde_json::json!(["moved"])),
        (23, serde_json::json!(["moved"])),
    ] {
        let mut ds4 = serde_json::json!([]);
        set_path(
            &mut ds4,
            &[0, 1, 0, 25],
            serde_json::json!(["Showing results for"]),
        );
        set_path(&mut ds4, &[0, 1, 1, slot], value);
        let error = parse_initial_search(&html_data("ds:4", &ds4)).unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
    }
}

#[test]
fn parses_results_below_search_notice_banner() {
    use crate::test_support::fixtures::{current_search_card, html_data, set_path};

    let card = current_search_card("com.example.corrected", "Corrected App", "Summary");
    let mut ds4 = serde_json::json!([]);
    set_path(
        &mut ds4,
        &[0, 1, 0, 25],
        serde_json::json!(["Showing results for"]),
    );
    set_path(&mut ds4, &[0, 1, 1, 22, 0], serde_json::json!([[card]]));
    set_path(
        &mut ds4,
        &[0, 1, 1, 22, 1, 3, 1],
        serde_json::json!("NEXT_PAGE"),
    );

    let (items, token) = parse_initial_search(&html_data("ds:4", &ds4)).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].app_id.as_str(), "com.example.corrected");
    assert_eq!(token.unwrap().expose(), "NEXT_PAGE");
}

#[test]
fn empty_ds4_sections_is_unexpected_response() {
    use crate::test_support::fixtures::{html_data, set_path};

    let mut ds4 = serde_json::json!([]);
    set_path(&mut ds4, &[0, 1], serde_json::json!([]));
    let error = parse_initial_search(&html_data("ds:4", &ds4)).unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
}
