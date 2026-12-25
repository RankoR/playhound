use serde_json::Value;

use crate::{DataCategory, DataPurpose, DataSafety, DataType, DeclaredData, parser};

/// Reads the data-safety declaration of an application record.
///
/// Returns `None` when the developer has not declared anything.
pub(crate) fn data_safety(record: &Value) -> Option<DataSafety> {
    let declaration = parser::at(record, &[160, 0]).filter(|value| !value.is_null())?;
    let practices = parser::at(declaration, &[2]).unwrap_or(&Value::Null);
    let link_list = parser::at(practices, &[2]).filter(|links| links.is_array());
    // Google also sends `false` where the developer was not asked: about both
    // practices when the application handles no data, and about the deletion when
    // the list for its links is missing.
    let declares_data = parser::boolean(declaration, &[0]) != Some(false);
    let practice =
        |index, asked: bool| parser::boolean(practices, &[index]).filter(|answer| *answer || asked);
    let mut safety = DataSafety {
        encrypted_in_transit: practice(0, declares_data),
        deletion_on_request: practice(1, declares_data && link_list.is_some()),
        // Two links and two flags. An unused link is an empty string.
        deletion_urls: parser::items(practices, &[2])
            .iter()
            .filter_map(|link| parser::url(link, &[2]))
            .collect(),
        independent_security_review: parser::boolean(declaration, &[3, 0]) == Some(true),
        ..DataSafety::default()
    };
    // Every section fills one field, and the number of that field is the category.
    for section in parser::items(declaration, &[1]) {
        for (category, content) in parser::fields(section) {
            for entry in parser::items(content, &[0]) {
                add_entry(&mut safety, category, entry);
            }
        }
    }
    Some(safety)
}

fn add_entry(safety: &mut DataSafety, category: u64, entry: &Value) {
    let Some(code) = parser::unsigned(entry, &[0]) else {
        return;
    };
    let is_set = |index| parser::at(entry, &[1, index]).is_some_and(|value| !value.is_null());
    let data = DeclaredData {
        category: DataCategory::from_code(category),
        data_type: DataType::from_code((category, code)),
        purposes: parser::items(entry, &[1, 0])
            .iter()
            .filter_map(Value::as_u64)
            .map(DataPurpose::from_code)
            .collect(),
        optional: None,
    };
    if is_set(5) {
        safety.shared.push(data.clone());
    }
    if is_set(3) {
        safety.collected.push(DeclaredData {
            optional: match parser::unsigned(entry, &[1, 3, 3]) {
                Some(1) => Some(true),
                Some(2) => Some(false),
                _ => None,
            },
            ..data
        });
    }
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_data_safety.rs"]
mod tests;
