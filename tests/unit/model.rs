use super::*;

#[test]
fn identifiers_and_locales_are_normalized_and_validated() {
    assert_eq!(
        AppId::new("com.example.app").unwrap().as_str(),
        "com.example.app"
    );
    assert!(AppId::new("com.example bad").is_err());
    assert_eq!(Language::new("PT-BR").unwrap().as_str(), "pt-br");
    assert!(Language::new("pt--br").is_err());
    assert_eq!(Country::new("EE").unwrap().as_str(), "ee");
    assert!(Country::new("est").is_err());
}

#[test]
fn application_ids_convert_into_request_input() {
    let app_id = AppId::new("com.example.app").unwrap();
    assert_eq!(String::from(&app_id), "com.example.app");
    let request = crate::AppsRequest::new([&app_id]);
    assert_eq!(request.app_ids, [String::from(app_id)]);
}

#[test]
fn forward_compatible_enums_round_trip_through_serde() {
    let collection = Collection::custom("future_collection").unwrap();
    let encoded = serde_json::to_string(&collection).unwrap();
    assert_eq!(encoded, "\"future_collection\"");
    assert_eq!(
        serde_json::from_str::<Collection>(&encoded).unwrap(),
        collection
    );
    assert!(Collection::custom("\n").is_err());
}

#[test]
fn money_and_tokens_keep_exact_and_opaque_values() {
    let money = Money::new(1_234_567, Some("EUR".into()), Some("€1.23".into()));
    assert_eq!(money.micros, 1_234_567);
    assert!(!money.is_free());
    let token = PageToken::new("secret-continuation").unwrap();
    assert_eq!(token.expose(), "secret-continuation");
    assert_eq!(format!("{token:?}"), "PageToken(len=19)");
    assert!(!format!("{token:?}").contains(token.expose()));
}

#[test]
fn unknown_fields_do_not_break_non_exhaustive_model_deserialization() {
    let value = serde_json::json!({
        "app_id": "com.example.app",
        "title": "Example App",
        "store_url": "https://play.google.com/store/apps/details?id=com.example.app",
        "icon_url": null,
        "developer": null,
        "developer_id": null,
        "score": null,
        "score_text": null,
        "price": null,
        "is_free": true,
        "summary": null,
        "future_field": [1, 2, 3]
    });
    let app: AppOverview = serde_json::from_value(value).unwrap();
    assert_eq!(app.app_id.as_str(), "com.example.app");
}

#[test]
fn new_charts_and_categories_have_typed_values() {
    for (wire, collection) in [
        ("topselling_new_free", Collection::TopNewFree),
        ("topselling_new_paid", Collection::TopNewPaid),
        ("movers_shakers", Collection::Trending),
    ] {
        assert_eq!(wire.parse::<Collection>().unwrap(), collection);
        assert_eq!(collection.as_str(), wire);
    }
    for (wire, category) in [
        ("FAMILY_ACTION", Category::FamilyAction),
        ("FAMILY_BRAINGAMES", Category::FamilyBrainGames),
        ("FAMILY_CREATE", Category::FamilyCreate),
        ("FAMILY_EDUCATION", Category::FamilyEducation),
        ("FAMILY_MUSICVIDEO", Category::FamilyMusicVideo),
        ("FAMILY_PRETEND", Category::FamilyPretend),
        ("ANDROID_AUTO_PROJECTED", Category::AndroidAuto),
    ] {
        assert_eq!(wire.parse::<Category>().unwrap(), category);
        assert_eq!(category.as_str(), wire);
    }
}

#[test]
fn reviews_saved_by_an_earlier_version_still_deserialize() {
    let review: Review = serde_json::from_value(serde_json::json!({
        "id": "example-id",
        "user_name": "Example User",
        "score": 4,
        "developer_reply": {"text": "Example reply", "date": null}
    }))
    .unwrap();
    assert!(!review.edited);
    assert_eq!(review.answers, Vec::new());
    assert_eq!(review.device_type, None);
    assert_eq!(review.developer_reply.unwrap().author_name, None);
}

#[test]
fn unknown_certificates_are_null_in_json() {
    let mut json: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/live/app.json")).unwrap();
    let certificates = serde_json::json!([{"sha1": "aa", "sha256": "bb"}]);
    json["signing_certificates"] = certificates.clone();
    let known: AppDetails = serde_json::from_value(json.clone()).unwrap();
    let written = serde_json::to_value(&known).unwrap();
    assert_eq!(written["signing_certificates"], certificates);

    // Version 0.3.0 wrote an empty list, and older ones no field.
    let mut missing = json.clone();
    missing
        .as_object_mut()
        .unwrap()
        .remove("signing_certificates");
    let mut empty = json.clone();
    empty["signing_certificates"] = serde_json::json!([]);
    let mut null = json;
    null["signing_certificates"] = serde_json::Value::Null;
    for saved in [missing, empty, null] {
        let unknown: AppDetails = serde_json::from_value(saved).unwrap();
        assert_eq!(unknown.signing_certificates, None);
        let written = serde_json::to_value(&unknown).unwrap();
        assert_eq!(
            written.get("signing_certificates"),
            Some(&serde_json::Value::Null)
        );
    }
}

#[test]
fn review_enums_have_readable_json_forms() {
    let answer = |answer| ReviewAnswer {
        question: "vaf_example".into(),
        answer,
    };
    let json = serde_json::to_value([
        answer(Some(AnswerValue::NotSure)),
        answer(Some(AnswerValue::Rating(5))),
        answer(None),
    ])
    .unwrap();
    assert_eq!(json[0]["answer"], "not_sure");
    assert_eq!(json[1]["answer"], serde_json::json!({"rating": 5}));
    assert_eq!(json[2]["answer"], serde_json::Value::Null);
    assert_eq!(serde_json::to_value(DeviceType::Tv).unwrap(), "tv");
}

#[test]
fn sitemap_files_stay_in_the_sitemap_directory() {
    let url = "https://play.google.com/sitemaps/example-00001-of-00002.xml.gz";
    let file = SitemapFile::new(url).unwrap();
    assert_eq!(file.as_str(), url);
    assert_eq!(file.to_string(), url);
    assert_eq!(file.path(), "/sitemaps/example-00001-of-00002.xml.gz");
    let encoded = serde_json::to_string(&file).unwrap();
    assert_eq!(serde_json::from_str::<SitemapFile>(&encoded).unwrap(), file);

    for invalid in [
        "",
        "example.xml.gz",
        "http://play.google.com/sitemaps/example.xml.gz",
        "https://example.invalid/sitemaps/example.xml.gz",
        "https://play.google.com.example.invalid/sitemaps/example.xml.gz",
        "https://play.google.com@example.invalid/sitemaps/example.xml.gz",
        "https://play.google.com/store/example.xml.gz",
        "https://play.google.com/sitemaps/../store/example.xml.gz",
        "https://play.google.com/sitemaps/%2e%2e/example.xml.gz",
        "https://play.google.com/sitemaps/example.xml.gz?next=1",
        "https://play.google.com/sitemaps/example.xml",
        "https://play.google.com/sitemaps/.xml.gz",
    ] {
        assert!(SitemapFile::new(invalid).is_err(), "{invalid}");
        assert!(serde_json::from_value::<SitemapFile>(invalid.into()).is_err());
    }
}
