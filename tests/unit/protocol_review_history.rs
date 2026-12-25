use serde_json::json;

use super::*;
use crate::{
    DeviceType, ErrorKind,
    test_support::fixtures::{rejected_rpc, review_row, review_rpc, rpc, set_path},
};

#[test]
fn reads_one_review_by_its_id() {
    let body = review_rpc(&json!([review_row(4, "Example text", Some(1_600_000_000))]));
    let review = parse_review(&body, "example-id").unwrap();
    assert_eq!(review.id, "example-id");
    assert_eq!(review.score, 4);
    assert_eq!(review.text.as_deref(), Some("Example text"));
}

#[test]
fn a_missing_review_is_a_typed_error() {
    for body in [
        rejected_rpc("oCPfdb", 3),
        rpc("oCPfdb", json!([null, null, [null]])),
        rpc("oCPfdb", json!([])),
    ] {
        let error = parse_review(&body, "example-id").unwrap_err();
        assert_eq!(error.kind(), ErrorKind::NotFound);
        assert_eq!(error.to_string(), "review not found: example-id");
    }
    let error = parse_review_history(&rejected_rpc("oCPfdb", 3), "example-id").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound);
}

#[test]
fn unknown_shapes_and_other_reviews_are_not_reported_as_missing() {
    for body in [
        rpc("oCPfdb", json!(1)),
        rpc("oCPfdb", json!(["bad"])),
        review_rpc(&json!([["example-id"]])),
        review_rpc(&json!([["other-id", ["Example User"], 4]])),
    ] {
        let error = parse_review(&body, "example-id").unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
}

#[test]
fn reads_versions_without_an_id_and_without_optional_fields() {
    let mut newest = review_row(2, "Second", Some(1_600_000_100));
    set_path(&mut newest, &[0], Value::Null);
    set_path(&mut newest, &[12], json!([[["vaf_example", [1]]]]));
    let versions = parse_review_history(
        &review_rpc(&json!([
            newest,
            [null, ["Example User"], 5, null, null, []]
        ])),
        "example-id",
    )
    .unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].score, 2);
    assert_eq!(versions[0].date.unwrap().as_second(), 1_600_000_100);
    assert_eq!(versions[0].app_version.as_deref(), Some("1.0.0"));
    assert_eq!(versions[0].device_type, Some(DeviceType::Phone));
    assert_eq!(versions[0].answers.len(), 1);
    assert_eq!(versions[1].score, 5);
    assert_eq!(versions[1].text, None);
    assert_eq!(versions[1].date, None);
}

#[test]
fn only_earlier_versions_may_be_unreadable() {
    let earlier_bad = json!([review_row(3, "Text", None), ["bad"]]);
    let versions = parse_review_history(&review_rpc(&earlier_bad), "example-id").unwrap();
    assert_eq!(versions.len(), 1);
    // Without the current version an earlier one would pass for it.
    for rows in [
        json!([["bad"]]),
        json!([["bad"], review_row(3, "Text", None)]),
    ] {
        let error = parse_review_history(&review_rpc(&rows), "example-id").unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
}
