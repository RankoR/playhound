use serde_json::json;

use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{app_rpc, developer_record, developer_rpc, fold_tail, rejected_rpc},
};

const ID: &str = "1000000000000000001";

#[test]
fn reads_a_complete_profile_in_both_field_forms() {
    let record = developer_record();
    for record in [fold_tail(&record, 0), fold_tail(&record, 3), record] {
        let developer = parse_developer(&developer_rpc(&record), ID)
            .unwrap()
            .unwrap();
        assert_eq!(developer.developer_id, ID);
        assert_eq!(developer.name, "Example Developer");
        assert_eq!(
            developer.store_url.as_str(),
            "https://play.google.com/store/apps/dev?id=1000000000000000001"
        );
        assert_eq!(
            developer.website.unwrap().as_str(),
            "https://example.invalid/"
        );
        assert_eq!(
            developer.description.as_deref(),
            Some("Apps & games\r\nfor everyone")
        );
        assert_eq!(
            developer.icon_url.unwrap().as_str(),
            "https://example.invalid/icon.png"
        );
        assert_eq!(
            developer.header_image_url.unwrap().as_str(),
            "https://example.invalid/header.png"
        );
    }
}

#[test]
fn everything_but_the_name_is_optional() {
    let record = json!([null, null, null, null, ["Example Developer"]]);
    let developer = parse_developer(&developer_rpc(&record), ID)
        .unwrap()
        .unwrap();
    assert_eq!(developer.name, "Example Developer");
    assert_eq!(developer.website, None);
    assert_eq!(developer.description, None);
    assert_eq!(developer.icon_url, None);
    assert_eq!(developer.header_image_url, None);
}

#[test]
fn status_five_means_no_profile() {
    let answer = parse_developer(&rejected_rpc("Ws7gDc", 5), ID).unwrap();
    assert_eq!(answer, None);
}

#[test]
fn other_rejections_and_unknown_shapes_are_errors() {
    for (body, kind) in [
        (rejected_rpc("Ws7gDc", 3), ErrorKind::RpcStatus),
        (developer_rpc(&json!([])), ErrorKind::UnexpectedResponse),
        // The record of an application.
        (app_rpc(), ErrorKind::UnexpectedResponse),
    ] {
        assert_eq!(parse_developer(&body, ID).unwrap_err().kind(), kind);
    }
}
