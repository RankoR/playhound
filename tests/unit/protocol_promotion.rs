use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{
        empty_promotion_rpc, promotion_page_rpc, promotion_rpc, rpc, rpc_calls,
        screenshot_promotion_rpc, search_card, search_page_rpc,
    },
};

fn card(id: &str) -> Value {
    search_card(id, "Example App")
}

#[test]
fn both_calls_ask_for_both_layouts_and_the_card_fields() {
    let fields = json!([[1, 10, 14, 20, 52, 69, 73, 79, 80, 95, 96, 97, 101]]);
    let spec = json!([
        [8, [20, 200]],
        null,
        null,
        [1, 122],
        [null, null, null, [[[[7, 1], fields], [[7, 122], fields]]]],
        null,
        null,
        [[[1, 2], [10, 8, 9]]]
    ]);
    let promotion = Promotion::custom("promotion_\"example\"").unwrap();
    let wire = promotion_request(&promotion, &Locale::new("pt", "br").unwrap());
    assert!(wire.query.contains(&("gl".into(), "br".into())));
    assert_eq!(
        rpc_calls(&wire),
        [(
            "WY8VIe".to_owned(),
            json!([[null, spec, [["promotion_\"example\"", 2]]], [1]])
        )]
    );
    let token = PageToken::new("TOKEN").unwrap();
    assert_eq!(
        rpc_calls(&promotion_page_request(&token, &Locale::default())),
        [(
            "qnKhOb".to_owned(),
            json!([[null, spec, null, "TOKEN"], [1]])
        )]
    );
}

#[test]
fn both_layouts_are_read_on_every_page() {
    let cards = || vec![card("com.example.one"), card("com.example.two")];
    let pages = [
        parse_promotion(&promotion_rpc(cards(), Some("NEXT"))),
        parse_promotion(&screenshot_promotion_rpc(cards(), Some("NEXT"))),
        parse_promotion_page(&promotion_page_rpc(cards(), Some("NEXT"))),
        parse_promotion_page(&search_page_rpc(cards(), Some("NEXT"))),
    ];
    for page in pages {
        let page = page.unwrap();
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.items[1].app_id.as_str(), "com.example.two");
        assert_eq!(page.items[1].genre.as_deref(), Some("Tools"));
        assert_eq!(page.items[1].screenshot_urls.len(), 2);
        assert_eq!(page.next_page_token.unwrap().expose(), "NEXT");
    }
}

#[test]
fn an_appended_header_image_is_no_screenshot() {
    let mut card = card("com.example.one");
    let header = card[0][22].clone();
    card[0][2].as_array_mut().unwrap().push(header);
    let body = screenshot_promotion_rpc(vec![card], None);
    let app = parse_promotion(&body).unwrap().items.remove(0);
    let urls = app.screenshot_urls.iter().map(url::Url::as_str);
    assert_eq!(
        urls.collect::<Vec<_>>(),
        [
            "https://example.invalid/shot-1.png",
            "https://example.invalid/shot-2.png"
        ]
    );
}

#[test]
fn a_last_page_has_no_token() {
    let body = promotion_rpc(vec![card("com.example.one")], None);
    assert_eq!(parse_promotion(&body).unwrap().next_page_token, None);
}

#[test]
fn an_unknown_promotion_is_empty() {
    let folded = rpc("WY8VIe", json!([null, [{"4": [], "5": false}]]));
    for body in [empty_promotion_rpc(), folded] {
        let page = parse_promotion(&body).unwrap();
        assert_eq!(page.items, Vec::new());
        assert_eq!(page.next_page_token, None);
    }
}

#[test]
fn unreadable_cards_are_skipped_until_none_is_left() {
    let moved = || json!([["moved"]]);
    let body = promotion_rpc(vec![moved(), card("com.example.one")], None);
    assert_eq!(parse_promotion(&body).unwrap().items.len(), 1);
    for body in [
        promotion_rpc(vec![moved()], None),
        screenshot_promotion_rpc(vec![moved()], None),
    ] {
        let error = parse_promotion(&body).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
}

#[test]
fn unknown_shapes_are_errors() {
    for inner in [
        json!([]),
        json!([null, []]),
        json!([null, [null, []]]),
        json!([null, [null, [[{"30": ["moved"]}]]]]),
    ] {
        let error = parse_promotion(&rpc("WY8VIe", inner)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
    for inner in [json!([]), json!([[null, "moved"]])] {
        let error = parse_promotion_page(&rpc("qnKhOb", inner)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
}
