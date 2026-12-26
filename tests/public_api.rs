//! Black-box checks for the public API surface.

use std::time::Duration;

use playhound::{AppDetails, AppId, ErrorKind, Locale, Money, Proxy};

#[test]
fn validates_public_value_types() {
    assert_eq!(AppId::new("").unwrap_err().kind(), ErrorKind::InvalidInput);
    assert_eq!(Locale::new("EN", "US").unwrap().language.as_str(), "en");
    assert!(Locale::new("en", "usa").is_err());
    let units = Money::new(1_990_000, Some("USD".into()), None).as_major_units();
    assert!((units - 1.99).abs() < f64::EPSILON);
}

#[test]
fn a_request_interval_has_limits() {
    let builder = playhound::Client::builder();
    assert!(
        builder
            .clone()
            .request_interval(Duration::from_secs(10))
            .build()
            .is_ok()
    );
    for interval in [Duration::ZERO, Duration::MAX] {
        let builder = builder.clone().request_interval(interval);
        let error = builder.build().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Configuration);
    }
}

#[test]
fn stored_details_keep_known_certificates_and_read_an_empty_list_as_unknown() {
    let known = serde_json::json!([{"sha1": "aa", "sha256": "bb"}]);
    for (stored, count) in [(serde_json::json!([]), None), (known, Some(1))] {
        let mut app: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/live/app.json")).unwrap();
        app["signing_certificates"] = stored;
        let app: AppDetails = serde_json::from_value(app).unwrap();
        assert_eq!(app.signing_certificates.map(|list| list.len()), count);
    }
}

#[test]
fn proxy_debug_redacts_credentials() {
    let proxy = Proxy::all("http://user:password@proxy.example:8080").unwrap();
    let rendered = format!("{proxy:?}");
    assert!(!rendered.contains("user"));
    assert!(!rendered.contains("password"));
    assert!(rendered.contains("***"));
}
