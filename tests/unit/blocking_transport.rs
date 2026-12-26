use std::io::Write;

use reqwest::{Method, StatusCode, header::CONTENT_ENCODING};

use super::*;

#[test]
fn a_body_that_breaks_off_is_a_transport_error_with_its_reason() {
    let failure = std::io::Error::other("connection lost");
    let body = futures_util::stream::iter([Ok("part"), Err(failure)]);
    let response = http::Response::new(reqwest::Body::wrap_stream(body));
    let error = read_response(response.into(), 100).unwrap_err();
    assert_eq!(error.kind(), crate::ErrorKind::Transport);
    let message = error.to_string();
    assert!(message.contains("connection lost"), "{message}");
}

#[test]
fn credentials_in_a_body_error_are_redacted() {
    let failure = std::io::Error::other("lost http://login:secret@proxy.example");
    let error = body_error(failure);
    for text in [error.to_string(), format!("{error:?}")] {
        for hidden in ["login", "secret", "proxy.example"] {
            assert!(!text.contains(hidden), "{text}");
        }
    }
}

fn response(status: u16, encodings: &[&str], body: Vec<u8>) -> reqwest::blocking::Response {
    let mut response = http::Response::new(body);
    *response.status_mut() = StatusCode::from_u16(status).unwrap();
    for encoding in encodings {
        let encoding = encoding.parse().unwrap();
        response.headers_mut().append(CONTENT_ENCODING, encoding);
    }
    response.into()
}

fn gzip(content: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(content).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn requests_ask_only_for_gzip() {
    let transport = Transport::new(&ClientConfig::default()).unwrap();
    let request = transport.request(HttpRequest {
        method: Method::GET,
        path: "/example".into(),
        query: Vec::new(),
        form: None,
    });
    let request = request.unwrap().build().unwrap();
    let encodings: Vec<_> = request.headers().get_all(ACCEPT_ENCODING).iter().collect();
    assert_eq!(encodings, ["gzip"]);
}

#[test]
fn responses_are_unpacked_within_the_limit() {
    use crate::ErrorKind::{ResponseTooLarge, Transport, UnexpectedResponse};

    let packed = gzip(&[b'a'; 10_000]);
    for (encodings, body, limit, error) in [
        (&["gzip"][..], packed.clone(), 10_000, None),
        // A sitemap file, whose transfer is not compressed.
        (&[], packed.clone(), 10_000, None),
        (&["gzip"], packed.clone(), 9_999, Some(ResponseTooLarge)),
        (&["gzip"], packed.clone(), 5, Some(ResponseTooLarge)),
        (&["br"], packed, 10_000, Some(UnexpectedResponse)),
        (&["gzip"], b"damaged".to_vec(), 10_000, Some(Transport)),
    ] {
        match read_response(response(200, encodings, body), limit) {
            Ok(response) => {
                assert_eq!(error, None);
                assert_eq!(response.body.len(), 10_000);
            }
            Err(actual) => assert_eq!(Some(actual.kind()), error),
        }
    }
}
