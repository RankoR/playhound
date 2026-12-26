//! Tests for keys, obstacles, and the texts about errors.

use playhound::Error;
use playhound_xtask::live::outcome::{Break, Obstacle, describe, key_part};

#[test]
fn keys_have_only_allowed_characters() {
    assert_eq!(key_part("GAME_ACTION"), "game_action");
    assert_eq!(
        key_part("skipping row, in a format"),
        "skipping-row--in-a-format"
    );
    let key = Break::new("home.phone", "Größe|<x>-->", "", "").key;
    assert_eq!(key, "home.phone.gr--e--x----");
    assert!(
        key.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.-".contains(c))
    );
}

#[test]
fn a_refused_or_lost_connection_is_an_obstacle() {
    let status = |status| Obstacle::behind(&Error::HttpStatus { status });
    assert_eq!(
        Obstacle::behind(&Error::RateLimited { retry_after: None }),
        Some(Obstacle::RateLimited)
    );
    assert_eq!(Obstacle::behind(&Error::Blocked), Some(Obstacle::Blocked));
    assert_eq!(
        Obstacle::behind(&Error::Transport {
            message: String::new()
        }),
        Some(Obstacle::Unreachable)
    );
    assert_eq!(status(500), Some(Obstacle::Refused(500)));
    assert_eq!(status(403), Some(Obstacle::Refused(403)));
    assert_eq!(status(404), None);
    assert_eq!(
        Obstacle::behind(&Error::RpcStatus {
            operation: "list",
            code: 5
        }),
        None
    );
}

#[test]
fn texts_about_errors_leave_out_identities() {
    for error in [
        Error::AppNotFound {
            app_id: "com.example.secret".into(),
        },
        Error::ReviewNotFound {
            review_id: "secret".into(),
        },
        Error::Transport {
            message: "https://example.invalid/?id=secret".into(),
        },
    ] {
        assert!(!describe(&error).contains("secret"));
    }
    assert_eq!(
        describe(&Error::AppNotFound { app_id: "x".into() }),
        "NotFound"
    );
    let error = Error::UnexpectedResponse {
        operation: "list",
        message: "invalid application-list root".into(),
    };
    assert_eq!(
        describe(&error),
        "UnexpectedResponse: unexpected list response: invalid application-list root"
    );
}
