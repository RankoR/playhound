use super::*;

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
    let link = serde_json::json!([
        null,
        null,
        null,
        null,
        [null, null, "/store/apps/developer?id=Example+Studio"]
    ]);
    let mut record = serde_json::json!([]);
    crate::test_support::fixtures::set_path(
        &mut record,
        &[68],
        serde_json::json!(["Example Studio", link, "1234567890123456789"]),
    );
    assert_eq!(
        developer_id(&record).as_deref(),
        Some("1234567890123456789")
    );
    crate::test_support::fixtures::set_path(&mut record, &[68, 2], serde_json::Value::Null);
    assert_eq!(developer_id(&record), None);
}

#[test]
fn featured_result_prefers_the_translated_description_like_details() {
    use crate::test_support::fixtures::{app_root, set_path};

    let mut record = app_root();
    assert_eq!(
        description_html(&record).as_deref(),
        Some("Line one<br>Line two")
    );
    set_path(
        &mut record,
        &[12, 0, 0, 1],
        serde_json::json!("Ligne une<br>Ligne deux"),
    );
    let mut hero = serde_json::json!([]);
    set_path(&mut hero, &[16, 2], record);
    set_path(
        &mut hero,
        &[16, 11, 0, 0],
        serde_json::json!("com.example.hero"),
    );
    let app = hero_overview(&hero).unwrap();
    assert_eq!(app.description.as_deref(), Some("Ligne une\r\nLigne deux"));
    assert_eq!(
        app.description_html.as_deref(),
        Some("Ligne une<br>Ligne deux")
    );
}
