use super::*;

#[test]
fn parses_suggestions_fixture() {
    assert_eq!(
        parse_suggestions(&crate::test_support::fixtures::suggestions_rpc()).unwrap(),
        ["example app", "example game"]
    );
}

#[test]
fn empty_suggestion_responses_return_empty_vec() {
    for inner in [
        serde_json::json!([[null, ["TOKEN"]]]),
        serde_json::json!([]),
        serde_json::json!([null]),
    ] {
        let suggestions =
            parse_suggestions(&crate::test_support::fixtures::rpc("IJ4APc", inner)).unwrap();
        assert_eq!(suggestions, Vec::<String>::new());
    }
}

#[test]
fn invalid_suggestion_root_is_unexpected_response() {
    let error = parse_suggestions(&crate::test_support::fixtures::rpc(
        "IJ4APc",
        serde_json::json!([["bad"]]),
    ))
    .unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
}
