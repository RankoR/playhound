use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{
        empty_app_row_rpc, event, event_list_rpc, events_rpc, missing_event, rejected_rpc, rpc,
        rpc_calls,
    },
};

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

#[test]
fn the_list_call_names_the_application() {
    let app_id = AppId::new("com.example.app").unwrap();
    let wire = event_list_request(&app_id, &Locale::new("pt", "br").unwrap());
    assert!(wire.query.contains(&("gl".into(), "br".into())));
    assert_eq!(
        rpc_calls(&wire),
        [(
            "ZittHe".to_owned(),
            json!([[null, [[3, [10]], null, null, [184]], ["com.example.app", 7]]])
        )]
    );
}

#[test]
fn the_details_call_carries_every_event() {
    let wire = events_request(&ids(&["1", "2"]), &Locale::default());
    let calls = rpc_calls(&wire);
    assert_eq!(calls.len(), 2);
    let spec = json!([
        [8, [20, 50]],
        null,
        null,
        [68],
        [null, null, null, [[[[7, 68], [[1]]]]]]
    ]);
    assert_eq!(calls[1], ("QegzEc".to_owned(), json!([null, "2", spec])));
    let envelope: Value = serde_json::from_str(&wire.form.unwrap()[0].1).unwrap();
    assert_eq!(envelope[0][1][3], "1");
}

#[test]
fn reads_event_ids_from_the_links() {
    assert_eq!(
        parse_event_list(&event_list_rpc(&["1", "2"])).unwrap(),
        ["1", "2"]
    );
    // An entry without a usable link does not hide the others.
    assert_eq!(
        parse_event_list(&event_list_rpc(&["", "2"])).unwrap(),
        ["2"]
    );
    let error = parse_event_list(&event_list_rpc(&[""])).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
}

#[test]
fn an_application_without_events_has_an_empty_list() {
    let events = parse_event_list(&empty_app_row_rpc("ZittHe")).unwrap();
    assert_eq!(events, Vec::<String>::new());
}

#[test]
fn unknown_list_shapes_are_errors() {
    for inner in [
        json!([]),
        json!([null, []]),
        json!([null, [null, [[{"54": [[]]}]]]]),
    ] {
        let error = parse_event_list(&rpc("ZittHe", inner)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
}

#[test]
fn reads_all_fields_of_an_event() {
    let body = events_rpc([Ok(event("42", "Example title", json!([[3]])))]);
    let events = parse_events(&body, &ids(&["42"])).unwrap();
    let start = jiff::Timestamp::from_second(1_600_000_000).unwrap();
    assert_eq!(
        events,
        [AppEvent {
            id: "42".into(),
            url: Url::parse("https://play.google.com/store/apps/eventdetails/42").unwrap(),
            kind: Some(AppEventKind::Event),
            kind_text: Some("Example kind".into()),
            title: "Example title".into(),
            // The text is no markup.
            description: Some("Example <3 description".into()),
            start: Some(start),
            end: Some(start + jiff::SignedDuration::from_hours(1)),
            image_url: Some(Url::parse("https://example.invalid/event.png").unwrap()),
        }]
    );
}

#[test]
fn the_kind_does_not_depend_on_the_localized_name() {
    for (field, kind) in [
        (json!([[2]]), Some(AppEventKind::Event)),
        (json!([null, [[[]]]]), Some(AppEventKind::Offer)),
        (json!([null, null, []]), Some(AppEventKind::MajorUpdate)),
        (json!([{"3": []}]), Some(AppEventKind::MajorUpdate)),
        (json!([null, null, null, []]), None),
        (Value::Null, None),
    ] {
        let body = events_rpc([Ok(event("1", "Example", field))]);
        assert_eq!(parse_events(&body, &ids(&["1"])).unwrap()[0].kind, kind);
    }
}

#[test]
fn an_event_without_optional_fields_is_still_read() {
    let data = json!([[null, [[{"36": [{"5": [null, ["Example"]]}]}]]]]);
    let events = parse_events(&events_rpc([Ok(data)]), &ids(&["1"])).unwrap();
    assert_eq!(events[0].title, "Example");
    assert_eq!(events[0].description, None);
    assert_eq!(events[0].start, None);
    assert_eq!(events[0].image_url, None);
}

#[test]
fn an_event_that_is_gone_is_left_out() {
    let body = events_rpc([Ok(missing_event()), Ok(event("2", "Example", json!([[2]])))]);
    let events = parse_events(&body, &ids(&["1", "2"])).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].id, "2");

    let body = events_rpc([Ok(missing_event())]);
    assert_eq!(parse_events(&body, &ids(&["1"])).unwrap(), Vec::new());
}

#[test]
fn unreadable_events_are_skipped_until_none_is_left() {
    let good = event("3", "Example", json!([[2]]));
    let mut other_redirect = missing_event();
    other_redirect[1][4][2] = json!("/store/apps/details?id=com.example.app");
    let body = events_rpc([Err(5), Ok(other_redirect.clone()), Ok(good)]);
    let events = parse_events(&body, &ids(&["1", "2", "3"])).unwrap();
    assert_eq!(events.len(), 1);

    let error = parse_events(&events_rpc([Ok(other_redirect)]), &ids(&["1"])).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    let error = parse_events(&rejected_rpc("QegzEc", 5), &ids(&["1"])).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    let error = parse_events(&events_rpc([Err(5)]), &ids(&["1"])).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::RpcStatus);
}
