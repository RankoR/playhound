use super::*;

#[test]
fn parses_review_page_and_reply() {
    let page = parse_reviews(&crate::test_support::fixtures::reviews_rpc(), false).unwrap();
    assert_eq!(page.items[0].user_name, "Example User");
    assert_eq!(page.items[0].title.as_deref(), Some("Example title"));
    assert_eq!(
        page.items[0].developer_reply.as_ref().unwrap().text,
        "Example reply"
    );
    assert_eq!(page.next_page_token.unwrap().expose(), "NEXT_REVIEW_TOKEN");
}

#[test]
fn empty_review_responses_return_empty_page() {
    for inner in [
        serde_json::json!([]),
        serde_json::json!([null]),
        serde_json::json!([{"2": [null, "TOKEN"]}]),
    ] {
        let page =
            parse_reviews(&crate::test_support::fixtures::rpc("UsvDTd", inner), false).unwrap();
        assert_eq!(page.items, Vec::new());
        assert!(page.next_page_token.is_none());
    }
}

#[test]
fn invalid_review_root_is_unexpected_response() {
    for inner in [serde_json::json!(123), serde_json::json!(["bad"])] {
        let error =
            parse_reviews(&crate::test_support::fixtures::rpc("UsvDTd", inner), false).unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
    }
}

#[test]
fn reads_reviews_from_a_folded_answer() {
    let inner = serde_json::json!([{
        "1": [["example-id", ["Example User"], 4]],
        "2": [null, "NEXT_REVIEW_TOKEN"]
    }]);
    let page = parse_reviews(&crate::test_support::fixtures::rpc("UsvDTd", inner), false).unwrap();
    assert_eq!(page.items[0].score, 4);
    assert_eq!(page.next_page_token.unwrap().expose(), "NEXT_REVIEW_TOKEN");
}

#[test]
fn review_without_a_title_has_none() {
    for title in [serde_json::Value::Null, serde_json::json!("")] {
        let review = serde_json::json!(["example-id", ["Example User"], 4, title, "Text"]);
        let body = crate::test_support::fixtures::rpc("UsvDTd", serde_json::json!([[review]]));
        let page = parse_reviews(&body, false).unwrap();
        assert_eq!(page.items[0].title, None);
        assert_eq!(page.items[0].text.as_deref(), Some("Text"));
    }
}

fn row(fields: &[(usize, serde_json::Value)]) -> String {
    let mut review = serde_json::json!(["example-id", ["Example User"], 4]);
    for (index, value) in fields {
        crate::test_support::fixtures::set_path(&mut review, &[*index], value.clone());
    }
    crate::test_support::fixtures::rpc("UsvDTd", serde_json::json!([[review]]))
}

#[test]
fn reads_reply_author_device_edit_mark_and_answers() {
    let body = crate::test_support::fixtures::reviews_rpc();
    let review = &parse_reviews(&body, false).unwrap().items[0];
    let reply = review.developer_reply.as_ref().unwrap();
    assert_eq!(reply.author_name.as_deref(), Some("Example Developer"));
    assert_eq!(review.device_type, Some(DeviceType::Tablet));
    assert!(review.edited);
    let answers = review
        .answers
        .iter()
        .map(|answer| (answer.question.as_str(), answer.answer))
        .collect::<Vec<_>>();
    assert_eq!(
        answers,
        [
            ("vaf_example", Some(AnswerValue::Yes)),
            ("vaf_example_scale", Some(AnswerValue::Rating(4))),
        ]
    );
}

#[test]
fn maps_every_device_code_of_a_row_and_keeps_rows_with_unknown_ones() {
    for (code, expected) in [
        (0, None),
        (1, Some(DeviceType::Phone)),
        (2, Some(DeviceType::Tablet)),
        (3, Some(DeviceType::Watch)),
        (4, Some(DeviceType::Chromebook)),
        (5, Some(DeviceType::Tv)),
        (6, Some(DeviceType::Car)),
        (7, Some(DeviceType::Pc)),
        (8, Some(DeviceType::Xr)),
        (99, None),
    ] {
        let page = parse_reviews(&row(&[(16, serde_json::json!(code))]), false).unwrap();
        assert_eq!(page.items[0].device_type, expected, "code {code}");
    }
}

#[test]
fn a_review_without_the_optional_fields_is_unedited_and_has_no_answers() {
    let review = &parse_reviews(&row(&[]), false).unwrap().items[0];
    assert_eq!(review.device_type, None);
    assert!(!review.edited);
    assert_eq!(review.answers, Vec::new());
}

#[test]
fn unknown_answers_keep_their_question() {
    let answers = serde_json::json!([[
        ["vaf_no", [2]],
        ["vaf_not_sure", [3]],
        ["vaf_alone"],
        ["vaf_new_choice", [9]],
        ["vaf_new_scale", null, [6]],
        [null, [1]]
    ]]);
    let page = parse_reviews(&row(&[(12, answers)]), false).unwrap();
    let answers = page.items[0]
        .answers
        .iter()
        .map(|answer| (answer.question.as_str(), answer.answer))
        .collect::<Vec<_>>();
    assert_eq!(
        answers,
        [
            ("vaf_no", Some(AnswerValue::No)),
            ("vaf_not_sure", Some(AnswerValue::NotSure)),
            ("vaf_alone", None),
            ("vaf_new_choice", None),
            ("vaf_new_scale", None),
        ]
    );
}

#[test]
fn only_keyword_results_hold_html() {
    let body = row(&[(4, serde_json::json!("It&#39;s <b>good</b> &amp; fast"))]);
    let text = |keyword| parse_reviews(&body, keyword).unwrap().items[0].text.clone();
    assert_eq!(text(true).as_deref(), Some("It's good & fast"));
    assert_eq!(
        text(false).as_deref(),
        Some("It&#39;s <b>good</b> &amp; fast")
    );
}
