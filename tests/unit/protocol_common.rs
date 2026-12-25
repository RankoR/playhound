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
fn developer_id_handles_urls_plain_values_and_empty_inputs() {
    assert_eq!(
        developer_id(Some(
            "https://play.google.com/store/apps/dev?id=EXAMPLE_DEV".into()
        ))
        .as_deref(),
        Some("EXAMPLE_DEV")
    );
    assert_eq!(
        developer_id(Some(
            "/store/apps/developer?id=Example+Studio%20Inc.&hl=en".into()
        ))
        .as_deref(),
        Some("Example Studio Inc.")
    );
    assert_eq!(
        developer_id(Some("/store/apps/developer?hl=en".into())),
        None
    );
    assert_eq!(
        developer_id(Some("EXAMPLE_DEV".into())).as_deref(),
        Some("EXAMPLE_DEV")
    );
    assert_eq!(developer_id(Some("   ".into())), None);
    assert_eq!(developer_id(None), None);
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
