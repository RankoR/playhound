use super::*;

#[test]
fn parses_review_page_and_reply() {
    let page = parse_reviews(&crate::test_support::fixtures::reviews_rpc()).unwrap();
    assert_eq!(page.items[0].user_name, "Example User");
    assert_eq!(
        page.items[0].developer_reply.as_ref().unwrap().text,
        "Example reply"
    );
    assert_eq!(page.next_page_token.unwrap().expose(), "NEXT_REVIEW_TOKEN");
}

#[test]
fn empty_review_responses_return_empty_page() {
    for inner in [serde_json::json!([]), serde_json::json!([null])] {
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
