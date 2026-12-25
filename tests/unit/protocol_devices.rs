use serde_json::json;

use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{app_root, apps_rpc, rpc_calls, set_path},
};

fn app_id() -> AppId {
    AppId::new("com.example.app").unwrap()
}

/// Parses an answer that holds the same record for every device type, apart from
/// the changes by `edit`, which gets the number of the call.
fn parse(edit: impl Fn(usize, &mut Value)) -> Vec<DeviceDetails> {
    let answers = (0..DEVICES.len()).map(|position| {
        let mut record = app_root();
        edit(position, &mut record);
        (position, Ok(record))
    });
    parse_device_details(&apps_rpc(answers), &app_id()).unwrap()
}

#[test]
fn one_request_asks_for_every_device_type() {
    let wire = device_details_request(&app_id(), &Locale::new("pt", "br").unwrap());
    assert!(wire.query.contains(&("hl".into(), "pt".into())));
    let calls = rpc_calls(&wire);
    let numbers: Vec<_> = calls
        .iter()
        .map(|(rpc_id, arguments)| {
            assert_eq!(rpc_id, "Ws7gDc");
            assert_eq!(arguments[2], json!([[52, 79, 182]]));
            assert_eq!(arguments[5][0], json!(["com.example.app", 7]));
            arguments[5][1][0][5][1].as_u64().unwrap()
        })
        .collect();
    assert_eq!(numbers, [6, 4, 2, 5, 1, 3, 7, 8]);
}

#[test]
fn reads_the_data_of_each_device_type() {
    let devices = parse(|position, record| {
        set_path(record, &[51, 2, 1], json!(position));
        let entries = json!([
            [7, null, [[], "Android Auto"]],
            [3, null, [[], "Widgets"], true],
            [99, null, [[], "Future"]],
            [2, null, [[], ""]]
        ]);
        set_path(record, &[181, 0], entries);
    });
    let order: Vec<_> = devices.iter().map(|details| details.device).collect();
    assert_eq!(order, DEVICES.map(|(device, _)| device));
    for (position, details) in devices.iter().enumerate() {
        assert_eq!(details.score, Some(4.5));
        assert_eq!(details.ratings, Some(position as u64));
        assert_eq!(details.reviews, Some(321));
        assert_eq!(details.histogram.as_ref().unwrap().five_star, 5);
        assert_eq!(
            details.screenshot_urls[0].as_str(),
            "https://example.invalid/shot.png"
        );
        let integrations: Vec<_> = details
            .integrations
            .iter()
            .map(|item| (item.kind, item.name.as_str()))
            .collect();
        assert_eq!(
            integrations,
            [
                (IntegrationKind::Widgets, "Widgets"),
                (IntegrationKind::AndroidAuto, "Android Auto"),
                (IntegrationKind::Unknown, "Future"),
            ]
        );
    }
}

#[test]
fn the_rating_of_another_device_type_is_left_out() {
    let devices = parse(|position, record| match position {
        0 => set_path(record, &[51, 5], json!([null, [], []])),
        1 => set_path(record, &[51, 5], json!([null, [], [2]])),
        _ => set_path(record, &[51], Value::Null),
    });
    assert_eq!(devices[0].score, Some(4.5));
    for details in &devices[1..] {
        assert_eq!(
            (details.score, details.ratings, details.reviews),
            (None, None, None)
        );
        assert_eq!(details.histogram, None);
        assert_eq!(details.screenshot_urls.len(), 1);
    }
}

#[test]
fn a_missing_application_and_unknown_shapes_are_errors() {
    let answer = |last: std::result::Result<Value, u32>| {
        let mut answers: Vec<_> = (0..7).map(|position| (position, Ok(app_root()))).collect();
        answers.push((7, last));
        parse_device_details(&apps_rpc(answers), &app_id()).unwrap_err()
    };
    assert_eq!(answer(Err(5)).kind(), ErrorKind::NotFound);
    assert_eq!(answer(Err(3)).kind(), ErrorKind::RpcStatus);
    assert_eq!(
        answer(Ok(Value::Null)).kind(),
        ErrorKind::UnexpectedResponse
    );
}

#[test]
fn integration_kinds_have_stable_names() {
    let kind = IntegrationKind::AndroidAuto;
    assert_eq!(serde_json::to_value(kind).unwrap(), "android_auto");
    let later: IntegrationKind = serde_json::from_value(json!("later_version")).unwrap();
    assert_eq!(later, IntegrationKind::Unknown);
}
