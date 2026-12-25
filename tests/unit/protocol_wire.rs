use super::*;
use crate::test_support::fixtures::rpc_calls;

#[test]
fn request_builders_encode_locale_and_inputs() {
    let locale = Locale::new("pt", "br").unwrap();
    let search = SearchQuery::new("example").price(crate::PriceFilter::Paid);
    let wire = search_html_request(&search, &locale);
    assert_eq!(wire.path, "/store/search");
    assert!(wire.query.contains(&("c".into(), "apps".into())));
    assert!(wire.query.contains(&("hl".into(), "pt".into())));
    assert!(wire.query.contains(&("gl".into(), "br".into())));
    assert!(wire.query.contains(&("price".into(), "2".into())));
}

#[test]
fn chart_request_carries_the_age_range_inside_the_call() {
    let locale = Locale::new("pt", "br").unwrap();
    let query = ListQuery::default().limit(12);
    let wire = list_request(&query, &locale);
    assert!(wire.query.contains(&("gl".into(), "br".into())));
    assert_eq!(
        rpc_calls(&wire),
        [(
            "vyAe2".to_owned(),
            json!([[
                null,
                [[8, [20, 12]], null, null, [113]],
                [2, "topselling_free", "APPLICATION"]
            ]])
        )]
    );

    for (age, wire_value) in [
        (crate::AgeRange::FiveAndUnder, 2),
        (crate::AgeRange::SixToEight, 3),
        (crate::AgeRange::NineAndUp, 4),
    ] {
        let wire = list_request(&query.clone().age(age), &locale);
        let (_, arguments) = &rpc_calls(&wire)[0];
        assert_eq!(
            arguments[0][2],
            json!([2, "topselling_free", "APPLICATION", wire_value])
        );
    }
}

#[test]
fn chart_request_escapes_custom_values() {
    let query = ListQuery::new(
        crate::Collection::custom("a\"b").unwrap(),
        crate::Category::custom("C\\D").unwrap(),
    );
    let (_, arguments) = &rpc_calls(&list_request(&query, &Locale::default()))[0];
    assert_eq!(arguments[0][2], json!([2, "a\"b", "C\\D"]));
}

#[test]
fn proxy_independent_review_payload_contains_token() {
    let locale = Locale::default();
    let token = crate::PageToken::new("TOKEN").unwrap();
    let request = ReviewQuery::new("com.example.app").page_token(token);
    let wire = review_request(&request, &AppId::new("com.example.app").unwrap(), &locale);
    assert!(wire.form.unwrap()[0].1.contains("TOKEN"));
}

#[test]
fn search_calls_ask_for_the_complete_result_list_in_the_current_format() {
    let query = SearchQuery::new("a \"term\"").price(PriceFilter::Free);
    let wire = search_request(&query, &Locale::new("pt", "br").unwrap());
    assert_eq!(wire.path, RPC_PATH);
    assert!(wire.query.contains(&("hl".into(), "pt".into())));
    let page = json!([[8, [50, 50]], null, null, [12]]);
    assert_eq!(
        rpc_calls(&wire),
        [(
            "lGYRle".to_owned(),
            json!([
                [
                    [],
                    page,
                    ["a \"term\""],
                    4,
                    [null, 1],
                    null,
                    null,
                    [2, 1],
                    [1]
                ],
                [1]
            ])
        )]
    );
    assert_eq!(
        rpc_calls(&search_page_request("TOKEN", &Locale::default())),
        [(
            "qnKhOb".to_owned(),
            json!([[null, page, null, "TOKEN"], [1]])
        )]
    );
}

#[test]
fn details_calls_are_tagged_with_their_position() {
    let app_ids = ["com.example.one", "com.example.two"].map(|id| AppId::new(id).unwrap());
    let wire = apps_request(&app_ids, &Locale::default());
    let calls = rpc_calls(&wire);
    // Google rejects the recent-changes field without the option at index 22.
    let mut options = vec![Value::Null; 23];
    options[7] = json!([null, 2]);
    options[22] = json!([1]);
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1].0, "Ws7gDc");
    assert_eq!(
        calls[1].1,
        json!([
            null,
            null,
            [APP_FIELDS],
            [options],
            null,
            [["com.example.two", 7]]
        ])
    );
    let envelope: Value = serde_json::from_str(&wire.form.unwrap()[0].1).unwrap();
    assert_eq!(envelope[0][0][3], "0");
    assert_eq!(envelope[0][1][3], "1");
}

#[test]
fn cluster_calls_share_one_page_specification() {
    let app_id = AppId::new("com.example.app").unwrap();
    let wire = similar_request(&app_id, &Locale::new("pt", "br").unwrap());
    assert!(wire.query.contains(&("gl".into(), "br".into())));
    let page = json!([[3, [50, 100]], null, null, [1, 8]]);
    assert_eq!(
        rpc_calls(&wire),
        [(
            "ag2B9c".to_owned(),
            json!([[null, ["com.example.app", 7], null, page], [1]])
        )]
    );
    assert_eq!(
        rpc_calls(&cluster_page_request("TOKEN", &Locale::default())),
        [(
            "qnKhOb".to_owned(),
            json!([[null, page, null, "TOKEN"], [1]])
        )]
    );
}

#[test]
fn developer_calls_name_an_item_of_the_developer_type() {
    let locale = Locale::new("pt", "br").unwrap();
    let item = json!(["1000000000000000001", 8]);
    let wire = developer_apps_request("1000000000000000001", &locale);
    assert!(wire.query.contains(&("gl".into(), "br".into())));
    let page = json!([[3, [50, 100]], null, null, [1, 8]]);
    assert_eq!(
        rpc_calls(&wire),
        [(
            "MRTdke".to_owned(),
            json!([null, null, [null, page, null, item], null, [1]])
        )]
    );
    let wire = developer_request("1000000000000000001", &locale);
    assert!(wire.query.contains(&("hl".into(), "pt".into())));
    assert_eq!(
        rpc_calls(&wire),
        [(
            "Ws7gDc".to_owned(),
            json!([null, null, [[1, 2, 3, 5, 6]], null, null, [item]])
        )]
    );
}

fn sent_filters(query: &ReviewQuery) -> Value {
    let app_id = AppId::new("com.example.app").unwrap();
    let (rpc_id, arguments) = &rpc_calls(&review_request(query, &app_id, &Locale::default()))[0];
    assert_eq!(rpc_id, "UsvDTd");
    arguments[2][4].clone()
}

#[test]
fn review_filters_take_their_places_in_the_call() {
    let query = ReviewQuery::new("com.example.app");
    let query = query
        .score(4)
        .device_codename("example")
        .app_version_code(2_100_000_000);
    assert_eq!(
        sent_filters(&query),
        json!([
            null,
            4,
            "example",
            2_100_000_000,
            null,
            null,
            null,
            null,
            null,
            null
        ])
    );
    let query = ReviewQuery::new("com.example.app")
        .sentiment(ReviewSentiment::Critical)
        .device_type(DeviceType::Tablet)
        .keyword("a \"word\"");
    assert_eq!(
        sent_filters(&query),
        json!([null, null, null, null, null, null, 2, null, 3, "a \"word\""])
    );
    let positive = ReviewQuery::new("com.example.app").sentiment(ReviewSentiment::Positive);
    assert_eq!(sent_filters(&positive)[6], 1);
}

#[test]
fn every_device_type_has_its_review_filter_number() {
    for (device_type, number) in [
        (DeviceType::Phone, 2),
        (DeviceType::Tablet, 3),
        (DeviceType::Watch, 4),
        (DeviceType::Chromebook, 5),
        (DeviceType::Tv, 6),
        (DeviceType::Car, 7),
        (DeviceType::Pc, 8),
        (DeviceType::Xr, 9),
    ] {
        let query = ReviewQuery::new("com.example.app").device_type(device_type);
        assert_eq!(sent_filters(&query)[8], number);
    }
}

#[test]
fn a_review_continuation_repeats_the_filters() {
    let first = ReviewQuery::new("com.example.app").score(1).keyword("word");
    let next = first
        .clone()
        .page_token(crate::PageToken::new("TOKEN").unwrap());
    assert_eq!(sent_filters(&next), sent_filters(&first));
}

#[test]
fn review_calls_by_id_use_the_modes_for_one_review_and_for_its_history() {
    let app_id = AppId::new("com.example.app").unwrap();
    let locale = Locale::new("pt", "br").unwrap();
    let wire = single_review_request(&app_id, "example-id", &locale);
    assert!(wire.query.contains(&("rpcids".into(), "oCPfdb".into())));
    assert!(wire.query.contains(&("hl".into(), "pt".into())));
    let item = json!(["com.example.app", 7]);
    assert_eq!(
        rpc_calls(&wire),
        [(
            "oCPfdb".to_owned(),
            json!([null, [2, null, [1]], item, "example-id"])
        )]
    );
    assert_eq!(
        rpc_calls(&review_history_request(&app_id, "example-id", &locale)),
        [(
            "oCPfdb".to_owned(),
            json!([null, [4, null, [20]], item, "example-id"])
        )]
    );
}

#[test]
fn the_category_menu_is_requested_without_arguments() {
    let wire = categories_request(&Locale::new("pt", "br").unwrap());
    assert!(wire.query.contains(&("hl".into(), "pt".into())));
    assert_eq!(rpc_calls(&wire), [("KT5WVe".to_owned(), json!([]))]);
}

#[test]
fn home_calls_select_the_page_of_the_category_or_device() {
    let locale = Locale::new("pt", "br").unwrap();
    let wire = home_request(
        &HomeQuery::new(crate::Category::Family).age(AgeRange::SixToEight),
        None,
        &locale,
    );
    assert!(wire.query.contains(&("gl".into(), "br".into())));
    let page = json!([[8, [50, 50]], null, null, [1]]);
    assert_eq!(
        rpc_calls(&wire),
        [(
            "w3QCWb".to_owned(),
            json!([[null, 2, "FAMILY", 3, page, null, 2], [1, 1]])
        )]
    );

    for (device, number) in [
        (DeviceType::Tv, 1),
        (DeviceType::Watch, 2),
        (DeviceType::Car, 3),
        (DeviceType::Tablet, 4),
        (DeviceType::Chromebook, 5),
        (DeviceType::Xr, 8),
    ] {
        let query = HomeQuery::new(crate::Category::Game).device(device);
        assert_eq!(
            rpc_calls(&home_request(&query, None, &locale)),
            [(
                "di6f4".to_owned(),
                json!([[null, page, null, number, "GAME"], [1, 1]])
            )]
        );
    }

    let query = HomeQuery::new(crate::Category::Game).device(DeviceType::Pc);
    let token = PageToken::new("TOKEN").unwrap();
    assert_eq!(
        rpc_calls(&home_request(&query, Some(&token), &locale)),
        [(
            "di6f4".to_owned(),
            json!([
                [
                    [null, null, null, null, null, []],
                    [[8, [50, 50], null, "TOKEN"], null, null, [1]],
                    9
                ],
                [1, 1]
            ])
        )]
    );
}
