use super::*;
use crate::{
    Error, ErrorKind,
    test_support::fixtures::{
        cluster_page_rpc, developer_apps_rpc, rejected_rpc, rpc_calls, similar_cluster, similar_rpc,
    },
};

/// Feeds the outcomes to the operation and returns its result with the requests it made.
fn drive(
    source: ClusterSource,
    limit: usize,
    outcomes: impl IntoIterator<Item = Result<String>>,
) -> (Result<Vec<AppOverview>>, Vec<HttpRequest>) {
    let mut operation = ClusterOperation::new(source, limit, Locale::default());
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

fn similar() -> ClusterSource {
    ClusterSource::App {
        app_id: AppId::new("com.example.app").unwrap(),
        cluster: AppCluster::Similar,
    }
}

/// A first page with one application.
fn first(token: Option<&str>) -> String {
    similar_rpc(vec![similar_cluster(&["com.example.one"], token)])
}

fn ids(apps: &[AppOverview]) -> Vec<&str> {
    apps.iter().map(|app| app.app_id.as_str()).collect()
}

#[test]
fn follows_tokens_up_to_the_limit() {
    let second = cluster_page_rpc(&["com.example.two", "com.example.three"], Some("UNUSED"));
    let (apps, requests) = drive(similar(), 2, [Ok(first(Some("NEXT"))), Ok(second)]);
    assert_eq!(ids(&apps.unwrap()), ["com.example.one", "com.example.two"]);
    assert_eq!(rpc_calls(&requests[0])[0].0, "ag2B9c");
    let (rpc_id, arguments) = &rpc_calls(&requests[1])[0];
    assert_eq!(rpc_id, "qnKhOb");
    assert_eq!(arguments[0][3], "NEXT");
}

#[test]
fn a_full_first_page_needs_no_second_request() {
    let (apps, requests) = drive(similar(), 1, [Ok(first(Some("NEXT")))]);
    assert_eq!(apps.unwrap().len(), 1);
    assert_eq!(requests.len(), 1);
}

#[test]
fn removes_duplicates_and_stops_when_a_page_adds_nothing() {
    let (apps, requests) = drive(
        similar(),
        5,
        [
            first(Some("PAGE_2")),
            cluster_page_rpc(&["com.example.one", "com.example.two"], Some("PAGE_3")),
            cluster_page_rpc(&["com.example.two"], Some("PAGE_4")),
        ]
        .map(Ok),
    );
    assert_eq!(ids(&apps.unwrap()), ["com.example.one", "com.example.two"]);
    assert_eq!(requests.len(), 3);
}

#[test]
fn stops_on_a_repeated_token_and_on_an_empty_page() {
    for (second, count) in [
        (cluster_page_rpc(&["com.example.two"], Some("NEXT")), 2),
        (cluster_page_rpc(&[], Some("MORE")), 1),
    ] {
        let (apps, requests) = drive(similar(), 5, [first(Some("NEXT")), second].map(Ok));
        assert_eq!(apps.unwrap().len(), count);
        assert_eq!(requests.len(), 2);
    }
}

#[test]
fn a_failed_page_is_an_error() {
    let failed = || Err(Error::HttpStatus { status: 500 });
    let (apps, requests) = drive(similar(), 5, [failed()]);
    assert_eq!(apps.unwrap_err().kind(), ErrorKind::HttpStatus);
    assert_eq!(requests.len(), 1);
    for (second, kind) in [
        (failed(), ErrorKind::HttpStatus),
        (Ok(rejected_rpc("qnKhOb", 5)), ErrorKind::RpcStatus),
        (Ok("broken".into()), ErrorKind::UnexpectedResponse),
    ] {
        let (apps, _) = drive(similar(), 5, [Ok(first(Some("NEXT"))), second]);
        assert_eq!(apps.unwrap_err().kind(), kind);
    }
}

#[test]
fn developer_applications_follow_the_same_pages() {
    let source = ClusterSource::Developer {
        developer_id: "1000000000000000001".into(),
    };
    let (apps, requests) = drive(
        source,
        5,
        [
            developer_apps_rpc(&["com.example.one"], Some("NEXT")),
            cluster_page_rpc(&["com.example.two"], None),
        ]
        .map(Ok),
    );
    assert_eq!(ids(&apps.unwrap()), ["com.example.one", "com.example.two"]);
    assert_eq!(rpc_calls(&requests[0])[0].0, "MRTdke");
    assert_eq!(rpc_calls(&requests[1])[0].1[0][3], "NEXT");
}
