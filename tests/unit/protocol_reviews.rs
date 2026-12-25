use super::*;

#[test]
fn parses_review_page_and_reply() {
    let page = parse_reviews(&crate::test_support::fixtures::reviews_rpc()).unwrap();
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
        let page = parse_reviews(&crate::test_support::fixtures::rpc("UsvDTd", inner)).unwrap();
        assert_eq!(page.items, Vec::new());
        assert!(page.next_page_token.is_none());
    }
}

#[test]
fn invalid_review_root_is_unexpected_response() {
    for inner in [serde_json::json!(123), serde_json::json!(["bad"])] {
        let error =
            parse_reviews(&crate::test_support::fixtures::rpc("UsvDTd", inner)).unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
    }
}

#[test]
fn reads_reviews_from_a_folded_answer() {
    let inner = serde_json::json!([{
        "1": [["example-id", ["Example User"], 4]],
        "2": [null, "NEXT_REVIEW_TOKEN"]
    }]);
    let page = parse_reviews(&crate::test_support::fixtures::rpc("UsvDTd", inner)).unwrap();
    assert_eq!(page.items[0].score, 4);
    assert_eq!(page.next_page_token.unwrap().expose(), "NEXT_REVIEW_TOKEN");
}

#[test]
fn review_without_a_title_has_none() {
    for title in [serde_json::Value::Null, serde_json::json!("")] {
        let review = serde_json::json!(["example-id", ["Example User"], 4, title, "Text"]);
        let body = crate::test_support::fixtures::rpc("UsvDTd", serde_json::json!([[review]]));
        let page = parse_reviews(&body).unwrap();
        assert_eq!(page.items[0].title, None);
        assert_eq!(page.items[0].text.as_deref(), Some("Text"));
    }
}
