use serde_json::Value;

use crate::{PermissionGroup, parser};

/// Reads the permissions of an application record in the order of the website.
pub(crate) fn permissions(record: &Value) -> Vec<PermissionGroup> {
    // Known groups, the group for all other permissions, and permissions
    // without a group.
    let known = parser::items(record, &[74, 2, 0]);
    let other = parser::items(record, &[74, 2, 1]);
    let ungrouped = PermissionGroup {
        name: None,
        key: None,
        permissions: descriptions(parser::items(record, &[74, 2, 2])),
    };
    known
        .iter()
        .chain(other)
        .map(|group| PermissionGroup {
            name: parser::nonempty_text(group, &[0]),
            key: parser::nonempty_text(group, &[3, 0]),
            permissions: descriptions(parser::items(group, &[2])),
        })
        .chain([ungrouped])
        .filter(|group| !group.permissions.is_empty())
        .collect()
}

fn descriptions(entries: &[Value]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|entry| parser::nonempty_text(entry, &[1]))
        .collect()
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_permissions.rs"]
mod tests;
