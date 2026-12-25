use crate::{Error, Result, parser};

pub(crate) fn parse_suggestions(input: &str) -> Result<Vec<String>> {
    let data = parser::parse_rpc_response(input, "IJ4APc", "suggestions")?;
    let invalid = || Error::unexpected("suggestions", "invalid suggestion-list root");
    if !data.is_array() {
        return Err(invalid());
    }
    let Some(answer) = parser::at(&data, &[0]).filter(|value| !value.is_null()) else {
        return Ok(Vec::new());
    };
    if !answer.is_array() {
        return Err(invalid());
    }
    let Some(items) = parser::at(answer, &[0]).filter(|value| !value.is_null()) else {
        return Ok(Vec::new());
    };
    let items = items.as_array().ok_or_else(invalid)?;
    Ok(items
        .iter()
        .filter_map(|item| parser::text(item, &[0]))
        .collect())
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_suggestions.rs"]
mod tests;
