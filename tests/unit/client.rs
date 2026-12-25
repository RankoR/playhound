use super::*;
use crate::{
    test_support::fixtures::{
        app_html, current_search_hero_html, search_html, search_item, search_rpc,
    },
    transport::{HttpResponse, test_support::FakeTransport},
};

#[test]
fn client_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Client>();
}

#[test]
fn builder_rejects_invalid_limits_before_creating_a_transport() {
    assert_eq!(
        Client::builder()
            .request_timeout(Duration::ZERO)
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

#[allow(clippy::unnecessary_wraps)]
fn ok(body: String) -> Result<HttpResponse> {
    Ok(HttpResponse {
        status: 200,
        retry_after: None,
        body,
    })
}

#[tokio::test]
async fn app_uses_fake_transport_and_default_locale() {
    let transport = FakeTransport::new([ok(app_html())]);
    let client = Client::with_test_transport(transport.clone());
    let app = client.app("com.example.app").await.unwrap();
    assert_eq!(app.overview.title, "Example App");
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].query.contains(&("hl".into(), "en".into())));
    assert!(requests[0].query.contains(&("gl".into(), "us".into())));
}

#[tokio::test]
async fn search_paginates_and_honors_limit() {
    let first = search_html(
        vec![search_item(Some("com.example.one"), "First")],
        Some("NEXT"),
    );
    let second = search_rpc(
        vec![
            search_item(Some("com.example.two"), "Second"),
            search_item(Some("com.example.three"), "Third"),
        ],
        None,
    );
    let transport = FakeTransport::new([ok(first), ok(second)]);
    let client = Client::with_test_transport(transport.clone());
    let apps = client
        .search(SearchQuery::new("example").limit(2))
        .await
        .unwrap();
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[1].title, "Second");
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn invalid_input_never_reaches_transport() {
    let transport = FakeTransport::new([]);
    let client = Client::with_test_transport(transport.clone());
    assert_eq!(
        client.app("").await.unwrap_err().kind(),
        crate::ErrorKind::InvalidInput
    );
    assert_eq!(
        client
            .search(SearchQuery::new(" "))
            .await
            .unwrap_err()
            .kind(),
        crate::ErrorKind::InvalidInput
    );
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn retries_transient_status_when_explicitly_enabled() {
    let transport = FakeTransport::new([ok_status(503, "temporarily unavailable"), ok(app_html())]);
    let config = crate::config::ClientConfig {
        retry_policy: RetryPolicy::exponential(1)
            .base_delay(Duration::ZERO)
            .max_delay(Duration::ZERO),
        ..crate::config::ClientConfig::default()
    };
    let client = Client::with_test_config(config, transport.clone());
    let app = client.app("com.example.app").await.unwrap();
    assert_eq!(app.overview.app_id.as_str(), "com.example.app");
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn retries_are_disabled_by_default() {
    let transport = FakeTransport::new([ok_status(503, "temporarily unavailable")]);
    let client = Client::with_test_transport(transport.clone());
    assert_eq!(
        client.app("com.example.app").await.unwrap_err().kind(),
        crate::ErrorKind::RateLimited
    );
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn does_not_retry_non_transient_http_status() {
    let transport = FakeTransport::new([ok_status(500, "server error")]);
    let config = crate::config::ClientConfig {
        retry_policy: RetryPolicy::exponential(3)
            .base_delay(Duration::ZERO)
            .max_delay(Duration::ZERO),
        ..crate::config::ClientConfig::default()
    };
    let client = Client::with_test_config(config, transport.clone());
    assert_eq!(
        client.app("com.example.app").await.unwrap_err().kind(),
        crate::ErrorKind::HttpStatus
    );
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn maps_app_404_to_typed_not_found_error() {
    let transport = FakeTransport::new([ok_status(404, "not found")]);
    let client = Client::with_test_transport(transport);
    let error = client.app("com.example.missing").await.unwrap_err();
    assert!(matches!(error, Error::AppNotFound { app_id } if app_id == "com.example.missing"));
}

#[tokio::test]
async fn repeated_search_token_stops_pagination() {
    let first = search_html(
        vec![search_item(Some("com.example.one"), "First")],
        Some("REPEATED"),
    );
    let second = search_rpc(
        vec![search_item(Some("com.example.two"), "Second")],
        Some("REPEATED"),
    );
    let transport = FakeTransport::new([ok(first), ok(second)]);
    let client = Client::with_test_transport(transport.clone());
    let apps = client
        .search(SearchQuery::new("example").limit(3))
        .await
        .unwrap();
    assert_eq!(apps.len(), 2);
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn search_deduplicates_continuation_pages_and_stops_when_no_new_apps_arrive() {
    let first = search_html(
        vec![search_item(Some("com.example.one"), "First")],
        Some("PAGE_2"),
    );
    let second = search_rpc(
        vec![
            search_item(Some("com.example.one"), "First Duplicate"),
            search_item(Some("com.example.two"), "Second"),
        ],
        Some("PAGE_3"),
    );
    let third = search_rpc(
        vec![search_item(Some("com.example.two"), "Second Duplicate")],
        Some("PAGE_4"),
    );
    let transport = FakeTransport::new([ok(first), ok(second), ok(third)]);
    let client = Client::with_test_transport(transport.clone());
    let apps = client
        .search(SearchQuery::new("example").limit(5))
        .await
        .unwrap();
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].app_id.as_str(), "com.example.one");
    assert_eq!(apps[1].app_id.as_str(), "com.example.two");
    assert_eq!(transport.requests.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn search_follows_current_ds4_continuation_and_deduplicates() {
    let first = current_search_hero_html(
        "com.example.hero",
        true,
        "com.example.card",
        Some("PAGE_2"),
        Some("TRACKING"),
    );
    let second = search_rpc(
        vec![
            search_item(Some("com.example.hero"), "Hero Duplicate"),
            search_item(Some("com.example.card"), "Card Duplicate"),
            search_item(Some("com.example.next"), "Next App"),
        ],
        None,
    );
    let transport = FakeTransport::new([ok(first), ok(second)]);
    let client = Client::with_test_transport(transport.clone());
    let apps = client
        .search(SearchQuery::new("example").limit(3))
        .await
        .unwrap();
    assert_eq!(apps.len(), 3);
    assert_eq!(apps[0].app_id.as_str(), "com.example.hero");
    assert_eq!(apps[0].developer_id.as_deref(), Some("HERO_DEV"));
    assert_eq!(apps[1].app_id.as_str(), "com.example.card");
    assert_eq!(apps[2].app_id.as_str(), "com.example.next");
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn search_returns_error_when_continuation_page_fails() {
    let first = current_search_hero_html(
        "com.example.hero",
        true,
        "com.example.card",
        Some("PAGE_2"),
        Some("TRACKING"),
    );
    let transport = FakeTransport::new([ok(first), ok_status(500, "server error")]);
    let client = Client::with_test_transport(transport.clone());
    let error = client
        .search(SearchQuery::new("example").limit(5))
        .await
        .unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::HttpStatus);
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[allow(clippy::unnecessary_wraps)]
fn ok_status(status: u16, body: &str) -> Result<HttpResponse> {
    Ok(HttpResponse {
        status,
        retry_after: None,
        body: body.into(),
    })
}

#[tokio::test]
async fn review_page_size_is_validated_before_transmission() {
    let transport = FakeTransport::new([]);
    let client = Client::with_test_transport(transport.clone());
    for page_size in [0, 4501] {
        let error = client
            .reviews(ReviewQuery::new("com.example.app").page_size(page_size))
            .await
            .unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::InvalidInput);
    }
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn rejected_review_call_reports_the_rpc_status() {
    let body = r#"[["wrb.fr","UsvDTd",null,null,null,[5],"generic"]]"#;
    let client = Client::with_test_transport(FakeTransport::new([ok(body.into())]));
    let error = client
        .reviews(ReviewQuery::new("com.example.app"))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::RpcStatus { code: 5, .. }));
}
