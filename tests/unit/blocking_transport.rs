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
