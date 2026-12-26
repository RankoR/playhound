use super::*;

#[test]
fn parses_complete_sanitized_app_fixture() {
    let app = parse_app_html(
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
    assert_eq!(
        app.overview.screenshot_urls[0].host_str(),
        Some("example.invalid")
    );
}

#[test]
fn unreadable_certificates_do_not_affect_the_other_fields() {
    use crate::test_support::fixtures::{app_root, apps_rpc, set_path};

    let parse = |root| {
        let app_ids = [AppId::new("com.example.app").unwrap()];
        let mut apps = parse_apps(&apps_rpc([(0, Ok(root))]), &app_ids).unwrap();
        apps.remove(0).unwrap()
    };
    let expected = parse(app_root());
    assert_eq!(
        expected.signing_certificates.as_ref().map(Vec::len),
        Some(1)
    );
    let mut root = app_root();
    set_path(&mut root, &[71, 0, 1], serde_json::json!("other"));
    assert_eq!(
        parse(root),
        AppDetails {
            signing_certificates: None,
            ..expected
        }
    );
}

#[test]
fn certificates_on_the_web_page_are_unknown() {
    use crate::test_support::fixtures::{app_html_from_root, app_root};

    let root = app_root();
    assert!(signing_certificates(&root).is_some());
    let app = parse_app_html(
        &app_html_from_root(root),
        AppId::new("com.example.app").unwrap(),
    )
    .unwrap();
    assert!(app.from_web_page);
    assert_eq!(app.signing_certificates, None);
}

#[test]
fn a_blank_developer_link_is_not_a_developer_page() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};

    for link in ["", "  "] {
        let mut root = app_root();
        set_path(&mut root, &[68, 1, 4, 2], serde_json::json!(link));
        let app = parse_app_html(
            &app_html_from_root(root),
            AppId::new("com.example.app").unwrap(),
        )
        .unwrap();
        assert_eq!(app.developer_url, None);
    }
}

#[test]
fn a_page_without_details_is_not_reported_as_not_found() {
    for html in [
        "<html></html>",
        r#"<html><body><div id="error-section">Страница не найдена.</div></body></html>"#,
        "<html><body>We're sorry, but your computer may be sending automated queries.</body></html>",
        "<html><body>The requested URL was not found on this server.</body></html>",
    ] {
        let error = parse_app_html(html, AppId::new("com.example.app").unwrap()).unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse, "{html}");
    }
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
        let app = parse_app_html(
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
        parse_app_html(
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
        parse_app_html(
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
        parse_app_html(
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
        parse_app_html(
            &app_html_from_root(legacy_false_root),
            AppId::new("com.example.app").unwrap()
        )
        .unwrap()
        .offers_in_app_purchases,
        Some(false)
    );
}

#[test]
fn marks_details_that_come_from_the_web_page() {
    use crate::test_support::fixtures::{app_html, app_root, apps_rpc};

    let app_id = AppId::new("com.example.app").unwrap();
    let page = parse_app_html(&app_html(), app_id.clone()).unwrap();
    assert!(page.from_web_page);
    let answers = parse_apps(&apps_rpc([(0, Ok(app_root()))]), &[app_id]).unwrap();
    let app = answers.into_iter().next().unwrap().unwrap();
    assert!(!app.from_web_page);
    let older = serde_json::to_value(&app).unwrap();
    let mut older = older.as_object().unwrap().clone();
    older.remove("from_web_page");
    assert_eq!(
        serde_json::from_value::<AppDetails>(older.into()).unwrap(),
        app
    );
}

#[test]
fn reads_the_ads_declaration() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};

    let mut root = app_root();
    let app_id = AppId::new("com.example.app").unwrap();
    let app = parse_app_html(&app_html_from_root(root.clone()), app_id.clone()).unwrap();
    assert_eq!(app.contains_ads, Some(true));
    set_path(&mut root, &[48], serde_json::Value::Null);
    let app = parse_app_html(&app_html_from_root(root), app_id).unwrap();
    assert_eq!(app.contains_ads, Some(false));
}

#[test]
fn reads_the_content_rating_details_and_the_government_badge() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};

    let app_id = AppId::new("com.example.app").unwrap();
    let mut root = app_root();
    let app = parse_app_html(&app_html_from_root(root.clone()), app_id.clone()).unwrap();
    assert_eq!(app.content_descriptors.as_deref(), Some("Violence, Blood"));
    assert_eq!(app.interactive_elements.as_deref(), Some("Users Interact"));
    assert_eq!(app.is_government, Some(true));
    for path in [&[9, 2][..], &[9, 3], &[168]] {
        set_path(&mut root, path, serde_json::Value::Null);
    }
    let app = parse_app_html(&app_html_from_root(root), app_id).unwrap();
    assert_eq!(app.content_descriptors, None);
    assert_eq!(app.interactive_elements, None);
    assert_eq!(app.is_government, Some(false));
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
        let app = parse_app_html(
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
        parse_app_html(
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
            parse_app_html(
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
fn reads_the_contact_and_legal_data_of_the_developer() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, set_path};
    use serde_json::{Value, json};

    let parse = |root: Value| {
        let app_id = AppId::new("com.example.app").unwrap();
        parse_app_html(&app_html_from_root(root), app_id).unwrap()
    };
    let mut root = app_root();
    let app = parse(root.clone());
    assert_eq!(app.developer_address.as_deref(), Some("Example address"));
    assert_eq!(app.developer_phone.as_deref(), Some("+10000000001"));
    let legal = app.developer_legal.unwrap();
    assert_eq!(legal.name, "Example Corp");
    assert_eq!(legal.email.as_deref(), Some("legal@example.invalid"));
    assert_eq!(legal.phone.as_deref(), Some("+10000000002"));
    let address = legal.address;
    assert_eq!(address.as_deref(), Some("1 Example Way\nExample City"));

    // The legal address stands in for a missing contact address.
    set_path(&mut root, &[69, 2], Value::Null);
    assert_eq!(parse(root.clone()).developer_address, address);

    set_path(&mut root, &[69, 3], Value::Null);
    set_path(&mut root, &[69, 4], json!(["Example Corp"]));
    let app = parse(root.clone());
    assert_eq!(app.developer_phone, None);
    let legal = app.developer_legal.unwrap();
    assert_eq!(
        (legal.email, legal.address, legal.phone),
        (None, None, None)
    );

    set_path(&mut root, &[69, 4], Value::Null);
    let app = parse(root);
    assert_eq!(app.developer_legal, None);
    assert_eq!(app.developer_address, None);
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

    let app = parse_app_html(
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
    let original = parse_app_html(&app_html_from_root(app_root()), app_id.clone()).unwrap();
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
    let translated = parse_app_html(&app_html_from_root(root), app_id).unwrap();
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
    let positional = parse_app_html(&app_html_from_root(app_root()), app_id.clone()).unwrap();
    assert!(positional.updated.is_some());
    assert!(positional.version.is_some());
    for keep in [1, 60, 100, 141] {
        let folded = fold_tail(&app_root(), keep);
        let parsed = parse_app_html(&app_html_from_root(folded), app_id.clone()).unwrap();
        assert_eq!(parsed, positional, "first {keep} fields are positional");
    }
}

#[test]
fn folded_record_without_in_app_purchases_reports_false() {
    use crate::test_support::fixtures::{app_html_from_root, app_root, fold_tail, set_path};

    let mut root = app_root();
    set_path(&mut root, &[19], serde_json::Value::Null);
    let app = parse_app_html(
        &app_html_from_root(fold_tail(&root, 1)),
        AppId::new("com.example.app").unwrap(),
    )
    .unwrap();
    assert_eq!(app.offers_in_app_purchases, Some(false));
}

#[test]
fn details_serialize_as_one_flat_object_and_round_trip() {
    let app = parse_app_html(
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

#[test]
fn call_answers_and_the_details_page_yield_the_same_details() {
    use crate::test_support::fixtures::{app_html, app_root, apps_rpc};

    let app_id = AppId::new("com.example.app").unwrap();
    let from_page = parse_app_html(&app_html(), app_id.clone()).unwrap();
    let answers = parse_apps(&apps_rpc([(0, Ok(app_root()))]), &[app_id]).unwrap();
    assert_eq!(answers.len(), 1);
    let from_call = answers[0].as_ref().unwrap();
    let expected = AppDetails {
        from_web_page: false,
        signing_certificates: from_call.signing_certificates.clone(),
        ..from_page
    };
    assert_eq!(from_call, &expected);
}

#[test]
fn answers_are_matched_by_tag_and_fail_one_by_one() {
    use crate::test_support::fixtures::{app_root, apps_rpc, set_path};

    let app_ids = ["one", "two", "three", "four"]
        .map(|name| AppId::new(format!("com.example.{name}")).unwrap());
    let titled = |title: &str| {
        let mut root = app_root();
        set_path(&mut root, &[0, 0], serde_json::json!(title));
        root
    };
    // Google answers in any order; the fourth application has no answer.
    let body = apps_rpc([
        (2, Ok(titled("Third"))),
        (1, Err(5)),
        (0, Ok(titled("First"))),
    ]);
    let answers = parse_apps(&body, &app_ids).unwrap();
    let first = answers[0].as_ref().unwrap();
    assert_eq!(first.overview.title, "First");
    assert_eq!(first.overview.app_id, app_ids[0]);
    assert!(matches!(
        answers[1].as_ref().unwrap_err(),
        Error::AppNotFound { app_id } if app_id == "com.example.two"
    ));
    assert_eq!(answers[2].as_ref().unwrap().overview.title, "Third");
    assert_eq!(
        answers[3].as_ref().unwrap_err().kind(),
        crate::ErrorKind::UnexpectedResponse
    );
}

#[test]
fn the_details_call_requests_exactly_the_fields_the_parser_reads() {
    use crate::{
        Locale,
        protocol::apps_request,
        test_support::fixtures::{app_root, apps_rpc, rpc_calls, set_path},
    };

    let app_ids = [AppId::new("com.example.app").unwrap()];
    let request = apps_request(&app_ids, &Locale::default());
    let requested = rpc_calls(&request)[0].1[2][0].clone();
    let parse = |record| {
        parse_apps(&apps_rpc([(0, Ok(record))]), &app_ids)
            .unwrap()
            .remove(0)
            .ok()
    };
    let mut record = app_root();
    let translation = serde_json::json!([[[null, "Translated"]], "English", "French"]);
    set_path(&mut record, &[12], translation);
    set_path(&mut record, &[19, 0], serde_json::json!("$0.99 per item"));
    let complete = parse(record.clone());
    for index in 0..record.as_array().unwrap().len() {
        let mut without_field = record.clone();
        without_field[index] = serde_json::Value::Null;
        let number = serde_json::json!(index + 1);
        assert_eq!(
            requested.as_array().unwrap().contains(&number),
            parse(without_field) != complete,
            "field {number}"
        );
    }
}
