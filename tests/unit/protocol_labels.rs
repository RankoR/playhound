use serde_json::json;

use super::*;
use crate::{
    Category,
    test_support::fixtures::{app_root, set_path},
};

fn record(index: usize, field: Value) -> Value {
    let mut record = json!([]);
    set_path(&mut record, &[index], field);
    record
}

#[test]
fn reads_the_position_in_a_chart() {
    let rank = chart_rank(&app_root()).unwrap();
    assert_eq!(rank.rank, 12);
    assert_eq!(rank.chart, "top free tools");
    for unranked in [
        Value::Null,
        json!([]),
        json!(["top free tools", []]),
        json!(["top free tools", [], "#"]),
        json!([null, [], "#1"]),
    ] {
        assert_eq!(chart_rank(&record(58, unranked)), None);
    }
}

#[test]
fn reads_tags_from_lists_of_any_depth() {
    let tags = tags(&app_root());
    assert_eq!(tags.len(), 2);
    assert_eq!(tags[0].name, "Puzzle");
    assert_eq!(tags[0].id.as_deref(), Some("/m/example1"));
    assert_eq!(tags[0].category, Some(Category::GamePuzzle));
    assert_eq!(tags[1].name, "Match 3");
    assert_eq!(tags[1].category, None);
    assert_eq!(
        tags[1].store_url.as_ref().unwrap().as_str(),
        "https://play.google.com/store/search?q=Match+3+games&c=apps"
    );
}

#[test]
fn leaves_out_missing_parts_of_tags() {
    let sparse = json!([[
        ["Puzzle", []],
        ["Match 3", null],
        ["", []],
        "broken",
        [null, []]
    ]]);
    let read = tags(&record(118, sparse));
    assert_eq!(read.len(), 2);
    for tag in read {
        assert_eq!((tag.id, tag.category, tag.store_url), (None, None, None));
    }
    assert_eq!(tags(&record(118, json!([]))), []);
    assert_eq!(tags(&json!([])), []);
}

#[test]
fn reads_the_approval_by_teachers() {
    let children = children(&app_root()).unwrap();
    assert_eq!(children.ages, "Ages 6-12");
    assert_eq!(
        children.age_ranges,
        [AgeRange::SixToEight, AgeRange::NineAndUp]
    );
    assert!(children.teacher_approved);
    let notes: Vec<_> = children
        .teacher_notes
        .iter()
        .map(|note| (note.title.as_str(), note.points.join("|")))
        .collect();
    assert_eq!(
        notes,
        [
            ("Learning", "Numbers|Letters".to_owned()),
            ("Content may vary", "Made by users".to_owned()),
        ]
    );
}

#[test]
fn reads_notes_that_are_folded_into_an_object() {
    let mut root = app_root();
    let folded = json!([["Appropriate for", ["Ages 6-12"]], { "3": ["Learning", ["Numbers"]] }]);
    set_path(&mut root, &[116], folded);
    let notes = children(&root).unwrap().teacher_notes;
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].title, "Learning");
}

#[test]
fn an_audience_of_children_does_not_need_an_approval() {
    let label = "Ages up to 5";
    for code in [3, 4] {
        let ranges = json!([[2, []], [99, []]]);
        let audience = json!([code, "Up to 5", label, label, null, null, 1, ranges]);
        let audience = children(&record(111, audience)).unwrap();
        assert_eq!(audience.ages, label);
        assert_eq!(audience.age_ranges, [AgeRange::FiveAndUnder]);
        assert!(!audience.teacher_approved);
        assert_eq!(audience.teacher_notes, []);
    }

    let adults = json!([3, null, null, null, null, null, 1]);
    assert_eq!(children(&record(111, adults)), None);
    assert_eq!(children(&json!([])), None);
}

#[test]
fn age_ranges_have_the_same_numbers_in_requests_and_answers() {
    for range in [
        AgeRange::FiveAndUnder,
        AgeRange::SixToEight,
        AgeRange::NineAndUp,
    ] {
        assert_eq!(AgeRange::from_wire(range.wire_value().into()), Some(range));
    }
}
