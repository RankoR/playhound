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
