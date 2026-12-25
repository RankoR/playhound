use serde_json::json;

use super::*;
use crate::{
    Error, ErrorKind,
    test_support::fixtures::{
        empty_app_row_rpc, event, event_list_rpc, events_rpc, missing_event, rejected_rpc,
        rpc_calls,
    },
};

/// Feeds the outcomes to the operation and returns its result with the requests it made.
fn drive(
    outcomes: impl IntoIterator<Item = Result<String>>,
) -> (Result<Vec<AppEvent>>, Vec<HttpRequest>) {
    let app_id = AppId::new("com.example.app").unwrap();
    let mut operation = EventsOperation::new(app_id, Locale::default());
    let mut outcomes = outcomes.into_iter();
    let mut requests = Vec::new();
    while let Some(request) = operation.next_request() {
        requests.push(request);
        if let Err(error) = operation.accept(outcomes.next().expect("scripted outcome")) {
            return (Err(error), requests);
        }
    }
    assert!(outcomes.next().is_none(), "unused scripted outcome");
    (Ok(operation.finish()), requests)
}

#[test]
fn loads_the_details_of_all_listed_events_in_one_request() {
    let details = events_rpc([
        Ok(event("1", "First", json!([[2]]))),
        Ok(missing_event()),
        Ok(event("3", "Third", json!([null, null, []]))),
    ]);
    let (events, requests) = drive([Ok(event_list_rpc(&["1", "2", "3"])), Ok(details)]);
    let events = events.unwrap();
    let titles = events.iter().map(|event| event.title.as_str());
    assert_eq!(titles.collect::<Vec<_>>(), ["First", "Third"]);
    assert_eq!(requests.len(), 2);
    let calls = rpc_calls(&requests[1]);
    let requested = calls.iter().map(|(_, arguments)| arguments[1].as_str());
    assert_eq!(
        requested.collect::<Vec<_>>(),
        [Some("1"), Some("2"), Some("3")]
    );
}

#[test]
fn an_empty_list_is_requested_once_more() {
    let empty = || Ok(empty_app_row_rpc("ZittHe"));
    let (events, requests) = drive([empty(), empty()]);
    assert_eq!(events.unwrap(), Vec::new());
    assert_eq!(rpc_calls(&requests[0]), rpc_calls(&requests[1]));

    let details = events_rpc([Ok(event("1", "First", json!([[2]])))]);
    let (events, requests) = drive([empty(), Ok(event_list_rpc(&["1"])), Ok(details)]);
    assert_eq!(events.unwrap()[0].title, "First");
    assert_eq!(requests.len(), 3);
}

#[test]
fn a_failed_request_is_an_error() {
    let (events, _) = drive([Ok(rejected_rpc("ZittHe", 5))]);
    assert_eq!(events.unwrap_err().kind(), ErrorKind::RpcStatus);
    let failed = Err(Error::HttpStatus { status: 500 });
    let (events, requests) = drive([Ok(event_list_rpc(&["1"])), failed]);
    assert_eq!(events.unwrap_err().kind(), ErrorKind::HttpStatus);
    assert_eq!(requests.len(), 2);
}
