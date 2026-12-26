use super::*;

fn response(status: u16) -> HttpResponse {
    HttpResponse {
        status,
        retry_after: Some(std::time::Duration::from_secs(7)),
        location: None,
        body: "body".into(),
    }
}

#[test]
fn classifies_success_rate_limits_and_other_statuses() {
    assert_eq!(classify(response(200)).unwrap(), "body");
    let limited = classify(response(429)).unwrap_err();
    assert_eq!(limited.kind(), crate::ErrorKind::RateLimited);
    assert!(matches!(
        limited,
        Error::RateLimited { retry_after: Some(delay) }
            if delay == std::time::Duration::from_secs(7)
    ));
    assert_eq!(
        classify(response(503)).unwrap_err().kind(),
        crate::ErrorKind::RateLimited
    );
    assert_eq!(
        classify(response(404)).unwrap_err().kind(),
        crate::ErrorKind::HttpStatus
    );
    assert_eq!(
        classify(response(599)).unwrap_err().kind(),
        crate::ErrorKind::HttpStatus
    );
}

#[test]
fn a_redirect_to_the_block_page_is_a_rate_limit() {
    let redirect = |status, location: Option<&str>| HttpResponse {
        location: location.map(Into::into),
        ..response(status)
    };
    let block_page = "https://www.google.com/sorry/index?continue=https://play.google.com/";
    let blocked = classify(redirect(302, Some(block_page))).unwrap_err();
    assert_eq!(blocked.kind(), crate::ErrorKind::RateLimited);
    for location in [
        None,
        Some("https://consent.google.com/m?continue=https://play.google.com/sorry/"),
        Some("/relative"),
    ] {
        let error = classify(redirect(302, location)).unwrap_err();
        assert!(matches!(error, Error::HttpStatus { status: 302 }));
    }
    assert_eq!(classify(redirect(200, Some(block_page))).unwrap(), "body");
}

#[test]
fn reads_the_target_of_a_redirect() {
    let mut headers = HeaderMap::new();
    assert_eq!(redirect_target(&headers), None);
    let target = "https://www.google.com/sorry/index";
    headers.insert(LOCATION, target.parse().unwrap());
    assert_eq!(redirect_target(&headers).as_deref(), Some(target));
}

#[test]
fn parses_only_delta_seconds_retry_after_values() {
    let seconds = reqwest::header::HeaderValue::from_static("42");
    assert_eq!(
        parse_retry_after(Some(&seconds)),
        Some(std::time::Duration::from_secs(42))
    );
    let date = reqwest::header::HeaderValue::from_static("Wed, 21 Oct 2015 07:28:00 GMT");
    assert_eq!(parse_retry_after(Some(&date)), None);
    assert_eq!(parse_retry_after(None), None);
}

#[test]
fn credential_bearing_transport_messages_are_redacted() {
    let message = redact_transport_error("request to http://user:pass@proxy.example failed");
    assert!(!message.contains("user"));
    assert!(!message.contains("pass"));
    assert!(!message.contains("proxy.example"));
}

fn gzip(content: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(content).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn bodies_are_text_or_gzip_files() {
    assert_eq!(decode_body(b"plain".to_vec(), 5).unwrap(), "plain");
    assert_eq!(decode_body(Vec::new(), 5).unwrap(), "");
    assert_eq!(decode_body(gzip(b"packed"), 6).unwrap(), "packed");
    // A gzip file may have several parts.
    let mut parts = gzip(b"one ");
    parts.extend(gzip(b"two"));
    assert_eq!(decode_body(parts, 100).unwrap(), "one two");
    for invalid in [vec![0xff, 0xfe], gzip(&[0xff, 0xfe])] {
        let error = decode_body(invalid, 100).unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::Parse);
    }
}

#[test]
fn the_unpacked_size_is_bounded() {
    let packed = gzip(&vec![b'a'; 1_000_000]);
    assert!(packed.len() < 10_000);
    assert!(matches!(
        decode_body(packed.clone(), 999_999).unwrap_err(),
        Error::ResponseTooLarge { limit: 999_999 }
    ));
    assert_eq!(
        decode_body(packed.clone(), 1_000_000).unwrap().len(),
        1_000_000
    );
    assert_eq!(decode_body(packed, usize::MAX).unwrap().len(), 1_000_000);
}

#[test]
fn damaged_gzip_files_are_errors() {
    let packed = gzip(b"some content that is long enough to cut");
    let mut wrong_checksum = packed.clone();
    let checksum = packed.len() - 8;
    wrong_checksum[checksum] ^= 0xff;
    for damaged in [packed[..packed.len() - 9].to_vec(), wrong_checksum] {
        let error = decode_body(damaged, 1_000).unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::Parse);
    }
}

/// An error whose message is `text` and whose source is the rest of the chain.
#[derive(Debug)]
struct Link {
    text: &'static str,
    source: Option<Box<Link>>,
}

impl std::fmt::Display for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text)
    }
}

impl StdError for Link {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source.as_deref().map(|source| source as _)
    }
}

fn chain(texts: &[&'static str]) -> Link {
    let (text, rest) = texts.split_first().unwrap();
    Link {
        text,
        source: (!rest.is_empty()).then(|| Box::new(chain(rest))),
    }
}

#[test]
fn an_error_is_described_with_all_its_sources_but_without_repetitions() {
    for (texts, message) in [
        (&["only"][..], "only"),
        (
            &["sending failed", "connect error", "Connection refused"],
            "sending failed: connect error: Connection refused",
        ),
        (&["outer: inner", "inner"], "outer: inner"),
        (&["failed", "failed", "reason"], "failed: reason"),
        (&["failed", "failed: reason"], "failed: reason"),
        (&["one", "two", "one"], "one: two"),
    ] {
        assert_eq!(chain_message(&chain(texts)), message);
    }
}

#[test]
fn credentials_anywhere_in_the_chain_are_redacted() {
    let error = chain(&[
        "sending failed",
        "cannot connect to http://login:secret@proxy.example:8080",
        "refused for login",
    ]);
    let error = Error::Transport {
        message: chain_message(&error),
    };
    for text in [error.to_string(), format!("{error:?}")] {
        for hidden in ["login", "secret", "proxy.example"] {
            assert!(!text.contains(hidden), "{text}");
        }
    }
}

/// A response whose body breaks off with an error.
fn broken_response() -> reqwest::Response {
    let failure = std::io::Error::other(chain(&["connection lost", "reset by peer"]));
    let body = futures_util::stream::iter([Ok("part"), Err(failure)]);
    http::Response::new(reqwest::Body::wrap_stream(body)).into()
}

#[tokio::test]
async fn a_body_that_breaks_off_is_a_transport_error_with_its_reason() {
    let error = read_response(broken_response(), 100).await.unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::Transport);
    let message = error.to_string();
    assert!(
        message.contains("connection lost: reset by peer"),
        "{message}"
    );
}

#[tokio::test]
async fn the_url_is_not_part_of_the_message() {
    let error = broken_response().bytes().await.unwrap_err();
    let url = "https://login:secret@play.google.com/private?token=1";
    let error = transport_error(error.with_url(url.parse().unwrap()));
    // The reason stays, because no credentials are left to redact.
    assert!(error.to_string().contains("reset by peer"));
    for text in [error.to_string(), format!("{error:?}")] {
        for hidden in ["login", "secret", "private", "http"] {
            assert!(!text.contains(hidden), "{text}");
        }
    }
}

fn raw_response(status: u16, encodings: &[&str], body: Vec<u8>) -> reqwest::Response {
    let mut response = http::Response::new(body);
    *response.status_mut() = StatusCode::from_u16(status).unwrap();
    for encoding in encodings {
        let encoding = encoding.parse().unwrap();
        response.headers_mut().append(CONTENT_ENCODING, encoding);
    }
    response.into()
}

#[test]
fn requests_ask_only_for_gzip() {
    let transport = ReqwestTransport::new(&ClientConfig::default()).unwrap();
    let request = transport.request(HttpRequest {
        method: Method::POST,
        path: "/example".into(),
        query: vec![("hl".into(), "en".into())],
        form: Some(vec![("f.req".into(), "[]".into())]),
    });
    let request = request.unwrap().build().unwrap();
    assert_eq!(
        request.url().as_str(),
        "https://play.google.com/example?hl=en"
    );
    let encodings: Vec<_> = request.headers().get_all(ACCEPT_ENCODING).iter().collect();
    assert_eq!(encodings, ["gzip"]);
}

#[tokio::test]
async fn compressed_and_plain_responses_are_read() {
    for (encodings, body) in [
        (&[][..], b"text".to_vec()),
        (&["identity"], b"text".to_vec()),
        (&["gzip"], gzip(b"text")),
        (&["X-GZIP"], gzip(b"text")),
        // Files that are gzip themselves, without and with a compressed transfer.
        (&[], gzip(b"text")),
        (&["gzip"], gzip(&gzip(b"text"))),
    ] {
        let response = read_response(raw_response(200, encodings, body), 100).await;
        assert_eq!(response.unwrap().body, "text", "{encodings:?}");
    }
    let empty = read_response(raw_response(200, &["gzip"], Vec::new()), 100).await;
    assert_eq!(empty.unwrap().body, "");
}

#[tokio::test]
async fn a_damaged_compressed_response_is_a_transport_error() {
    let mut packed = gzip(b"some content that is long enough to cut");
    packed.truncate(packed.len() - 9);
    for damaged in [packed, b"not gzip".to_vec()] {
        let response = read_response(raw_response(200, &["gzip"], damaged), 1_000).await;
        assert_eq!(response.unwrap_err().kind(), crate::ErrorKind::Transport);
    }
}

#[tokio::test]
async fn an_unknown_content_encoding_is_an_error() {
    for encodings in [
        &["br"][..],
        &["gzip, br"],
        &["gzip", "zstd"],
        &["gzip", "gzip"],
    ] {
        let response = read_response(raw_response(200, encodings, gzip(b"text")), 100).await;
        let error = response.unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
        let last = encodings.last().unwrap();
        assert!(error.to_string().contains(last), "{error}");
    }
}

#[tokio::test]
async fn the_limit_applies_to_the_compressed_and_the_unpacked_size() {
    let content = vec![b'a'; 10_000];
    let packed = gzip(&content);
    let packed_twice = gzip(&packed);
    let size = packed.len();
    assert!(size < 1_000);
    for (encodings, body, limit, fits) in [
        (&["gzip"][..], &packed, 10_000, true),
        (&["gzip"], &packed, 9_999, false),
        (&["gzip"], &packed, size - 1, false),
        (&[], &packed, 9_999, false),
        (&["gzip"], &packed_twice, 10_000, true),
        (&["gzip"], &packed_twice, 9_999, false),
    ] {
        let response = read_response(raw_response(200, encodings, body.clone()), limit).await;
        match response {
            Ok(response) => assert!(fits && response.body.len() == content.len()),
            Err(error) => {
                assert!(!fits);
                assert_eq!(error.kind(), crate::ErrorKind::ResponseTooLarge);
            }
        }
    }
}

#[tokio::test]
async fn an_unreadable_body_does_not_hide_a_refusal() {
    for (encodings, body) in [
        (&["br"][..], b"packed".to_vec()),
        (&["gzip"], b"damaged".to_vec()),
        (&[], vec![0xff]),
    ] {
        let response = read_response(raw_response(429, encodings, body), 100).await;
        let error = classify(response.unwrap()).unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::RateLimited);
    }
}
