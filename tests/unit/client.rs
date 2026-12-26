use std::{future::Future, pin::Pin};

use futures_util::{FutureExt, future::join_all};

use super::*;
use crate::{
    Promotion,
    test_support::fixtures::{
        app_root, app_rpc, apps_rpc, categories_rpc, cluster, cluster_page_rpc,
        current_search_html, developer_apps_rpc, developer_record, developer_rpc, event,
        event_list_rpc, events_rpc, home_row, home_rpc, promotion_page_rpc, promotion_rpc,
        rejected_rpc, robots_txt, search_card, search_page_rpc, search_rpc, similar_rpc,
        sitemap_index_xml, sitemap_xml, stories_rpc, story,
    },
    transport::{AsyncTransport, HttpResponse, test_support::FakeTransport},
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

#[tokio::test]
async fn request_interval_also_separates_the_pages_of_one_operation() {
    let transport = FakeTransport::new([
        ok(search_rpc(
            vec![search_card("com.example.one", "First")],
            Some("NEXT"),
        )),
        ok(search_page_rpc(
            vec![search_card("com.example.two", "Second")],
            None,
        )),
    ]);
    let interval = Duration::from_millis(60);
    let config = ClientConfig {
        request_interval: Some(interval),
        ..ClientConfig::default()
    };
    let client = Client::with_test_config(config, transport);
    let start = std::time::Instant::now();
    let apps = client.search("example").await.unwrap();
    assert_eq!(apps.len(), 2);
    assert!(start.elapsed() >= interval);
}

/// Remembers when each request starts.
struct TimedTransport {
    answers: Arc<FakeTransport>,
    starts: Mutex<Vec<Instant>>,
}

impl AsyncTransport for TimedTransport {
    fn execute<'a>(
        &'a self,
        request: HttpRequest,
    ) -> Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send + 'a>> {
        self.starts.lock().unwrap().push(Instant::now());
        self.answers.execute(request)
    }
}

fn timed_client(
    config: ClientConfig,
    answers: impl IntoIterator<Item = Result<HttpResponse>>,
) -> (Client, Arc<TimedTransport>) {
    let transport = Arc::new(TimedTransport {
        answers: FakeTransport::new(answers),
        starts: Mutex::default(),
    });
    (
        Client::with_test_config(config, transport.clone()),
        transport,
    )
}

fn with_interval(interval: Duration) -> ClientConfig {
    ClientConfig {
        request_interval: Some(interval),
        ..ClientConfig::default()
    }
}

/// Checks that no request starts before its turn. A busy computer can only make
/// a start later.
fn assert_turns(begin: Instant, starts: &[Instant], interval: Duration) {
    for (turn, start) in (0..).zip(starts) {
        assert!(*start >= begin + interval * turn, "turn {turn}");
    }
}

#[tokio::test]
async fn concurrent_requests_of_clones_share_the_interval() {
    let interval = Duration::from_millis(40);
    let (client, transport) = timed_client(with_interval(interval), (0..5).map(|_| ok(app_rpc())));
    let clones: Vec<_> = (0..5).map(|_| client.clone()).collect();
    let begin = Instant::now();
    let apps = join_all(clones.iter().map(|client| client.app("com.example.app"))).await;
    assert!(apps.iter().all(Result::is_ok));
    let starts = transport.starts.lock().unwrap();
    assert_eq!(starts.len(), 5);
    assert_turns(begin, &starts, interval);
}

#[tokio::test]
async fn retries_wait_for_the_request_interval() {
    let interval = Duration::from_millis(40);
    let config = ClientConfig {
        retry_policy: RetryPolicy::exponential(2)
            .base_delay(Duration::ZERO)
            .max_delay(Duration::ZERO),
        ..with_interval(interval)
    };
    let unavailable = || {
        Ok(HttpResponse {
            status: 503,
            ..ok(String::new())?
        })
    };
    let (client, transport) = timed_client(config, [unavailable(), unavailable(), ok(app_rpc())]);
    let begin = Instant::now();
    client.app("com.example.app").await.unwrap();
    let starts = transport.starts.lock().unwrap();
    assert_eq!(starts.len(), 3);
    assert_turns(begin, &starts, interval);
}

#[test]
fn only_a_request_interval_makes_requests_wait() {
    let answers = || (0..10).map(|_| ok(app_rpc()));
    // The answers are ready, so a request that does not wait ends at once.
    let (client, _) = timed_client(ClientConfig::default(), answers());
    for _ in 0..10 {
        assert!(client.app("com.example.app").now_or_never().is_some());
    }
    let (client, _) = timed_client(with_interval(Duration::from_secs(3600)), answers());
    assert!(client.app("com.example.app").now_or_never().is_some());
    assert!(client.app("com.example.app").now_or_never().is_none());
    assert!(
        client
            .clone()
            .app("com.example.app")
            .now_or_never()
            .is_none()
    );
}

#[test]
fn an_idle_time_saves_no_requests() {
    let second = Duration::from_secs(1);
    let throttle = Throttle::new(second);
    let begin = Instant::now();
    assert_eq!(throttle.take_turn(begin), None);
    assert_eq!(throttle.take_turn(begin), Some(second));
    let later = begin + second * 100;
    assert_eq!(throttle.take_turn(later), None);
    assert_eq!(throttle.take_turn(later), Some(second));
    assert_eq!(throttle.take_turn(later + second), None);
}

#[test]
fn requests_that_wake_up_late_do_not_start_together() {
    let interval = Duration::from_millis(100);
    let (client, transport) = timed_client(with_interval(interval), (0..4).map(|_| ok(app_rpc())));
    assert!(client.app("com.example.app").now_or_never().is_some());
    let mut waiting: Vec<_> = (0..3)
        .map(|_| Box::pin(client.app("com.example.app")))
        .collect();
    // On a busy computer, one of them can already start here.
    waiting.retain_mut(|request| request.as_mut().now_or_never().is_none());
    // Nobody asks the requests for longer than all their turns take.
    std::thread::sleep(interval * 4);
    let earlier = transport.starts.lock().unwrap().len();
    let begin = Instant::now();
    for request in &mut waiting {
        let _ = request.as_mut().now_or_never();
    }
    let starts = transport.starts.lock().unwrap();
    assert_turns(begin, &starts[earlier..], interval);
}

#[test]
fn cancelled_requests_do_not_delay_others() {
    let hour = Duration::from_secs(3600);
    let throttle = Throttle::new(hour);
    assert!(throttle.wait().now_or_never().is_some());
    let started = Instant::now();
    for _ in 0..200 {
        assert!(throttle.wait().now_or_never().is_none());
    }
    assert_eq!(throttle.take_turn(started + hour), None);
}

#[cfg(feature = "unstable-live-check")]
#[tokio::test]
async fn the_pages_of_the_website_can_be_read_without_a_refused_call() {
    use crate::test_support::fixtures::app_html;

    let transport = FakeTransport::new([ok(app_html()), ok(current_search_html(None))]);
    let client = Client::with_test_transport(transport.clone());
    let app = client.app_from_page("com.example.app").await.unwrap();
    assert!(app.from_web_page);
    let apps = client.search_from_page("example").await.unwrap();
    assert_ne!(apps, Vec::new());
    let requests = transport.requests.lock().unwrap();
    let paths: Vec<_> = requests
        .iter()
        .map(|request| request.path.as_str())
        .collect();
    assert_eq!(paths, ["/store/apps/details", "/store/search"]);
}

#[allow(clippy::unnecessary_wraps)]
fn ok(body: String) -> Result<HttpResponse> {
    Ok(HttpResponse {
        status: 200,
        retry_after: None,
        location: None,
        body,
    })
}

#[tokio::test]
async fn app_uses_fake_transport_and_default_locale() {
    let transport = FakeTransport::new([ok(app_rpc())]);
    let client = Client::with_test_transport(transport.clone());
    let app = client.app("com.example.app").await.unwrap();
    assert_eq!(app.overview.title, "Example App");
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].query.contains(&("hl".into(), "en".into())));
    assert!(requests[0].query.contains(&("gl".into(), "us".into())));
}

#[tokio::test]
async fn apps_returns_one_result_per_requested_id() {
    let body = apps_rpc([(1, Err(5)), (0, Ok(app_root()))]);
    let transport = FakeTransport::new([ok(body)]);
    let client = Client::with_test_transport(transport.clone());
    let request = AppsRequest::new(["com.example.one", "com.example.two"])
        .locale(Locale::new("de", "at").unwrap());
    let apps = client.apps(request).await.unwrap();
    assert_eq!(
        apps[0].as_ref().unwrap().overview.app_id.as_str(),
        "com.example.one"
    );
    assert!(matches!(&apps[1], Err(Error::AppNotFound { app_id }) if app_id == "com.example.two"));
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].query.contains(&("gl".into(), "at".into())));
}

#[tokio::test]
async fn search_paginates_and_honors_limit() {
    let first = search_rpc(vec![search_card("com.example.one", "First")], Some("NEXT"));
    let second = search_page_rpc(
        vec![
            search_card("com.example.two", "Second"),
            search_card("com.example.three", "Third"),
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
async fn search_uses_the_search_page_when_the_call_is_refused() {
    let transport =
        FakeTransport::new([ok(rejected_rpc("lGYRle", 5)), ok(current_search_html(None))]);
    let client = Client::with_test_transport(transport.clone());
    let apps = client.search("example").await.unwrap();
    assert_eq!(apps[0].app_id.as_str(), "com.example.current");
    assert_eq!(transport.requests.lock().unwrap()[1].path, "/store/search");
}

#[tokio::test]
async fn similar_returns_the_selected_cluster_over_several_pages() {
    let first = similar_rpc(vec![cluster(
        Some("more_by_1000000000000000001"),
        "/store/apps/collection/cluster?gsr=EXAMPLE",
        &["com.example.one"],
        Some("NEXT"),
    )]);
    let second = cluster_page_rpc(&["com.example.two", "com.example.three"], None);
    let transport = FakeTransport::new([ok(first), ok(second)]);
    let client = Client::with_test_transport(transport.clone());
    let query = SimilarQuery::new("com.example.app")
        .cluster(crate::AppCluster::SameDeveloper)
        .limit(2)
        .locale(Locale::new("de", "at").unwrap());
    let apps = client.similar(query).await.unwrap();
    assert_eq!(apps[1].app_id.as_str(), "com.example.two");
    assert_eq!(apps.len(), 2);
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    for request in requests.iter() {
        assert!(request.query.contains(&("gl".into(), "at".into())));
    }
}

#[tokio::test]
async fn developer_operations_take_the_numeric_id() {
    const ID: &str = "1000000000000000001";
    let transport = FakeTransport::new([
        ok(developer_apps_rpc(&["com.example.one"], Some("NEXT"))),
        ok(cluster_page_rpc(&["com.example.two"], None)),
        ok(developer_rpc(&developer_record())),
        ok(rejected_rpc("Ws7gDc", 5)),
    ]);
    let client = Client::with_test_transport(transport.clone());
    let locale = Locale::new("de", "at").unwrap();
    let query = DeveloperAppsQuery::new(ID).limit(5).locale(locale.clone());
    assert_eq!(client.developer_apps(query).await.unwrap().len(), 2);
    let request = DeveloperRequest::new(ID).locale(locale);
    let developer = client.developer(request).await.unwrap().unwrap();
    assert_eq!(developer.name, "Example Developer");
    for request in transport.requests.lock().unwrap().iter() {
        assert!(request.query.contains(&("gl".into(), "at".into())));
    }
    assert_eq!(client.developer(ID).await.unwrap(), None);
}

#[tokio::test]
async fn a_developer_name_is_not_an_id() {
    let transport = FakeTransport::new([]);
    let client = Client::with_test_transport(transport.clone());
    for id in ["", "Example Developer", "12a"] {
        let error = client.developer(id).await.unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::InvalidInput);
        let error = client.developer_apps(id).await.unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::InvalidInput);
    }
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn promotion_paginates_in_the_requested_locale() {
    let transport = FakeTransport::new([
        ok(promotion_rpc(
            vec![search_card("com.example.one", "First")],
            Some("NEXT"),
        )),
        ok(promotion_page_rpc(
            vec![search_card("com.example.two", "Second")],
            None,
        )),
    ]);
    let client = Client::with_test_transport(transport.clone());
    let request =
        PromotionQuery::new(Promotion::EarlyAccessGames).locale(Locale::new("de", "at").unwrap());
    let apps = client.promotion(request).await.unwrap();
    assert_eq!(apps[1].title, "Second");
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    for request in requests.iter() {
        assert!(request.query.contains(&("gl".into(), "at".into())));
    }
}

#[tokio::test]
async fn events_loads_the_details_in_the_requested_locale() {
    let details = event("1", "Example event", serde_json::json!([[2]]));
    let transport = FakeTransport::new([ok(event_list_rpc(&["1"])), ok(events_rpc([Ok(details)]))]);
    let client = Client::with_test_transport(transport.clone());
    let request = AppRequest::new("com.example.app").locale(Locale::new("de", "at").unwrap());
    let events = client.events(request).await.unwrap();
    assert_eq!(events[0].title, "Example event");
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    for request in requests.iter() {
        assert!(request.query.contains(&("gl".into(), "at".into())));
    }
}

#[tokio::test]
async fn stories_uses_the_requested_locale() {
    let transport = FakeTransport::new([ok(stories_rpc(vec![story("mc_example")]))]);
    let client = Client::with_test_transport(transport.clone());
    let request = AppRequest::new("com.example.app").locale(Locale::new("de", "at").unwrap());
    let stories = client.stories(request).await.unwrap();
    assert_eq!(stories[0].id, "mc_example");
    let requests = transport.requests.lock().unwrap();
    assert!(requests[0].query.contains(&("gl".into(), "at".into())));
}

#[tokio::test]
async fn device_details_uses_the_requested_locale() {
    let answers = (0..8).map(|position| (position, Ok(app_root())));
    let transport = FakeTransport::new([ok(apps_rpc(answers))]);
    let client = Client::with_test_transport(transport.clone());
    let request = AppRequest::new("com.example.app").locale(Locale::new("de", "at").unwrap());
    assert_eq!(client.device_details(request).await.unwrap().len(), 8);
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].query.contains(&("gl".into(), "at".into())));
}

#[test]
fn operation_futures_can_be_spawned() {
    fn assert_send<T: Send>(_: &T) {}
    let client = Client::with_test_transport(FakeTransport::new([]));
    assert_send(&client.search("example"));
    assert_send(&client.app("com.example.app"));
    assert_send(&client.similar("com.example.app"));
    assert_send(&client.developer("1000000000000000001"));
    assert_send(&client.developer_apps("1000000000000000001"));
    assert_send(&client.review("com.example.app", "example-id"));
    assert_send(&client.review_history("com.example.app", "example-id"));
    assert_send(&client.promotion(Promotion::EarlyAccessGames));
    assert_send(&client.events("com.example.app"));
    assert_send(&client.stories("com.example.app"));
    assert_send(&client.device_details("com.example.app"));
    assert_send(&client.apps(AppsRequest::new(["com.example.app"])));
    assert_send(&client.sitemap_index());
    assert_send(&client.home(HomeQuery::default()));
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
            .apps(AppsRequest::new(["com.example.app", ""]))
            .await
            .unwrap_err()
            .kind(),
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
    for query in [
        SimilarQuery::new(""),
        SimilarQuery::new("com.example.app").limit(0),
    ] {
        assert_eq!(
            client.similar(query).await.unwrap_err().kind(),
            crate::ErrorKind::InvalidInput
        );
    }
    assert_eq!(
        client.device_details("").await.unwrap_err().kind(),
        crate::ErrorKind::InvalidInput
    );
    assert_eq!(
        client.stories("").await.unwrap_err().kind(),
        crate::ErrorKind::InvalidInput
    );
    assert_eq!(
        client.events("").await.unwrap_err().kind(),
        crate::ErrorKind::InvalidInput
    );
    assert_eq!(
        client
            .promotion(PromotionQuery::new(Promotion::EarlyAccessGames).limit(0))
            .await
            .unwrap_err()
            .kind(),
        crate::ErrorKind::InvalidInput
    );
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn retries_transient_status_when_explicitly_enabled() {
    let transport = FakeTransport::new([ok_status(503, "temporarily unavailable"), ok(app_rpc())]);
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
    let transport = FakeTransport::new([
        ok_status(500, "server error"),
        ok_status(500, "server error"),
    ]);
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
    // The details call and the details page, once each.
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_block_is_not_retried_and_does_not_lead_to_the_website() {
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
    let transport = FakeTransport::new([blocked]);
    let client = Client::with_test_config(config, transport.clone());
    let error = client.app("com.example.app").await.unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::Blocked);
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn maps_app_404_to_typed_not_found_error() {
    let transport =
        FakeTransport::new([ok_status(404, "no such call"), ok_status(404, "not found")]);
    let client = Client::with_test_transport(transport);
    let error = client.app("com.example.missing").await.unwrap_err();
    assert!(matches!(error, Error::AppNotFound { app_id } if app_id == "com.example.missing"));
}

#[allow(clippy::unnecessary_wraps)]
fn ok_status(status: u16, body: &str) -> Result<HttpResponse> {
    Ok(HttpResponse {
        status,
        retry_after: None,
        location: None,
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

#[tokio::test]
async fn invalid_review_filters_never_reach_transport() {
    let query = || ReviewQuery::new("com.example.app");
    let transport = FakeTransport::new([]);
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
        let error = client.reviews(request).await.unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::InvalidInput);
    }
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn keyword_reviews_have_plain_text() {
    let review = serde_json::json!([
        "example-id",
        ["Example User"],
        4,
        null,
        "<b>Good</b> &amp; fast"
    ]);
    let body = crate::test_support::fixtures::rpc("UsvDTd", serde_json::json!([[review]]));
    let transport = FakeTransport::new([ok(body)]);
    let client = Client::with_test_transport(transport);
    let page = client
        .reviews(ReviewQuery::new("com.example.app").keyword("good"))
        .await
        .unwrap();
    assert_eq!(page.items[0].text.as_deref(), Some("Good & fast"));
}

#[tokio::test]
async fn review_and_its_history_are_fetched_by_id() {
    use crate::test_support::fixtures::{review_row, review_rpc};
    let current = review_row(2, "Current", Some(1_600_000_000));
    let first = review_row(5, "First", Some(1_500_000_000));
    let transport = FakeTransport::new([
        ok(review_rpc(&serde_json::json!([current]))),
        ok(review_rpc(&serde_json::json!([current, first]))),
    ]);
    let client = Client::with_test_transport(transport.clone());
    let review = client
        .review("com.example.app", "example-id")
        .await
        .unwrap();
    assert_eq!(review.score, 2);
    let versions = client
        .review_history("com.example.app", &review.id)
        .await
        .unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[1].text.as_deref(), Some("First"));
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn invalid_review_ids_never_reach_transport() {
    let transport = FakeTransport::new([]);
    let client = Client::with_test_transport(transport.clone());
    for (app_id, review_id) in [("com.example.app", " "), ("", "example-id")] {
        let errors = [
            client.review(app_id, review_id).await.unwrap_err(),
            client.review_history(app_id, review_id).await.unwrap_err(),
        ];
        for error in errors {
            assert_eq!(error.kind(), crate::ErrorKind::InvalidInput);
        }
    }
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn sitemap_reads_the_requested_file() {
    let body = sitemap_xml(&["https://play.google.com/store/apps/details?id=com.example.app"]);
    let transport = FakeTransport::new([ok(body)]);
    let client = Client::with_test_transport(transport.clone());
    let file = SitemapFile::new("https://play.google.com/sitemaps/example.xml.gz").unwrap();
    let entries = client.sitemap(&file).await.unwrap();
    assert_eq!(entries[0].kind, crate::SitemapKind::Application);
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests[0].path, "/sitemaps/example.xml.gz");
    assert_eq!(requests[0].query, []);
}

#[tokio::test]
async fn sitemap_index_follows_robots_txt() {
    let file = "https://play.google.com/sitemaps/example.xml.gz";
    let transport = FakeTransport::new([
        ok(robots_txt(&["index.xml"])),
        ok(sitemap_index_xml(&[file])),
    ]);
    let client = Client::with_test_transport(transport.clone());
    assert_eq!(client.sitemap_index().await.unwrap()[0].as_str(), file);
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn categories_use_the_default_locale() {
    let transport = FakeTransport::new([ok(categories_rpc())]);
    let config = crate::config::ClientConfig {
        locale: Locale::new("de", "at").unwrap(),
        ..crate::config::ClientConfig::default()
    };
    let client = Client::with_test_config(config, transport.clone());
    let categories = client.categories().await.unwrap();
    assert_eq!(categories[0].category, crate::Category::ArtAndDesign);
    let requests = transport.requests.lock().unwrap();
    assert!(requests[0].query.contains(&("hl".into(), "de".into())));
    assert!(requests[0].query.contains(&("gl".into(), "at".into())));
}

#[tokio::test]
async fn home_follows_pages_and_validates_its_input() {
    let row = |title| vec![home_row(title, &["com.example.app"])];
    let transport = FakeTransport::new([
        ok(home_rpc("w3QCWb", row("First"), Some("NEXT"))),
        ok(home_rpc("w3QCWb", row("Second"), None)),
    ]);
    let client = Client::with_test_transport(transport.clone());
    let query = HomeQuery::default().locale(Locale::new("de", "at").unwrap());
    let rows = client.home(query).await.unwrap();
    assert_eq!(rows[1].title, "Second");
    let error = client.home(HomeQuery::default().limit(0)).await;
    assert_eq!(error.unwrap_err().kind(), crate::ErrorKind::InvalidInput);
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].query.contains(&("gl".into(), "at".into())));
}

#[tokio::test]
async fn calls_without_the_fallback_return_their_error_after_one_request() {
    let config = ClientBuilder::default().web_page_fallback(false).config;
    let refused = |rejected: String| {
        [
            (ok_status(200, &rejected), crate::ErrorKind::RpcStatus),
            (ok_status(500, "refused"), crate::ErrorKind::HttpStatus),
            (
                ok_status(200, "changed"),
                crate::ErrorKind::UnexpectedResponse,
            ),
        ]
    };
    for (response, kind) in refused(apps_rpc([(0, Err(13))])) {
        let transport = FakeTransport::new([response.clone(), response]);
        let client = Client::with_test_config(config.clone(), transport.clone());
        let error = client.app("com.example.app").await.unwrap_err();
        assert_eq!(error.kind(), kind);
        assert_eq!(transport.requests.lock().unwrap().len(), 1);

        let request = AppsRequest::new(["com.example.app"]);
        let apps = client.apps(request).await.unwrap();
        assert_eq!(apps[0].as_ref().unwrap_err().kind(), kind);
        assert_eq!(transport.requests.lock().unwrap().len(), 2);
    }
    for (response, kind) in refused(rejected_rpc("lGYRle", 13)) {
        let transport = FakeTransport::new([response]);
        let client = Client::with_test_config(config.clone(), transport.clone());
        let error = client.search("example").await.unwrap_err();
        assert_eq!(error.kind(), kind);
        assert_eq!(transport.requests.lock().unwrap().len(), 1);
    }

    let missing = ok_status(200, &apps_rpc([(0, Err(5))]));
    let transport = FakeTransport::new([missing]);
    let client = Client::with_test_config(config, transport.clone());
    let error = client.app("com.example.app").await.unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::NotFound);
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}
