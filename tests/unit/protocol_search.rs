use super::*;
use crate::test_support::fixtures::{
    empty_search_rpc, rejected_rpc, search_card, search_page_rpc, search_rpc,
};

#[test]
fn parses_search_call_and_continuation_pages_alike() {
    let body = search_rpc(vec![search_card("com.example.one", "First")], Some("NEXT"));
    let first = parse_search(&body).unwrap();
    assert_eq!(first.items[0].title, "First");
    assert_eq!(first.next_page_token.unwrap().expose(), "NEXT");

    let body = search_page_rpc(vec![search_card("com.example.two", "Second")], None);
    let second = parse_search_page(&body).unwrap();
    assert_eq!(second.items[0].app_id.as_str(), "com.example.two");
    assert_eq!(second.items[0].is_free, Some(true));
    assert_eq!(second.items[0].price.as_ref().unwrap().micros, 0);
    assert!(second.next_page_token.is_none());
}

#[test]
fn search_without_results_is_empty_and_unknown_shapes_are_errors() {
    let folded = serde_json::json!([[{"4": [], "5": false, "6": ["TRACKING"]}]]);
    for body in [
        empty_search_rpc(),
        crate::test_support::fixtures::rpc("lGYRle", folded),
    ] {
        let page = parse_search(&body).unwrap();
        assert_eq!(page.items, Vec::new());
        assert!(page.next_page_token.is_none());
    }

    for inner in [
        serde_json::json!([]),
        serde_json::json!([["unknown"]]),
        serde_json::json!([[null, [[["unknown"]]]]]),
    ] {
        let body = crate::test_support::fixtures::rpc("lGYRle", inner.clone());
        assert_eq!(
            parse_search(&body).unwrap_err().kind(),
            crate::ErrorKind::UnexpectedResponse
        );
        let body = crate::test_support::fixtures::rpc("qnKhOb", inner);
        assert_eq!(
            parse_search_page(&body).unwrap_err().kind(),
            crate::ErrorKind::UnexpectedResponse
        );
    }
    assert_eq!(
        parse_search(&rejected_rpc("lGYRle", 3)).unwrap_err().kind(),
        crate::ErrorKind::RpcStatus
    );
}

#[test]
fn parses_current_store_search_cards_without_treating_tracking_data_as_a_token() {
    let html = crate::test_support::fixtures::current_search_html(Some("CURRENT_TOKEN"));
    let SearchPage {
        items,
        next_page_token: token,
        ..
    } = parse_search_html(&html).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].app_id.as_str(), "com.example.current");
    assert_eq!(items[0].title, "Current Search App");
    assert!(token.is_none());
}

#[test]
fn discovers_current_results_after_a_featured_section() {
    let html = crate::test_support::fixtures::current_search_html_after_featured_section();
    let SearchPage {
        items,
        next_page_token: token,
        ..
    } = parse_search_html(&html).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].app_id.as_str(), "com.example.current");
    assert!(token.is_none());
}

#[test]
fn skips_card_without_identity() {
    let body = search_rpc(
        vec![
            serde_json::json!([["broken"]]),
            search_card("com.example.one", "First"),
        ],
        None,
    );
    let page = parse_search(&body).unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].app_id.as_str(), "com.example.one");
}

#[test]
fn drops_only_the_header_image_that_google_appends_to_screenshots() {
    use crate::test_support::fixtures::{image, set_path};

    let header = "https://example.invalid/header.png";
    let shot = "https://example.invalid/shot.png";
    for (sent, expected) in [
        (vec![shot, header], vec![shot]),
        (vec![header, shot, header], vec![header, shot]),
        (vec![header, shot], vec![header, shot]),
        (vec![], vec![]),
    ] {
        let mut card = search_card("com.example.one", "First");
        let images: Vec<_> = sent.into_iter().map(image).collect();
        set_path(&mut card, &[0, 2], images.into());
        let page = parse_search(&search_rpc(vec![card], None)).unwrap();
        let urls = page.items[0].screenshot_urls.iter().map(url::Url::as_str);
        assert_eq!(urls.collect::<Vec<_>>(), expected);
    }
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
    let SearchPage {
        items,
        next_page_token: token,
        ..
    } = parse_search_html(&html).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].app_id.as_str(), "com.example.hero");
    assert_eq!(
        items[0].developer_id.as_deref(),
        Some("1000000000000000002")
    );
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
    let SearchPage {
        items,
        next_page_token: token,
        ..
    } = parse_search_html(&html).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].app_id.as_str(), "com.example.hero");
    assert_eq!(items[0].title, "Example Hero App");
    assert_eq!(
        items[0].developer_id.as_deref(),
        Some("1000000000000000002")
    );
    assert_eq!(items[0].price.as_ref().unwrap().micros, 4_990_000);
    assert_eq!(items[0].summary.as_deref(), Some("Fast & simple"));
    assert!(token.is_none());
}

#[test]
fn empty_ds4_no_results_returns_empty_without_falling_back_to_ds1() {
    let html = crate::test_support::fixtures::current_empty_search_with_nav_ds1_html();
    let SearchPage {
        items,
        next_page_token: token,
        ..
    } = parse_search_html(&html).unwrap();
    assert_eq!(items, Vec::new());
    assert!(token.is_none());
}

#[test]
fn unrecognized_ds4_without_legacy_ds1_is_unexpected_response() {
    let html = crate::test_support::fixtures::current_unknown_ds4_html();
    let error = parse_search_html(&html).unwrap_err();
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
        let error = parse_search_html(&html_data("ds:4", &ds4)).unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
    }
}

#[test]
fn a_featured_result_does_not_hide_unreadable_cards() {
    use crate::test_support::fixtures::{app_root, html_data, set_path};

    let mut hero = serde_json::json!([]);
    set_path(&mut hero, &[16, 2], app_root());
    let id = serde_json::json!("com.example.hero");
    set_path(&mut hero, &[16, 11, 0, 0], id);
    for (cards, readable) in [
        (serde_json::json!([]), true),
        (serde_json::json!([[["moved"]], [["moved"]]]), false),
    ] {
        let mut ds4 = serde_json::json!([]);
        set_path(&mut ds4, &[0, 1, 0, 23], hero.clone());
        set_path(&mut ds4, &[0, 1, 1, 22, 0], cards);
        let page = parse_search_html(&html_data("ds:4", &ds4));
        assert_eq!(page.is_ok(), readable);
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

    let SearchPage {
        items,
        next_page_token: token,
        ..
    } = parse_search_html(&html_data("ds:4", &ds4)).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].app_id.as_str(), "com.example.corrected");
    assert_eq!(token.unwrap().expose(), "NEXT_PAGE");
}

#[test]
fn empty_ds4_sections_is_unexpected_response() {
    use crate::test_support::fixtures::{html_data, set_path};

    let mut ds4 = serde_json::json!([]);
    set_path(&mut ds4, &[0, 1], serde_json::json!([]));
    let error = parse_search_html(&html_data("ds:4", &ds4)).unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
}
