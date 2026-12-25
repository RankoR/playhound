use serde_json::Value;

use super::common::storefront_url;
use crate::{AgeRange, ChartRank, ChildrenAudience, Tag, TeacherNote, parser};

/// Reads the position in a chart. Google sends it as text such as `#2`, with
/// the same digits in every language.
pub(crate) fn chart_rank(record: &Value) -> Option<ChartRank> {
    Some(ChartRank {
        rank: parser::unsigned(record, &[58, 2])?.try_into().ok()?,
        chart: parser::nonempty_text(record, &[58, 0])?,
    })
}

/// Reads the tags in the order of the website.
pub(crate) fn tags(record: &Value) -> Vec<Tag> {
    parser::at(record, &[118])
        .map_or_else(Vec::new, labelled)
        .into_iter()
        .filter_map(|tag| {
            Some(Tag {
                id: parser::nonempty_text(tag, &[3]),
                name: parser::nonempty_text(tag, &[0])?,
                category: parser::text(tag, &[2]).and_then(|id| id.parse().ok()),
                store_url: parser::text(tag, &[1, 4, 2]).and_then(|link| storefront_url(&link)),
            })
        })
        .collect()
}

/// Reads the audience of children. The field is there for most applications,
/// but it names ages only for those with such an audience.
pub(crate) fn children(record: &Value) -> Option<ChildrenAudience> {
    Some(ChildrenAudience {
        ages: parser::nonempty_text(record, &[111, 2])?,
        age_ranges: parser::items(record, &[111, 7])
            .iter()
            .filter_map(|range| AgeRange::from_wire(parser::unsigned(range, &[0])?))
            .collect(),
        // 1 and 2 are two forms of the badge. The other codes, 3 and 4, only
        // name the ages.
        teacher_approved: matches!(parser::unsigned(record, &[111, 0]), Some(1 | 2)),
        teacher_notes: teacher_notes(record),
    })
}

fn teacher_notes(record: &Value) -> Vec<TeacherNote> {
    let Some(notes) = parser::at(record, &[116]) else {
        return Vec::new();
    };
    parser::fields(notes)
        .into_iter()
        // The first heading repeats the ages.
        .filter(|(number, _)| *number != 1)
        .flat_map(|(_, note)| labelled(note))
        .filter_map(|note| {
            Some(TeacherNote {
                title: parser::nonempty_text(note, &[0])?,
                points: parser::items(note, &[1])
                    .iter()
                    .filter_map(|point| parser::nonempty_text(point, &[]))
                    .collect(),
            })
        })
        .collect()
}

/// Finds the entries of a list whose nesting varies. An entry starts with its
/// name and a list, which can be missing.
fn labelled(value: &Value) -> Vec<&Value> {
    let Some(children) = value.as_array() else {
        return Vec::new();
    };
    if let [Value::String(_), Value::Array(_) | Value::Null, ..] = children.as_slice() {
        return vec![value];
    }
    children.iter().flat_map(labelled).collect()
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_labels.rs"]
mod tests;
