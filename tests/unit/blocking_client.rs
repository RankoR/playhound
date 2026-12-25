use super::*;
use std::collections::VecDeque;

use crate::{
    blocking::transport::BlockingTransport,
    test_support::fixtures::{
        app_html, current_search_hero_html, list_rpc, reviews_rpc, search_html, search_item,
        search_rpc, suggestions_rpc,
    },
    transport::{HttpRequest, HttpResponse},
};

struct FakeBlockingTransport {
    requests: Mutex<Vec<HttpRequest>>,
    responses: Mutex<VecDeque<Result<HttpResponse>>>,
}

impl FakeBlockingTransport {
    fn new(bodies: impl IntoIterator<Item = String>) -> Arc<Self> {
        Self::with_responses(bodies.into_iter().map(|body| {
            Ok(HttpResponse {
                status: 200,
                retry_after: None,
                body,
            })
        }))
    }

    fn with_responses(responses: impl IntoIterator<Item = Result<HttpResponse>>) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            responses: Mutex::new(responses.into_iter().collect()),
        })
    }
}

impl BlockingTransport for FakeBlockingTransport {
    fn execute(&self, request: HttpRequest) -> Result<HttpResponse> {
        self.requests.lock().unwrap().push(request);
        self.responses
            .lock()
            .unwrap()
            .pop_front()
            .expect("fake response")
    }
}

#[test]
fn blocking_client_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Client>();
}

#[test]
fn blocking_builder_rejects_invalid_limits_before_creating_a_transport() {
    assert_eq!(
        Client::builder()
            .connect_timeout(Duration::ZERO)
            .build()
            .unwrap_err()
            .kind(),
        crate::ErrorKind::Configuration
    );
    assert_eq!(
        Client::builder()
            .max_response_bytes(0)
            .build()
            .unwrap_err()
            .kind(),
        crate::ErrorKind::Configuration
    );
}

#[test]
fn blocking_client_exercises_every_operation_without_network() {
    let transport = FakeBlockingTransport::new([
        app_html(),
        search_html(
            vec![search_item(Some("com.example.search"), "Search Result")],
            None,
        ),
        list_rpc(),
        reviews_rpc(),
        suggestions_rpc(),
    ]);
    let client = Client::with_test_transport(transport.clone());

    assert_eq!(
        client.app("com.example.app").unwrap().overview.title,
        "Example App"
    );
    assert_eq!(
        client.search(SearchQuery::new("example")).unwrap()[0]
            .app_id
            .as_str(),
        "com.example.search"
    );
    assert_ne!(client.list(ListQuery::default()).unwrap(), Vec::new());
    assert_ne!(
        client
            .reviews(ReviewQuery::new("com.example.app"))
            .unwrap()
            .items,
        Vec::new()
    );
    assert_ne!(client.suggestions("example").unwrap(), Vec::<String>::new());
    assert_eq!(transport.requests.lock().unwrap().len(), 5);
}

#[test]
fn blocking_search_deduplicates_continuation_pages_and_stops_when_no_new_apps_arrive() {
    let transport = FakeBlockingTransport::new([
        search_html(
            vec![search_item(Some("com.example.one"), "First")],
            Some("PAGE_2"),
        ),
        crate::test_support::fixtures::search_rpc(
            vec![
                search_item(Some("com.example.one"), "First Duplicate"),
                search_item(Some("com.example.two"), "Second"),
            ],
            Some("PAGE_3"),
        ),
        crate::test_support::fixtures::search_rpc(
            vec![search_item(Some("com.example.two"), "Second Duplicate")],
            Some("PAGE_4"),
        ),
    ]);
    let client = Client::with_test_transport(transport.clone());
    let apps = client.search(SearchQuery::new("example").limit(5)).unwrap();
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].app_id.as_str(), "com.example.one");
    assert_eq!(apps[1].app_id.as_str(), "com.example.two");
    assert_eq!(transport.requests.lock().unwrap().len(), 3);
}

#[test]
fn blocking_search_follows_current_ds4_continuation_and_deduplicates() {
    let transport = FakeBlockingTransport::new([
        current_search_hero_html(
            "com.example.hero",
            true,
            "com.example.card",
            Some("PAGE_2"),
            Some("TRACKING"),
        ),
        search_rpc(
            vec![
                search_item(Some("com.example.hero"), "Hero Duplicate"),
                search_item(Some("com.example.card"), "Card Duplicate"),
                search_item(Some("com.example.next"), "Next App"),
            ],
            None,
        ),
    ]);
    let client = Client::with_test_transport(transport.clone());
    let apps = client.search(SearchQuery::new("example").limit(3)).unwrap();
    assert_eq!(apps.len(), 3);
    assert_eq!(apps[0].app_id.as_str(), "com.example.hero");
    assert_eq!(apps[0].developer_id.as_deref(), Some("HERO_DEV"));
    assert_eq!(apps[1].app_id.as_str(), "com.example.card");
    assert_eq!(apps[2].app_id.as_str(), "com.example.next");
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[test]
fn blocking_search_returns_error_when_continuation_page_fails() {
    let first = current_search_hero_html(
        "com.example.hero",
        true,
        "com.example.card",
        Some("PAGE_2"),
        Some("TRACKING"),
    );
    let transport = FakeBlockingTransport::with_responses([
        Ok(HttpResponse {
            status: 200,
            retry_after: None,
            body: first,
        }),
        Ok(HttpResponse {
            status: 500,
            retry_after: None,
            body: "server error".into(),
        }),
    ]);
    let client = Client::with_test_transport(transport.clone());
    let error = client
        .search(SearchQuery::new("example").limit(5))
        .unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::HttpStatus);
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[test]
fn blocking_review_page_size_is_validated_before_transmission() {
    let transport = FakeBlockingTransport::new([]);
    let client = Client::with_test_transport(transport.clone());
    for page_size in [0, 4501] {
        let error = client
            .reviews(ReviewQuery::new("com.example.app").page_size(page_size))
            .unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::InvalidInput);
    }
    assert!(transport.requests.lock().unwrap().is_empty());
}
