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
    let app = card_overview(&search_card("com.example.card", "Example Card")).unwrap();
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
    let app = card_overview(&card).unwrap();
    assert_eq!(app.genre, None);
    assert_eq!(app.installs_text, None);
    assert_eq!(app.content_rating, None);
    assert_eq!(app.header_image_url, None);
    assert_eq!(app.screenshot_urls, Vec::new());
    assert_eq!(app.video_url, None);
}

fn app_id() -> AppId {
    AppId::new("com.example.app").unwrap()
}
