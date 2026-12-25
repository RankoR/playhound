use super::*;

#[test]
fn parses_complete_sanitized_app_fixture() {
    let app = parse_app(
        &crate::test_support::fixtures::app_html(),
        AppId::new("com.example.app").unwrap(),
    )
    .unwrap();
    assert_eq!(app.overview.title, "Example App");
    assert_eq!(
        app.overview.description.as_deref(),
        Some("Line one\r\nLine two")
    );
    assert_eq!(app.overview.price.as_ref().unwrap().micros, 1_990_000);
    assert_eq!(app.android_version.as_deref(), Some("7.0"));
    assert_eq!(
        app.overview.developer_id.as_deref(),
        Some("1000000000000000001")
    );
    assert_eq!(
        app.developer_url.as_ref().map(url::Url::as_str),
        Some("https://play.google.com/store/apps/developer?id=Example+Developer")
    );
    assert_eq!(app.histogram.as_ref().unwrap().five_star, 5);
    assert_eq!(app.screenshot_urls[0].host_str(), Some("example.invalid"));
}

#[test]
fn a_blank_developer_link_is_not_a_developer_page() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};

    for link in ["", "  "] {
        let mut root = app_root();
        set_path(&mut root, &[68, 1, 4, 2], serde_json::json!(link));
        let app = parse_app(
            &app_html_from_root(root),
            AppId::new("com.example.app").unwrap(),
        )
        .unwrap();
        assert_eq!(app.developer_url, None);
    }
}

#[test]
fn structural_drift_is_not_reported_as_not_found() {
    let error = parse_app("<html></html>", AppId::new("com.example.app").unwrap()).unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
}

#[test]
fn localized_error_section_is_reported_as_not_found() {
    let html = r#"<html><body><div id="error-section">Страница не найдена.</div></body></html>"#;
    let error = parse_app(html, AppId::new("com.example.missing").unwrap()).unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::NotFound);
}

#[test]
fn tells_pre_registration_apart_from_available_and_unavailable() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};
    use serde_json::json;

    for (status, availability, available) in [
        (json!([2]), Some(Availability::Available), Some(true)),
        (
            json!([1, null, "Example notice"]),
            Some(Availability::PreRegistration),
            Some(false),
        ),
        (
            json!([{"1": 1}]),
            Some(Availability::PreRegistration),
            Some(false),
        ),
        (
            json!([{"1": 2, "3": "Example notice"}]),
            Some(Availability::Available),
            Some(true),
        ),
        (json!([]), Some(Availability::Unavailable), Some(false)),
        (json!([99]), None, None),
        (json!(null), None, None),
    ] {
        let mut root = app_root();
        set_path(&mut root, &[18], status.clone());
        let app = parse_app(
            &app_html_from_root(root),
            AppId::new("com.example.app").unwrap(),
        )
        .unwrap();
        assert_eq!(app.availability, availability, "{status}");
        assert_eq!(app.available, available, "{status}");
    }
}

#[test]
fn parses_current_and_legacy_in_app_purchase_variants() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};
    use serde_json::json;

    let mut range_root = app_root();
    set_path(
        &mut range_root,
        &[19],
        json!(["$0.99 - $49.99 per item", [0]]),
    );
    assert_eq!(
        parse_app(
            &app_html_from_root(range_root),
            AppId::new("com.example.app").unwrap()
        )
        .unwrap()
        .offers_in_app_purchases,
        Some(true)
    );

    let mut null_root = app_root();
    set_path(&mut null_root, &[19], serde_json::Value::Null);
    assert_eq!(
        parse_app(
            &app_html_from_root(null_root),
            AppId::new("com.example.app").unwrap()
        )
        .unwrap()
        .offers_in_app_purchases,
        Some(false)
    );

    let mut legacy_true_root = app_root();
    set_path(&mut legacy_true_root, &[19, 0], json!(1));
    assert_eq!(
        parse_app(
            &app_html_from_root(legacy_true_root),
            AppId::new("com.example.app").unwrap()
        )
        .unwrap()
        .offers_in_app_purchases,
        Some(true)
    );

    let mut legacy_false_root = app_root();
    set_path(&mut legacy_false_root, &[19, 0], json!(0));
    assert_eq!(
        parse_app(
            &app_html_from_root(legacy_false_root),
            AppId::new("com.example.app").unwrap()
        )
        .unwrap()
        .offers_in_app_purchases,
        Some(false)
    );
}

#[test]
fn does_not_report_target_sdk_slot_as_android_version() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};
    use serde_json::json;

    // [140, 1, 0] holds the target SDK (or variant SDK) and must not be
    // reported as the minimum required Android version.
    for target_slot in [json!([[28, "9"]]), json!([[35]])] {
        let mut root = app_root();
        set_path(
            &mut root,
            &[140],
            json!([[null, []], [target_slot, [null, []]]]),
        );
        let app = parse_app(
            &app_html_from_root(root),
            AppId::new("com.example.app").unwrap(),
        )
        .unwrap();
        assert_eq!(app.android_version, None);
    }

    let mut min_os_root = app_root();
    set_path(
        &mut min_os_root,
        &[140],
        json!([[[["1.0"]]], [[[36]], [[[26, "8.0"]]]]]),
    );
    assert_eq!(
        parse_app(
            &app_html_from_root(min_os_root),
            AppId::new("com.example.app").unwrap(),
        )
        .unwrap()
        .android_version
        .as_deref(),
        Some("8.0")
    );

    for empty in ["", "   "] {
        let mut empty_root = app_root();
        set_path(&mut empty_root, &[140, 1, 1, 0, 0, 1], json!(empty));
        assert_eq!(
            parse_app(
                &app_html_from_root(empty_root),
                AppId::new("com.example.app").unwrap(),
            )
            .unwrap()
            .android_version,
            None
        );
    }
}

#[test]
fn falls_back_to_legal_developer_address_when_primary_slot_is_null() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};
    use serde_json::json;

    let mut fallback_root = app_root();
    set_path(&mut fallback_root, &[69, 2], serde_json::Value::Null);
    set_path(
        &mut fallback_root,
        &[69, 4],
        json!([
            "Example Corp",
            ["legal@example.invalid"],
            ["1 Example Way\nExample City"]
        ]),
    );
    let fallback_app = parse_app(
        &app_html_from_root(fallback_root),
        AppId::new("com.example.app").unwrap(),
    )
    .unwrap();
    assert_eq!(
        fallback_app.developer_address.as_deref(),
        Some("1 Example Way\nExample City")
    );

    let mut primary_root = app_root();
    set_path(
        &mut primary_root,
        &[69, 4],
        json!([
            "Example Corp",
            ["legal@example.invalid"],
            ["1 Example Way\nExample City"]
        ]),
    );
    let primary_app = parse_app(
        &app_html_from_root(primary_root),
        AppId::new("com.example.app").unwrap(),
    )
    .unwrap();
    assert_eq!(
        primary_app.developer_address.as_deref(),
        Some("Example address")
    );
}

#[test]
fn prefers_localized_description_and_decodes_html_text_fields() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};
    use serde_json::json;

    let mut root = app_root();
    set_path(
        &mut root,
        &[12, 0, 0, 1],
        json!("Translated &amp; <b>bold</b><br>It&#39;s live"),
    );
    set_path(&mut root, &[73, 0, 1], json!("Fast &amp; reliable"));
    set_path(&mut root, &[144, 1, 1], json!("What&#39;s new<br>Fixes"));

    let app = parse_app(
        &app_html_from_root(root),
        AppId::new("com.example.app").unwrap(),
    )
    .unwrap();
    assert_eq!(
        app.overview.description_html.as_deref(),
        Some("Translated &amp; <b>bold</b><br>It&#39;s live")
    );
    assert_eq!(
        app.overview.description.as_deref(),
        Some("Translated & bold\r\nIt's live")
    );
    assert_eq!(app.overview.summary.as_deref(), Some("Fast & reliable"));
    assert_eq!(app.recent_changes.as_deref(), Some("What's new\r\nFixes"));
}

#[test]
fn marks_machine_translated_descriptions_and_keeps_the_original() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};
    use serde_json::json;

    let app_id = AppId::new("com.example.app").unwrap();
    let original = parse_app(&app_html_from_root(app_root()), app_id.clone()).unwrap();
    assert_eq!(original.description_translation, None);

    let mut root = app_root();
    set_path(
        &mut root,
        &[12],
        json!([
            [[null, "Ligne une<br>Ligne deux"]],
            "English (United States)",
            "French (France)"
        ]),
    );
    let translated = parse_app(&app_html_from_root(root), app_id).unwrap();
    assert_eq!(
        translated.overview.description.as_deref(),
        Some("Ligne une\r\nLigne deux")
    );
    let translation = translated.description_translation.unwrap();
    assert_eq!(
        translation.source_language.as_deref(),
        Some("English (United States)")
    );
    assert_eq!(
        translation.target_language.as_deref(),
        Some("French (France)")
    );
    assert_eq!(
        translation.original_description,
        original.overview.description
    );
    assert_eq!(
        translation.original_description_html,
        original.overview.description_html
    );
}

#[test]
fn reads_every_field_when_the_record_tail_is_folded() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, fold_tail};

    let app_id = AppId::new("com.example.app").unwrap();
    let positional = parse_app(&app_html_from_root(app_root()), app_id.clone()).unwrap();
    assert!(positional.updated.is_some());
    assert!(positional.version.is_some());
    for keep in [1, 60, 100, 141] {
        let folded = fold_tail(&app_root(), keep);
        let parsed = parse_app(&app_html_from_root(folded), app_id.clone()).unwrap();
        assert_eq!(parsed, positional, "first {keep} fields are positional");
    }
}

#[test]
fn folded_record_without_in_app_purchases_reports_false() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, fold_tail, set_path};

    let mut root = app_root();
    set_path(&mut root, &[19], serde_json::Value::Null);
    let app = parse_app(
        &app_html_from_root(fold_tail(&root, 1)),
        AppId::new("com.example.app").unwrap(),
    )
    .unwrap();
    assert_eq!(app.offers_in_app_purchases, Some(false));
}

#[test]
fn details_serialize_as_one_flat_object_and_round_trip() {
    let app = parse_app(
        &crate::test_support::fixtures::app_html(),
        AppId::new("com.example.app").unwrap(),
    )
    .unwrap();
    let json = serde_json::to_string(&app).unwrap();
    assert_eq!(json.matches("\"description\":").count(), 1);
    assert_eq!(json.matches("\"description_html\":").count(), 1);
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["title"], "Example App");
    assert_eq!(value["description"], "Line one\r\nLine two");
    assert_eq!(value["version"], "1.0.0");
    assert_eq!(serde_json::from_str::<AppDetails>(&json).unwrap(), app);

    // JSON written by an earlier version lacks the newer fields.
    value.as_object_mut().unwrap().remove("availability");
    let earlier: AppDetails = serde_json::from_value(value).unwrap();
    assert_eq!(earlier.availability, None);
    assert_eq!(earlier.available, app.available);
}
