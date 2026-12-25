use serde_json::Value;

use crate::{Country, PcVersion, SystemRequirement, WearOsSupport, parser};

/// Reads the countries where an application is offered.
pub(crate) fn countries(record: &Value) -> Vec<Country> {
    parser::items(record, &[84, 4])
        .iter()
        .filter_map(|country| Country::new(parser::text(country, &[0])?).ok())
        .collect()
}

/// Reads the target or the minimum API level: [`TARGET_SDK`] or [`MIN_SDK`].
pub(crate) fn api_level(record: &Value, path: &[usize]) -> Option<u32> {
    parser::unsigned(record, path)?.try_into().ok()
}

pub(crate) const TARGET_SDK: &[usize] = &[140, 1, 0, 0, 0];
pub(crate) const MIN_SDK: &[usize] = &[140, 1, 1, 0, 0, 0];

pub(crate) fn wear_os(record: &Value) -> Option<WearOsSupport> {
    let support = parser::at(record, &[93]).filter(|support| support.is_array())?;
    Some(if parser::boolean(support, &[1]) == Some(true) {
        WearOsSupport::WatchFace
    } else {
        WearOsSupport::App
    })
}

/// Reads the version for computers. The field is there for every application;
/// its first place is set when Google offers a version.
pub(crate) fn pc_version(record: &Value) -> Option<PcVersion> {
    let version = parser::at(record, &[154, 0]).filter(|version| version.is_array())?;
    Some(PcVersion {
        native: parser::at(version, &[2]).is_some_and(|build| !build.is_null()),
        requirements: parser::items(record, &[186, 0])
            .iter()
            .filter_map(|entry| {
                Some(SystemRequirement {
                    name: label(entry, 0).map(|name| name.trim_end_matches(':').to_owned()),
                    value: label(entry, 1)?,
                })
            })
            .collect(),
    })
}

fn label(entry: &Value, index: usize) -> Option<String> {
    let text = parser::text(entry, &[index])?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_compatibility.rs"]
mod tests;
