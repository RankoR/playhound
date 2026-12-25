use serde_json::json;

use super::*;
use crate::test_support::fixtures::{permission_groups, set_path};

fn parse(groups: Value) -> Vec<PermissionGroup> {
    let mut record = json!([]);
    set_path(&mut record, &[74, 2], groups);
    permissions(&record)
}

#[test]
fn reads_named_groups_and_permissions_without_a_group() {
    let groups = parse(permission_groups());
    let read: Vec<_> = groups
        .iter()
        .map(|group| {
            let permissions: Vec<_> = group.permissions.iter().map(String::as_str).collect();
            (group.name.as_deref(), group.key.as_deref(), permissions)
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                Some("Location"),
                Some("location_on"),
                vec!["approximate location", "precise location"]
            ),
            (Some("Other"), Some("quiz"), vec!["full network access"]),
            (None, None, vec!["receive data from Internet"]),
        ]
    );
}

#[test]
fn leaves_out_missing_and_unreadable_parts() {
    let other = json!([
        null,
        [["Other", null, [[null, "run at startup"], "broken", [null]]]]
    ]);
    let groups = parse(other);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].key, None);
    assert_eq!(groups[0].permissions, ["run at startup"]);

    assert_eq!(parse(json!([[["Empty", null, []]], "broken"])), []);
    assert_eq!(parse(Value::Null), []);
    assert_eq!(permissions(&json!([])), []);
}
