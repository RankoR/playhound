//! Tests for the collection of library warnings.

use playhound::Error;
use playhound_xtask::live::warnings::{Seen, Warnings};
use tracing_subscriber::layer::SubscriberExt;

const TARGET: &str = "playhound::operation";
const ONE_PAGE: &str = "falling back to the details page";
const ALL_PAGES: &str = "falling back to the details pages";

fn collect(emit: impl FnOnce()) -> Seen {
    let warnings = Warnings::default();
    let subscriber = tracing_subscriber::registry().with(warnings.clone());
    tracing::subscriber::with_default(subscriber, emit);
    let seen = warnings.take();
    assert_eq!(warnings.take().breaks("home"), []);
    seen
}

/// Warnings with the same message, as the library logs them.
fn warned(message: &str, error: &Error, count: usize) -> Seen {
    collect(|| {
        for _ in 0..count {
            tracing::warn!(target: TARGET, operation = "call", %error, id = "secret", "{message}");
        }
    })
}

fn gone() -> Error {
    Error::RpcStatus {
        operation: "secret",
        code: 5,
    }
}

fn keys(seen: &Seen, check: &str) -> String {
    let breaks = seen.breaks(check).into_iter().map(|problem| problem.key);
    breaks.collect::<Vec<_>>().join(" ")
}

#[test]
fn a_warning_becomes_a_break_without_its_other_fields() {
    let seen = warned("skipping unreadable event", &gone(), 3);
    let breaks = seen.breaks("events");
    assert_eq!(breaks.len(), 1);
    assert_eq!(breaks[0].key, "events.skipping-unreadable-event");
    assert_eq!(breaks[0].found, "3 × call: skipping unreadable event");
    assert!(!format!("{breaks:?}").contains("secret"));
}

#[test]
fn a_few_warnings_about_single_records_are_normal() {
    for message in ["skipping unknown cluster", "leaving the version"] {
        assert_eq!(keys(&warned(message, &gone(), 2), "similar"), "");
        assert_ne!(keys(&warned(message, &gone(), 3), "similar"), "");
    }
    // These come once for an answer, however many of its records are bad.
    for message in [
        "skipping stories without required fields",
        "skipping events without a readable link",
        "skipping featured search result without required identity",
    ] {
        assert_ne!(keys(&warned(message, &gone(), 1), "search"), "");
    }
    // Each message counts on its own.
    let seen = collect(|| {
        for message in ["skipping a", "skipping a", "skipping b", "skipping b"] {
            tracing::warn!(target: TARGET, operation = "home", "{message}");
        }
    });
    assert_eq!(keys(&seen, "home"), "");
}

#[test]
fn an_application_that_is_left_out_of_several_lists_counts_once() {
    let skipped = |app_ids: &[Option<&str>]| {
        let seen = collect(|| {
            for app_id in app_ids {
                tracing::warn!(target: TARGET, operation = "list", app_id, "skipping card");
            }
        });
        assert!(!format!("{:?}", seen.breaks("list")).contains("com.example"));
        keys(&seen, "list")
    };
    let [a, b, c] = ["com.example.a", "com.example.b", "com.example.c"].map(Some);
    assert_eq!(skipped(&[a, a, a, b, b]), "");
    assert_eq!(skipped(&[a, b, c]), "list.skipping-card");
    // Nobody knows whether these are the same.
    assert_eq!(skipped(&[None, None, None]), "list.skipping-card");
}

#[test]
fn one_warning_about_a_whole_answer_is_a_break() {
    let seen = warned("stopping after repeated continuation token", &gone(), 1);
    assert_eq!(
        keys(&seen, "home"),
        "home.stopping-after-repeated-continuation-token"
    );
    let seen = warned("falling back to the search page", &gone(), 1);
    assert_eq!(keys(&seen, "search"), "search.fallback");
}

#[test]
fn only_checks_that_judge_the_share_ignore_a_details_page() {
    for message in [ONE_PAGE, ALL_PAGES] {
        let seen = warned(message, &gone(), 1);
        assert_eq!(keys(&seen, "apps"), "");
        assert_eq!(keys(&seen, "apps_kids"), "");
        assert_eq!(keys(&seen, "app"), "app.fallback");
        assert_eq!(keys(&seen, "app_page"), "app_page.fallback");
    }
}

#[test]
fn a_refused_call_is_certain_and_a_refused_client_is_not() {
    let is_broken = |message: &str, error: &Error| {
        let call = warned(message, error, 1).broken_call("search");
        call.map(|problem| problem.key).as_deref() == Some("search.fallback")
    };
    let fallback = "falling back to the search page";
    assert!(is_broken(fallback, &gone()));
    assert!(is_broken(fallback, &Error::HttpStatus { status: 404 }));
    for status in [403, 500, 503] {
        assert!(!is_broken(fallback, &Error::HttpStatus { status }));
    }
    assert!(!is_broken("skipping something", &gone()));
}

#[test]
fn a_few_refused_applications_do_not_break_the_details_call() {
    let is_broken = |message: &str, count: usize, check: &str| {
        let call = warned(message, &gone(), count).broken_call(check);
        call.is_some()
    };
    assert!(!is_broken(ONE_PAGE, 5, "apps"));
    assert!(is_broken(ONE_PAGE, 6, "apps"));
    assert!(is_broken(ALL_PAGES, 1, "apps"));
    assert!(is_broken(ONE_PAGE, 1, "app"));
}

#[test]
fn retries_lower_levels_and_other_crates_do_not_count() {
    let seen = collect(|| {
        tracing::warn!(target: "playhound::client", attempt = 1, "retrying request");
        tracing::info!(target: TARGET, operation = "home", "some news");
        tracing::warn!(target: "other", operation = "home", "some warning");
    });
    assert_eq!(keys(&seen, "home"), "");
}
