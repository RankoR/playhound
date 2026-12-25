//! Black-box tests for the fixture sanitizer.

use playhound_xtask::{FixtureKind, sanitize};

#[test]
fn replaces_identity_and_media_fields() {
    let input = serde_json::json!({
        "app_id": "org.real.application",
        "title": "Real title",
        "developer": "Real developer",
        "icon_url": "https://real-images.example/image.png",
        "store_url": "https://play.google.com/store/apps/details?id=org.real.application"
    });
    let output = sanitize(FixtureKind::App, input).unwrap();
    assert_eq!(output["app_id"], "com.example.app");
    assert_eq!(output["title"], "Example App");
    assert_eq!(output["icon_url"], "https://example.invalid/image.png");
    assert!(
        output["store_url"]
            .as_str()
            .unwrap()
            .contains("com.example.app")
    );
}

#[test]
fn replaces_both_texts_of_a_translated_description() {
    let input = serde_json::json!({
        "description": "Real App by Real Developer",
        "description_html": "Real App by <b>Real Developer</b>",
        "description_translation": {
            "source_language": "German (Germany)",
            "target_language": "English (United States)",
            "original_description": "Echte App von Echter Entwickler",
            "original_description_html": "Echte App von <b>Echter Entwickler</b>"
        }
    });
    let output = sanitize(FixtureKind::App, input).unwrap();
    let translation = &output["description_translation"];
    assert_eq!(translation["original_description"], output["description"]);
    assert_eq!(
        translation["original_description_html"],
        output["description_html"]
    );
    assert_eq!(output["description"], "Example application description.");
    assert_eq!(translation["source_language"], "German (Germany)");
}

#[test]
fn replaces_the_contact_and_legal_data_of_a_developer() {
    let input = serde_json::json!({
        "developer_email": "real@company.example",
        "developer_phone": "+19999999999",
        "developer_legal": {
            "name": "Real Company Ltd",
            "email": "legal@company.example",
            "address": "1 Real Street",
            "phone": "+18888888888"
        }
    });
    let output = sanitize(FixtureKind::App, input).unwrap();
    assert_eq!(
        output,
        serde_json::json!({
            "developer_email": "developer@example.invalid",
            "developer_phone": "+10000000000",
            "developer_legal": {
                "name": "Example Developer",
                "email": "developer@example.invalid",
                "address": "Example address",
                "phone": "+10000000000"
            }
        })
    );
}

#[test]
fn replaces_the_identity_of_an_event_or_story() {
    let input = serde_json::json!({
        "id": "4000000000000000001",
        "url": "https://play.google.com/store/apps/eventdetails/4000000000000000001",
        "kind": "offer",
        "title": "Real App sale",
        "description": "Save in Real App",
        "subtitle": "Discover Real App"
    });
    let output = sanitize(FixtureKind::App, input).unwrap();
    assert_eq!(
        output,
        serde_json::json!({
            "id": "example-id",
            "url": "https://example.invalid/resource",
            "kind": "offer",
            "title": "Example App",
            "description": "Example application description.",
            "subtitle": "Example subtitle."
        })
    );
}

#[test]
fn replaces_bare_suggestions() {
    let output = sanitize(
        FixtureKind::Suggestions,
        serde_json::json!(["real product", "real company"]),
    )
    .unwrap();
    assert_eq!(
        output,
        serde_json::json!(["example suggestion", "example suggestion"])
    );
}

#[test]
fn replaces_review_identity_text_and_version_metadata() {
    let input = serde_json::json!({
        "id": "real-review-id",
        "user_name": "Real User",
        "title": "Real review title",
        "text": "Real review body",
        "app_version": "99.0.123",
        "date": "2026-07-18T12:00:00Z",
        "developer_reply": {"author_name": "Real Developer"}
    });
    let output = sanitize(FixtureKind::Reviews, input).unwrap();
    assert_eq!(
        output["developer_reply"]["author_name"],
        "Example Developer"
    );
    assert_eq!(output["id"], "example-review-id");
    assert_eq!(output["user_name"], "Example User");
    assert_eq!(output["title"], "Example Review");
    assert_eq!(output["text"], "Example review text.");
    assert_eq!(output["app_version"], "1.2.3");
    assert_eq!(output["date"], "2026-01-02T03:04:05Z");
}

#[test]
fn replaces_the_identity_in_a_developer_profile() {
    let input = serde_json::json!({
        "developer_id": "987654321",
        "name": "Real Developer",
        "store_url": "https://play.google.com/store/apps/dev?id=987654321",
        "website": "https://real-developer.example/",
        "description": "Apps by Real Developer",
        "icon_url": "https://real-images.example/icon.png"
    });
    let output = sanitize(FixtureKind::App, input).unwrap();
    assert_eq!(output["developer_id"], "1000000000000000001");
    assert_eq!(output["name"], "Example Developer");
    assert_eq!(
        output["store_url"],
        "https://play.google.com/store/apps/dev?id=1000000000000000001"
    );
    assert_eq!(output["website"], "https://example.invalid/resource");
    assert_eq!(output["description"], "Example application description.");
    assert_eq!(output["icon_url"], "https://example.invalid/image.png");
}
