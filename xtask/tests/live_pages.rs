//! Tests for the comparison of the details page with the details call.

use playhound_xtask::live::pages::compare;
use serde_json::{Value, json};

fn keys(pairs: &[(Value, Value)]) -> String {
    compare("app_page", pairs)
        .into_iter()
        .map(|problem| problem.key)
        .collect::<Vec<_>>()
        .join(" ")
}

fn pair(call: &Value, page: &Value, count: usize) -> Vec<(Value, Value)> {
    vec![(call.clone(), page.clone()); count]
}

#[test]
fn equal_records_pass() {
    let record = json!({"title": "Example App", "price": {"micros": 1, "currency": "USD"}});
    assert_eq!(keys(&pair(&record, &record, 3)), "");
}

#[test]
fn a_field_that_the_page_lost_or_changed_is_a_break() {
    let call = json!({"title": "Example App", "price": {"micros": 1, "currency": "USD"}});
    let page = json!({"title": "Other", "price": null});
    assert_eq!(
        keys(&pair(&call, &page, 3)),
        "app_page.price.currency app_page.price.micros app_page.title"
    );
}

#[test]
fn a_field_that_only_the_page_has_is_a_break() {
    let call = json!({"version": null});
    let page = json!({"version": "1.0"});
    assert_eq!(keys(&pair(&call, &page, 2)), "app_page.version");
}

#[test]
fn the_majority_of_the_applications_with_the_field_decides() {
    let call = json!({"version": "1.0"});
    let same = pair(&call, &call, 2);
    let other = |count| pair(&call, &json!({"version": "2.0"}), count);
    let without = pair(&json!({"version": null}), &json!({}), 5);
    assert_eq!(
        keys(&[same.clone(), other(2), without.clone()].concat()),
        ""
    );
    assert_eq!(
        keys(&[same, other(3), without].concat()),
        "app_page.version"
    );
}

#[test]
fn one_application_with_a_field_proves_nothing() {
    let call = json!({"version": "1.0"});
    assert_eq!(keys(&pair(&call, &json!({}), 1)), "");
}

#[test]
fn counters_may_differ_but_must_be_there() {
    let call = json!({"ratings": 100, "histogram": {"one_star": 5}});
    let later = json!({"ratings": 101, "histogram": {"one_star": 6}});
    let without = json!({"ratings": null, "histogram": null});
    assert_eq!(keys(&pair(&call, &later, 2)), "");
    assert_eq!(
        keys(&pair(&call, &without, 2)),
        "app_page.histogram.one_star app_page.ratings"
    );
}

#[test]
fn fields_that_the_page_never_has_do_not_count() {
    let call = json!({
        "countries": ["us"],
        "data_safety": {"collected": [{"category": "location"}]},
        "from_web_page": false,
        "children": {"ages": "Ages up to 5", "teacher_notes": [{"title": "Fun"}]}
    });
    let page = json!({"from_web_page": true, "children": {"ages": "Ages up to 5"}});
    assert_eq!(keys(&pair(&call, &page, 3)), "");
}
