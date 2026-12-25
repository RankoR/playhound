//! Tests for the rules about shares of records.

use playhound_xtask::live::shares::{
    Rule, Test, has_value, judge, present, rule, too_few, too_small_share, values,
};
use serde_json::{Value, json};

fn keys(records: &[Value], rules: &[Rule]) -> String {
    judge("apps", records, 1, rules)
        .into_iter()
        .map(|problem| problem.key)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Makes ten records, of which the first `count` have the field.
fn ten(count: usize) -> Vec<Value> {
    (0..10)
        .map(|index| json!({ "field": (index < count).then_some("text") }))
        .collect()
}

#[test]
fn a_share_at_the_minimum_passes_and_one_below_does_not() {
    let rules = [present("field", 50)];
    assert_eq!(keys(&ten(5), &rules), "");
    assert_eq!(keys(&ten(4), &rules), "apps.field");
}

#[test]
fn a_moved_field_reports_what_was_wanted_and_found() {
    let problem = judge("apps", &ten(0), 1, &[present("field", 50)]).remove(0);
    assert_eq!(problem.expected, "`field` in at least 50 %");
    assert_eq!(problem.found, "0 of 10");
}

#[test]
fn too_few_records_are_one_break_and_skip_the_rules() {
    let problems = judge("apps", &ten(0), 11, &[present("field", 50)]);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].key, "apps.results");
    assert_eq!(problems[0].expected, "at least 11");
    assert_eq!(problems[0].found, "10");
}

#[test]
fn no_records_never_pass() {
    assert!(too_small_share("apps", "x", "x", (0, 0), 1).is_some());
    assert!(too_few("apps", "x", 0, 1).is_some());
    assert!(too_few("apps", "x", 1, 1).is_none());
}

#[test]
fn a_minimum_of_zero_wants_one_record() {
    let rules = [present("field", 0)];
    assert_eq!(keys(&ten(1), &rules), "");
    let problem = judge("apps", &ten(0), 1, &rules).remove(0);
    assert_eq!(problem.key, "apps.field");
    assert_eq!(problem.expected, "`field` in at least one record");
}

#[test]
fn a_text_can_need_a_part() {
    let rules = [rule("mail", Test::Contains("@"), 100)];
    assert_eq!(keys(&[json!({"mail": "a@example.invalid"})], &rules), "");
    for other in [json!("Example App"), json!(5), json!(null)] {
        assert_eq!(keys(&[json!({"mail": other})], &rules), "apps.mail");
    }
}

#[test]
fn values_that_the_library_uses_for_missing_data_do_not_count() {
    for empty in [
        json!(null),
        json!(false),
        json!(0),
        json!(0.0),
        json!(" "),
        json!("unknown"),
        json!([]),
        json!([null, ""]),
        json!({"a": null, "b": false}),
    ] {
        assert!(!has_value(&empty), "{empty}");
    }
    for full in [
        json!(true),
        json!(0.5),
        json!("text"),
        json!([null, "text"]),
        json!({"a": null, "b": 1}),
    ] {
        assert!(has_value(&full), "{full}");
    }
}

#[test]
fn a_path_goes_through_objects_and_lists() {
    let record = json!({"groups": [{"names": [{"text": "a"}]}, {"names": [{"text": "b"}]}, {}]});
    assert_eq!(values(&record, "groups.names.text"), ["a", "b"]);
    assert_eq!(values(&record, "groups.other.text"), Vec::<&Value>::new());
    let records = [record];
    assert_eq!(keys(&records, &[present("groups.names.text", 100)]), "");
    assert_eq!(
        keys(&records, &[present("groups.names.other", 100)]),
        "apps.groups.names.other"
    );
}

#[test]
fn numbers_and_texts_can_be_tested_for_sense() {
    let good = [json!({"score": 4.5, "low": 10, "high": 10, "state": "on"})];
    let bad = [json!({"score": 45, "low": 11, "high": 10, "state": "off"})];
    let absent = [json!({"score": null, "low": 1})];
    let rules = [
        rule("score", Test::Between(1.0, 5.0), 100),
        rule("low", Test::NotAbove("high"), 100),
        rule("state", Test::Is("on"), 100),
    ];
    assert_eq!(keys(&good, &rules), "");
    let all = "apps.score apps.low apps.state";
    assert_eq!(keys(&bad, &rules), all);
    assert_eq!(keys(&absent, &rules), all);
}
