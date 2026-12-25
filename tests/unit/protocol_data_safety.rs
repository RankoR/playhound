use serde_json::json;

use super::*;
use crate::test_support::fixtures::{data_safety_declaration, set_path};

fn parse(declaration: Value) -> Option<DataSafety> {
    let mut record = json!([]);
    set_path(&mut record, &[160], json!([declaration]));
    data_safety(&record)
}

#[test]
fn reads_shared_and_collected_data_with_security_practices() {
    let safety = parse(data_safety_declaration()).unwrap();
    assert_eq!(
        safety.collected,
        [
            DeclaredData {
                category: DataCategory::Location,
                data_type: DataType::ApproximateLocation,
                purposes: vec![
                    DataPurpose::AppFunctionality,
                    DataPurpose::AdvertisingOrMarketing
                ],
                optional: Some(true),
            },
            DeclaredData {
                category: DataCategory::AppInfoAndPerformance,
                data_type: DataType::Diagnostics,
                purposes: vec![DataPurpose::FraudPreventionSecurityAndCompliance],
                optional: Some(false),
            }
        ]
    );
    assert_eq!(
        safety.shared,
        [DeclaredData {
            category: DataCategory::Location,
            data_type: DataType::ApproximateLocation,
            purposes: vec![DataPurpose::Analytics],
            optional: None,
        }]
    );
    assert_eq!(safety.encrypted_in_transit, Some(true));
    assert_eq!(safety.deletion_on_request, Some(false));
    let urls: Vec<_> = safety.deletion_urls.iter().map(url::Url::as_str).collect();
    assert_eq!(urls, ["https://example.invalid/delete-account"]);
    assert!(!safety.independent_security_review);
}

#[test]
fn an_empty_declaration_differs_from_no_declaration() {
    let safety = parse(json!([false, null, [], [true, false]])).unwrap();
    assert_eq!((safety.shared.len(), safety.collected.len()), (0, 0));
    assert_eq!(safety.encrypted_in_transit, None);
    assert_eq!(safety.deletion_on_request, None);
    assert!(safety.independent_security_review);

    assert_eq!(parse(Value::Null), None);
    assert_eq!(data_safety(&json!([])), None);
    // A system component has a help link in place of a declaration.
    let mut record = json!([]);
    let help = json!([null, [[null, null, "https://example.invalid/help"]]]);
    set_path(&mut record, &[160], help);
    assert_eq!(data_safety(&record), None);
}

#[test]
fn a_question_that_was_not_asked_is_no_answer() {
    let practices = |declaration| {
        let safety = parse(declaration).unwrap();
        (safety.encrypted_in_transit, safety.deletion_on_request)
    };
    // No data at all.
    assert_eq!(
        practices(json!([false, null, [false, false]])),
        (None, None)
    );
    // Data, but no list for the links to the deletion pages.
    assert_eq!(
        practices(json!([true, null, [false, false]])),
        (Some(false), None)
    );
    assert_eq!(
        practices(json!([true, null, [true, false, []]])),
        (Some(true), Some(false))
    );
    assert_eq!(
        practices(json!([false, null, [true, true]])),
        (Some(true), Some(true))
    );
}

#[test]
fn unknown_codes_stay_visible_and_broken_entries_are_skipped() {
    let used = json!([[99], null, null, []]);
    let section = json!([null, [[[3, used], [2, used], ["broken"], null]]]);
    let safety = parse(json!([true, [section, "broken", null]])).unwrap();
    let types: Vec<_> = safety.collected.iter().map(|data| data.data_type).collect();
    assert_eq!(types, [DataType::Unknown, DataType::PurchaseHistory]);
    assert_eq!(safety.collected[0].category, DataCategory::FinancialInfo);
    assert_eq!(safety.collected[0].purposes, [DataPurpose::Unknown]);
    assert_eq!(safety.collected[0].optional, None);
}

#[test]
fn names_are_stable_in_json_and_unknown_names_are_accepted() {
    let safety = parse(data_safety_declaration()).unwrap();
    let mut json = serde_json::to_value(&safety).unwrap();
    assert_eq!(json["collected"][0]["data_type"], "approximate_location");
    assert_eq!(
        json["collected"][1]["purposes"][0],
        "fraud_prevention_security_and_compliance"
    );
    assert_eq!(
        serde_json::from_value::<DataSafety>(json.clone()).unwrap(),
        safety
    );
    json["collected"][0]["data_type"] = json!("something_newer");
    let newer: DataSafety = serde_json::from_value(json).unwrap();
    assert_eq!(newer.collected[0].data_type, DataType::Unknown);
}
