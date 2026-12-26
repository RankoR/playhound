use super::*;
use std::collections::VecDeque;

use crate::{
    Promotion,
    blocking::transport::BlockingTransport,
    test_support::fixtures::{
        app_root, app_rpc, apps_rpc, categories_rpc, developer_apps_rpc, developer_record,
        developer_rpc, event, event_list_rpc, events_rpc, home_row, home_rpc, list_rpc,
        promotion_page_rpc, promotion_rpc, rejected_rpc, reviews_rpc, robots_txt, search_card,
        search_page_rpc, search_rpc, similar_cluster, similar_rpc, sitemap_index_xml, sitemap_xml,
        stories_rpc, story, suggestions_rpc,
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
                location: None,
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
    for interval in [Duration::ZERO, Duration::MAX] {
        let error = Client::builder().request_interval(interval).build();
        assert_eq!(error.unwrap_err().kind(), crate::ErrorKind::Configuration);
    }
}

#[test]
fn blocking_client_exercises_every_operation_without_network() {
    let transport = FakeBlockingTransport::new([
        app_rpc(),
        app_rpc(),
        search_rpc(
            vec![search_card("com.example.search", "Search Result")],
            None,
        ),
        list_rpc(),
        reviews_rpc(),
        similar_rpc(vec![similar_cluster(&["com.example.similar"], None)]),
        developer_rpc(&developer_record()),
        developer_apps_rpc(&["com.example.one"], None),
        suggestions_rpc(),
        robots_txt(&["index.xml"]),
        sitemap_index_xml(&["https://play.google.com/sitemaps/example.xml.gz"]),
        sitemap_xml(&["https://play.google.com/store/apps/details?id=com.example.app"]),
        categories_rpc(),
        home_rpc(
            "w3QCWb",
            vec![home_row("Example row", &["com.example.app"])],
            None,
        ),
    ]);
    let client = Client::with_test_transport(transport.clone());

    assert_eq!(
        client.app("com.example.app").unwrap().overview.title,
        "Example App"
    );
    let apps = client.apps(AppsRequest::new(["com.example.app"])).unwrap();
    assert_eq!(apps[0].as_ref().unwrap().overview.title, "Example App");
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
    assert_eq!(
        client.similar("com.example.app").unwrap()[0]
            .app_id
            .as_str(),
        "com.example.similar"
    );
    let developer = client.developer("1000000000000000001").unwrap().unwrap();
    assert_eq!(developer.name, "Example Developer");
    let apps = client.developer_apps("1000000000000000001").unwrap();
    assert_eq!(apps[0].app_id.as_str(), "com.example.one");
    assert_ne!(client.suggestions("example").unwrap(), Vec::<String>::new());
    let files = client.sitemap_index().unwrap();
    let entries = client.sitemap(&files[0]).unwrap();
    assert_eq!(
        entries[0].app_id.as_ref().unwrap().as_str(),
        "com.example.app"
    );
    assert_eq!(client.categories().unwrap()[0].name, "Art & Design");
    let rows = client.home(HomeQuery::default()).unwrap();
    assert_eq!(rows[0].title, "Example row");
    assert_eq!(transport.requests.lock().unwrap().len(), 14);
}

#[test]
fn blocking_search_follows_continuation_pages_and_reports_their_errors() {
    let first = || {
        search_rpc(
            vec![search_card("com.example.one", "First")],
            Some("PAGE_2"),
        )
    };
    let second = search_page_rpc(vec![search_card("com.example.two", "Second")], None);
    let transport = FakeBlockingTransport::new([first(), second]);
    let client = Client::with_test_transport(transport.clone());
    let apps = client.search(SearchQuery::new("example").limit(5)).unwrap();
    assert_eq!(apps.len(), 2);
    assert_eq!(transport.requests.lock().unwrap().len(), 2);

    let transport = FakeBlockingTransport::new([first(), "broken".into()]);
    let error = Client::with_test_transport(transport)
        .search(SearchQuery::new("example").limit(5))
        .unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
}

#[test]
fn blocking_promotion_follows_continuation_pages() {
    let transport = FakeBlockingTransport::new([
        promotion_rpc(vec![search_card("com.example.one", "First")], Some("NEXT")),
        promotion_page_rpc(vec![search_card("com.example.two", "Second")], None),
    ]);
    let client = Client::with_test_transport(transport.clone());
    let apps = client.promotion(Promotion::TvGames).unwrap();
    assert_eq!(apps.len(), 2);
    assert_eq!(transport.requests.lock().unwrap().len(), 2);

    let request = PromotionQuery::new(Promotion::TvGames).limit(0);
    let error = client.promotion(request).unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::InvalidInput);
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[test]
fn blocking_events_loads_the_details() {
    let details = event("1", "Example event", serde_json::json!([[2]]));
    let transport = FakeBlockingTransport::new([event_list_rpc(&["1"]), events_rpc([Ok(details)])]);
    let client = Client::with_test_transport(transport.clone());
    let events = client.events("com.example.app").unwrap();
    assert_eq!(events[0].title, "Example event");
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[test]
fn blocking_stories_reads_the_list() {
    let transport = FakeBlockingTransport::new([stories_rpc(vec![story("mc_example")])]);
    let client = Client::with_test_transport(transport);
    let stories = client.stories("com.example.app").unwrap();
    assert_eq!(stories[0].id, "mc_example");
}

#[test]
fn blocking_device_details_has_an_entry_for_each_type() {
    let answers = (0..8).map(|position| (position, Ok(app_root())));
    let transport = FakeBlockingTransport::new([apps_rpc(answers)]);
    let client = Client::with_test_transport(transport.clone());
    assert_eq!(client.device_details("com.example.app").unwrap().len(), 8);
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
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

#[test]
fn blocking_invalid_review_filters_never_reach_transport() {
    let query = || ReviewQuery::new("com.example.app");
    let transport = FakeBlockingTransport::new([]);
    let client = Client::with_test_transport(transport.clone());
    for request in [
        query().score(0),
        query().score(6),
        query().keyword(" "),
        query().device_codename(""),
        query().app_version_code(0),
        query().app_version_code(u32::MAX),
        query()
            .keyword("word")
            .locale(Locale::new("de", "de").unwrap()),
        // Pairs that Google refuses or answers without one of the filters.
        query().keyword("word").sort(crate::ReviewSort::Rating),
        query().keyword("word").app_version_code(1),
        query().score(5).sentiment(crate::ReviewSentiment::Positive),
        query()
            .device_codename("example")
            .device_type(crate::DeviceType::Phone),
    ] {
        let error = client.reviews(request).unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::InvalidInput);
    }
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[test]
fn blocking_keyword_reviews_have_plain_text() {
    let review = serde_json::json!([
        "example-id",
        ["Example User"],
        4,
        null,
        "<b>Good</b> &amp; fast"
    ]);
    let body = crate::test_support::fixtures::rpc("UsvDTd", serde_json::json!([[review]]));
    let transport = FakeBlockingTransport::new([body]);
    let client = Client::with_test_transport(transport);
    let page = client
        .reviews(ReviewQuery::new("com.example.app").keyword("good"))
        .unwrap();
    assert_eq!(page.items[0].text.as_deref(), Some("Good & fast"));
}

#[test]
fn blocking_review_and_its_history_are_fetched_by_id() {
    use crate::test_support::fixtures::{review_row, review_rpc};
    let current = review_row(2, "Current", Some(1_600_000_000));
    let first = review_row(5, "First", Some(1_500_000_000));
    let transport = FakeBlockingTransport::new([
        review_rpc(&serde_json::json!([current])),
        review_rpc(&serde_json::json!([current, first])),
    ]);
    let client = Client::with_test_transport(transport.clone());
    let review = client.review("com.example.app", "example-id").unwrap();
    assert_eq!(review.score, 2);
    let versions = client
        .review_history("com.example.app", &review.id)
        .unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[1].text.as_deref(), Some("First"));
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[test]
fn blocking_invalid_review_ids_never_reach_transport() {
    let transport = FakeBlockingTransport::new([]);
    let client = Client::with_test_transport(transport.clone());
    for (app_id, review_id) in [("com.example.app", " "), ("", "example-id")] {
        let errors = [
            client.review(app_id, review_id).unwrap_err(),
            client.review_history(app_id, review_id).unwrap_err(),
        ];
        for error in errors {
            assert_eq!(error.kind(), crate::ErrorKind::InvalidInput);
        }
    }
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[test]
fn blocking_calls_without_the_fallback_return_their_error_after_one_request() {
    let config = ClientBuilder::default().web_page_fallback(false).config;
    let refused = |rejected: String| {
        [
            (
                refused_response(200, &rejected),
                crate::ErrorKind::RpcStatus,
            ),
            (
                refused_response(500, "refused"),
                crate::ErrorKind::HttpStatus,
            ),
            (
                refused_response(200, "changed"),
                crate::ErrorKind::UnexpectedResponse,
            ),
        ]
    };
    for (response, kind) in refused(apps_rpc([(0, Err(13))])) {
        let transport = FakeBlockingTransport::with_responses([response.clone(), response]);
        let client = Client::with_test_config(config.clone(), transport.clone());
        let error = client.app("com.example.app").unwrap_err();
        assert_eq!(error.kind(), kind);
        assert_eq!(transport.requests.lock().unwrap().len(), 1);

        let request = AppsRequest::new(["com.example.app"]);
        let apps = client.apps(request).unwrap();
        assert_eq!(apps[0].as_ref().unwrap_err().kind(), kind);
        assert_eq!(transport.requests.lock().unwrap().len(), 2);
    }
    for (response, kind) in refused(rejected_rpc("lGYRle", 13)) {
        let transport = FakeBlockingTransport::with_responses([response]);
        let client = Client::with_test_config(config.clone(), transport.clone());
        let error = client.search("example").unwrap_err();
        assert_eq!(error.kind(), kind);
        assert_eq!(transport.requests.lock().unwrap().len(), 1);
    }

    let missing = refused_response(200, &apps_rpc([(0, Err(5))]));
    let transport = FakeBlockingTransport::with_responses([missing]);
    let client = Client::with_test_config(config, transport.clone());
    let error = client.app("com.example.app").unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::NotFound);
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[test]
fn a_block_is_not_retried_and_does_not_lead_to_the_website() {
    let blocked = Ok(HttpResponse {
        status: 302,
        retry_after: Some(Duration::ZERO),
        location: Some("https://www.google.com/sorry/index".into()),
        body: String::new(),
    });
    let config = crate::config::ClientConfig {
        retry_policy: RetryPolicy::exponential(3)
            .base_delay(Duration::ZERO)
            .max_delay(Duration::ZERO),
        ..crate::config::ClientConfig::default()
    };
    let transport = FakeBlockingTransport::with_responses([blocked]);
    let client = Client::with_test_config(config, transport.clone());
    let error = client.app("com.example.app").unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::Blocked);
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[allow(clippy::unnecessary_wraps)]
fn refused_response(status: u16, body: &str) -> Result<HttpResponse> {
    Ok(HttpResponse {
        status,
        retry_after: None,
        location: None,
        body: body.to_owned(),
    })
}
