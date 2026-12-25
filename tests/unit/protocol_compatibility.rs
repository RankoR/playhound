use serde_json::json;

use super::*;
use crate::test_support::fixtures::{app_root, set_path};

fn record(index: usize, field: Value) -> Value {
    let mut record = json!([]);
    set_path(&mut record, &[index], field);
    record
}

#[test]
fn reads_countries_as_codes() {
    let codes = |record| -> Vec<String> {
        let countries = countries(&record);
        countries.iter().map(|code| code.as_str().into()).collect()
    };
    assert_eq!(codes(app_root()), ["de", "us"]);
    let broken = json!([null, null, null, null, [["DEU", "Germany"], null, ["FR"]]]);
    assert_eq!(codes(record(84, broken)), ["fr"]);
    assert_eq!(codes(json!([])), Vec::<String>::new());
}

#[test]
fn reads_api_levels_that_do_not_vary_with_the_device() {
    let root = app_root();
    assert_eq!(api_level(&root, TARGET_SDK), Some(36));
    assert_eq!(api_level(&root, MIN_SDK), Some(24));
    let varies = record(140, json!([[null, []], [[[33]], [null, []]]]));
    assert_eq!(api_level(&varies, TARGET_SDK), Some(33));
    assert_eq!(api_level(&varies, MIN_SDK), None);
}

#[test]
fn tells_watch_faces_apart_from_applications_for_watches() {
    let support = |field| wear_os(&record(93, field));
    assert_eq!(support(json!([null, false])), Some(WearOsSupport::App));
    assert_eq!(support(json!([true, false])), Some(WearOsSupport::App));
    assert_eq!(
        support(json!([null, true, [true]])),
        Some(WearOsSupport::WatchFace)
    );
    assert_eq!(support(Value::Null), None);
}

#[test]
fn reads_the_version_for_computers() {
    let requirement = |name: Option<&str>, value: &str| SystemRequirement {
        name: name.map(Into::into),
        value: value.into(),
    };
    assert_eq!(
        pc_version(&app_root()),
        Some(PcVersion {
            native: true,
            requirements: vec![
                requirement(Some("Memory"), "8 GB"),
                requirement(None, "Example processor"),
            ],
        })
    );
    let android = record(154, json!([[null, []]]));
    assert_eq!(pc_version(&android), Some(PcVersion::default()));
    // The reason why there is none.
    let none = record(154, json!([null, [[], null, 11]]));
    assert_eq!(pc_version(&none), None);
    assert_eq!(pc_version(&json!([])), None);
}
