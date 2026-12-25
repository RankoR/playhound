use super::*;
use crate::test_support::fixtures::{app_root, search_card, set_path};

#[test]
fn query_param_extracts_and_decodes_absolute_and_relative_urls() {
    assert_eq!(
        query_param(
            "https://play.google.com/store/apps/dev?id=EXAMPLE_DEV",
            "id"
        )
        .as_deref(),
        Some("EXAMPLE_DEV")
    );
    assert_eq!(
        query_param(
            "/store/apps/developer?id=Example+Studio%20Inc.&hl=en#top",
            "id"
        )
        .as_deref(),
        Some("Example Studio Inc.")
    );
    assert_eq!(
        query_param("/store/apps/developer?hl=en#id=IGNORED", "id"),
        None
    );
    assert_eq!(query_param("/store/apps/developer?id=&hl=en", "id"), None);
}

#[test]
fn developer_id_is_the_numeric_one_and_never_the_name_from_the_link() {
    let mut record = app_root();
    let app = record_overview(&record, app_id()).unwrap();
    assert_eq!(app.developer_id.as_deref(), Some("1000000000000000001"));
    set_path(&mut record, &[68, 2], serde_json::Value::Null);
    let app = record_overview(&record, app_id()).unwrap();
    assert_eq!(app.developer_id, None);
}

#[test]
fn record_prefers_the_translated_description() {
    let mut record = app_root();
    let app = record_overview(&record, app_id()).unwrap();
    assert_eq!(
        app.description_html.as_deref(),
        Some("Line one<br>Line two")
    );
    set_path(
        &mut record,
        &[12, 0, 0, 1],
        serde_json::json!("Ligne une<br>Ligne deux"),
    );
    let app = record_overview(&record, app_id()).unwrap();
    assert_eq!(app.description.as_deref(), Some("Ligne une\r\nLigne deux"));
    assert_eq!(
        app.description_html.as_deref(),
        Some("Ligne une<br>Ligne deux")
    );
}

#[test]
fn featured_result_equals_the_overview_of_the_details_record() {
    let mut hero = serde_json::json!([]);
    set_path(&mut hero, &[16, 2], app_root());
    set_path(
        &mut hero,
        &[16, 11, 0, 0],
        serde_json::json!("com.example.app"),
    );
    assert_eq!(
        hero_overview(&hero).unwrap(),
        record_overview(&app_root(), app_id()).unwrap()
    );
}

#[test]
fn card_carries_the_listing_media_and_labels() {
    let app = card_overview(&search_card("com.example.card", "Example Card")[0]).unwrap();
    assert_eq!(app.genre.as_deref(), Some("Tools"));
    assert_eq!(app.installs_text.as_deref(), Some("1,000+"));
    assert_eq!(app.content_rating.as_deref(), Some("Everyone"));
    assert_eq!(
        app.header_image_url.unwrap().as_str(),
        "https://example.invalid/header.png"
    );
    let shots = app.screenshot_urls.iter().map(Url::as_str);
    assert_eq!(
        shots.collect::<Vec<_>>(),
        [
            "https://example.invalid/shot-1.png",
            "https://example.invalid/shot-2.png"
        ]
    );
    assert_eq!(
        app.video_url.unwrap().as_str(),
        "https://example.invalid/video"
    );
}

#[test]
fn card_without_media_and_labels_is_still_read() {
    let card = serde_json::json!([[
        ["com.example.card", 7],
        null,
        [],
        "Example Card",
        [],
        "",
        {"13": []}
    ]]);
    let app = card_overview(&card[0]).unwrap();
    assert_eq!(app.genre, None);
    assert_eq!(app.installs_text, None);
    assert_eq!(app.content_rating, None);
    assert_eq!(app.header_image_url, None);
    assert_eq!(app.screenshot_urls, Vec::new());
    assert_eq!(app.video_url, None);
}

/// An offer at 75 percent off, as records and cards hold it.
fn sale_offer() -> serde_json::Value {
    let mut offer = serde_json::json!([
        null,
        [
            [500_000, "USD", "$0.50"],
            [1_990_000, "USD", "$1.99"],
            null,
            [75, null, null, "75% off"]
        ]
    ]);
    let ends = serde_json::json!([[1_800_000_000], "Sale ends in 5 days"]);
    set_path(&mut offer, &[14], ends);
    offer
}

#[test]
fn reads_a_running_sale_from_records_and_cards() {
    let mut record = app_root();
    set_path(&mut record, &[57, 0, 0, 0, 0], sale_offer());
    let mut card = search_card("com.example.app", "Example App");
    set_path(&mut card, &[0, 8], sale_offer());
    for app in [
        record_overview(&record, app_id()).unwrap(),
        card_overview(&card[0]).unwrap(),
    ] {
        assert_eq!(app.price.unwrap().micros, 500_000);
        assert_eq!(app.is_free, Some(false));
        let sale = app.sale.unwrap();
        assert_eq!(sale.original_price.formatted.as_deref(), Some("$1.99"));
        assert_eq!(sale.discount_percent, Some(75));
        assert_eq!(sale.ends.unwrap().as_second(), 1_800_000_000);
    }
}

#[test]
fn a_paid_application_at_full_discount_is_free_for_now() {
    let mut offer = sale_offer();
    set_path(&mut offer, &[1, 0], serde_json::json!([0, "USD", ""]));
    set_path(&mut offer, &[1, 3, 0], serde_json::json!(100));
    let mut record = app_root();
    set_path(&mut record, &[57, 0, 0, 0, 0], offer.clone());
    let mut card = search_card("com.example.app", "Example App");
    set_path(&mut card, &[0, 8], offer);
    for app in [
        record_overview(&record, app_id()).unwrap(),
        card_overview(&card[0]).unwrap(),
    ] {
        assert_eq!(app.is_free, Some(true));
        let sale = app.sale.unwrap();
        assert_eq!(sale.original_price.micros, 1_990_000);
        assert_eq!(sale.discount_percent, Some(100));
    }
}

#[test]
fn an_offer_without_an_original_price_is_no_sale() {
    let app = record_overview(&app_root(), app_id()).unwrap();
    assert_eq!(app.price.unwrap().micros, 1_990_000);
    assert_eq!(app.sale, None);

    let mut record = app_root();
    set_path(&mut record, &[57], serde_json::Value::Null);
    let app = record_overview(&record, app_id()).unwrap();
    assert_eq!((app.price, app.is_free, app.sale), (None, None, None));
}

#[test]
fn reads_in_app_prices_and_play_pass_from_records_and_cards() {
    let range = Some("$0.99 - $9.99 per item");
    let mut record = app_root();
    let app = record_overview(&record, app_id()).unwrap();
    assert_eq!(app.in_app_price_range.as_deref(), range);
    assert_eq!(app.in_play_pass, Some(true));
    // The form for an application in pre-registration, without prices yet.
    set_path(&mut record, &[19], serde_json::json!([null, [true]]));
    set_path(&mut record, &[94], serde_json::Value::Null);
    let app = record_overview(&record, app_id()).unwrap();
    assert_eq!(app.in_app_price_range, None);
    assert_eq!(app.in_play_pass, Some(false));

    let mut card = search_card("com.example.app", "Example App");
    let app = card_overview(&card[0]).unwrap();
    assert_eq!(app.in_app_price_range.as_deref(), range);
    assert_eq!(app.in_play_pass, Some(false));
    let badge = serde_json::json!([[["playpass_family", 39]]]);
    set_path(&mut card, &[0, 33], badge);
    assert_eq!(card_overview(&card[0]).unwrap().in_play_pass, Some(true));
}

fn app_id() -> AppId {
    AppId::new("com.example.app").unwrap()
}
