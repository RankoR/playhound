//! Tests that every field of the public models has a rule or a reason to have
//! none, and that the rules and keys make sense.

use std::collections::BTreeSet;

use playhound::{
    AppDetails, AppEvent, AppOverview, Category, CategoryInfo, Developer, DeviceDetails,
    EditorialStory, HomeRow, Review, ReviewVersion, SitemapEntry,
};
use playhound_xtask::live::{
    outcome::key_part,
    rules::{self, CATEGORIES, PARTLY_CHECKED, UNCHECKED, category_breaks},
    shares::{Rule, judge},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

const URL: &str = "https://example.invalid/x";
const TIME: &str = "2026-01-01T00:00:00Z";

/// Lists the paths of all fields without fields of their own.
fn leaves(value: &Value, path: &str, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                let path = if path.is_empty() {
                    name.clone()
                } else {
                    format!("{path}.{name}")
                };
                leaves(value, &path, found);
            }
        }
        Value::Array(items) if items.iter().any(Value::is_object) => {
            for item in items {
                leaves(item, path, found);
            }
        }
        _ => {
            found.insert(path.to_owned());
        }
    }
}

/// Reads a record that has a value for every nested structure and compares the
/// fields that the model writes with the rules.
///
/// A new field of a model appears in the output with its default, so it fails
/// here until it gets a rule or a reason.
fn assert_complete<T: DeserializeOwned + Serialize>(kind: &str, record: Value, rules: &[&[Rule]]) {
    let model: T = serde_json::from_value(record).unwrap();
    let mut fields = BTreeSet::new();
    leaves(&serde_json::to_value(model).unwrap(), "", &mut fields);

    let with_rule = rules
        .iter()
        .flat_map(|rules| rules.iter().map(|rule| rule.path.to_owned()))
        .collect::<BTreeSet<_>>();
    for (_, path, _) in PARTLY_CHECKED.iter().filter(|(of, _, _)| *of == kind) {
        assert!(with_rule.contains(*path), "no rule for {path} of {kind}");
    }
    let excused = UNCHECKED
        .iter()
        .filter(|(of, _, _)| *of == kind)
        .map(|(_, path, _)| (*path).to_owned())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        with_rule.intersection(&excused).next(),
        None,
        "both in {kind}"
    );
    let known = with_rule.union(&excused).cloned().collect::<BTreeSet<_>>();
    assert_eq!(fields, known, "fields and rules of {kind} differ");
}

fn money() -> Value {
    json!({"micros": 1, "currency": "USD", "formatted": "$1"})
}

fn card() -> Value {
    json!({
        "app_id": "com.example.app",
        "title": "Example App",
        "store_url": URL,
        "price": money(),
        "sale": {"original_price": money(), "discount_percent": 10, "ends": TIME}
    })
}

#[test]
fn every_field_of_the_details_has_a_rule_or_a_reason() {
    let declared = json!([{
        "category": "location", "data_type": "photos", "purposes": ["analytics"], "optional": true
    }]);
    let mut record = card();
    let more = json!({
        "comments": [],
        "histogram": {
            "one_star": 1, "two_star": 1, "three_star": 1, "four_star": 1, "five_star": 1
        },
        "description_translation": {},
        "data_safety": {
            "shared": declared, "collected": declared, "deletion_urls": [],
            "independent_security_review": false
        },
        "permissions": [{"permissions": []}],
        "signing_certificates": [{"sha1": "a", "sha256": "b"}],
        "wear_os": "app",
        "pc_version": {"native": true, "requirements": [{"value": "x"}]},
        "chart_rank": {"rank": 1, "chart": "x"},
        "tags": [{"name": "x"}],
        "children": {
            "ages": "x", "age_ranges": [], "teacher_approved": true,
            "teacher_notes": [{"title": "x", "points": []}]
        },
        "developer_legal": {"name": "x"}
    });
    record
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    assert_complete::<AppDetails>(
        "details",
        record,
        &[
            rules::DETAILS,
            rules::PAID_DETAILS,
            rules::GAME_DETAILS,
            rules::SALES,
            rules::KIDS,
            rules::TRANSLATED,
            rules::PRE_REGISTRATION,
            rules::WATCH_FACES,
            rules::PC_GAMES,
        ],
    );
}

#[test]
fn every_field_of_the_other_records_has_a_rule_or_a_reason() {
    assert_complete::<AppOverview>(
        "card",
        card(),
        &[
            rules::CARDS,
            rules::CHART_CARDS,
            rules::PAID_CARDS,
            rules::SALES,
        ],
    );
    let answers = json!([{"question": "x", "answer": "yes"}]);
    assert_complete::<Review>(
        "review",
        json!({
            "id": "x", "user_name": "x", "score": 1, "answers": answers,
            "developer_reply": {"text": "x"}
        }),
        &[rules::REVIEWS],
    );
    assert_complete::<ReviewVersion>(
        "review version",
        json!({"score": 1, "answers": answers}),
        &[rules::REVIEW_VERSIONS],
    );
    assert_complete::<Developer>(
        "developer",
        json!({"developer_id": "1", "name": "x", "store_url": URL}),
        &[rules::DEVELOPERS],
    );
    assert_complete::<AppEvent>(
        "event",
        json!({"id": "x", "url": URL, "title": "x"}),
        &[rules::EVENTS],
    );
    assert_complete::<EditorialStory>(
        "story",
        json!({"id": "x", "url": URL, "title": "x"}),
        &[rules::STORIES],
    );
    assert_complete::<SitemapEntry>(
        "sitemap",
        json!({"url": URL, "kind": "application"}),
        &[rules::SITEMAP],
    );
    assert_complete::<DeviceDetails>(
        "device",
        json!({
            "device": "phone", "screenshot_urls": [],
            "histogram": {
                "one_star": 1, "two_star": 1, "three_star": 1, "four_star": 1, "five_star": 1
            },
            "integrations": [{"kind": "widgets", "name": "x"}]
        }),
        &[rules::DEVICES],
    );
}

#[test]
fn every_field_of_a_home_row_has_a_rule() {
    let row: HomeRow = serde_json::from_value(json!({"title": "x"})).unwrap();
    let row = serde_json::to_value(row).unwrap();
    let fields = row.as_object().unwrap().keys().map(String::as_str);
    let ruled = rules::HOME_ROWS
        .iter()
        // The cards of a row have rules of their own.
        .map(|rule| rule.path.split('.').next().unwrap());
    assert_eq!(
        fields.collect::<BTreeSet<_>>(),
        ruled.collect::<BTreeSet<_>>()
    );
}

#[test]
fn every_field_of_a_category_is_known() {
    let info = serde_json::to_value(&menu()[0]).unwrap();
    let fields = info.as_object().unwrap().keys().map(String::as_str);
    // `category_breaks` reads the first two. A category without a name is skipped
    // with a warning.
    assert_eq!(
        fields.collect::<BTreeSet<_>>(),
        BTreeSet::from(["category", "parent", "name"])
    );
}

#[test]
fn keys_of_fields_and_promotions_need_no_replacement() {
    let promotions = rules::PROMOTIONS.iter().map(ToString::to_string);
    let paths = rules::DETAILS.iter().map(|rule| rule.path.to_owned());
    for name in paths.chain(promotions) {
        assert_eq!(key_part(&name), name.to_lowercase());
    }
}

fn menu() -> Vec<CategoryInfo> {
    CATEGORIES
        .iter()
        .map(|category| {
            let parent = category.as_str().starts_with("GAME_").then_some("GAME");
            serde_json::from_value(json!({"category": category, "name": "x", "parent": parent}))
                .unwrap()
        })
        .collect()
}

#[test]
fn a_category_that_left_the_menu_is_a_break() {
    assert_eq!(category_breaks("categories", &menu()), Vec::new());
    let mut listed = menu();
    listed.retain(|info| info.category != Category::Beauty);
    let breaks = category_breaks("categories", &listed);
    assert_eq!(breaks.len(), 1);
    assert_eq!(breaks[0].key, "categories.beauty");
}

#[test]
fn games_without_their_parent_are_a_break() {
    let mut listed = menu();
    for info in &mut listed {
        info.parent = None;
    }
    assert_eq!(
        category_breaks("categories", &listed)[0].key,
        "categories.parent"
    );
}

#[test]
fn new_categories_are_no_break() {
    let mut listed = menu();
    let new = json!({"category": "FUTURE_CATEGORY", "name": "x", "parent": null});
    listed.push(serde_json::from_value(new).unwrap());
    assert_eq!(category_breaks("categories", &listed), Vec::new());
}

fn is_broken(rules: &[Rule], records: &[Value], path: &str) -> bool {
    let breaks = judge("apps", records, 1, rules);
    breaks.iter().any(|b| b.key == format!("apps.{path}"))
}

#[test]
fn another_text_in_the_place_of_an_address_is_a_break() {
    let good = [json!({
        "developer_email": "a@example.invalid", "developer_legal": {"email": "a@example.invalid"},
        "developer_url": "https://example.invalid/store/apps/developer?id=x", "target_sdk": 35
    })];
    let bad = [json!({
        "developer_email": "Example App", "developer_legal": {"email": "Example App"},
        "developer_url": URL, "target_sdk": 20_260_101
    })];
    for path in [
        "developer_email",
        "developer_legal.email",
        "developer_url",
        "target_sdk",
    ] {
        assert!(!is_broken(rules::DETAILS, &good, path), "{path}");
        assert!(is_broken(rules::DETAILS, &bad, path), "{path}");
    }
}

#[test]
fn one_integration_is_enough_and_none_is_a_break() {
    let regular = vec![json!({"integrations": []}); 400];
    let mut one = regular.clone();
    one[0] = json!({"integrations": [{"kind": "widgets", "name": "x"}]});
    for path in ["integrations.kind", "integrations.name"] {
        assert!(!is_broken(rules::DEVICES, &one, path), "{path}");
        assert!(is_broken(rules::DEVICES, &regular, path), "{path}");
    }
}
