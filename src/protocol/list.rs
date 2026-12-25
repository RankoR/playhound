use crate::{
    AppOverview, Error, Result, parser,
    protocol::common::{card_overviews, lacks_sections},
};

pub(crate) fn parse_list(input: &str) -> Result<Vec<AppOverview>> {
    let data = parser::parse_rpc_response(input, "vyAe2", "list")?;
    if lacks_sections(&data, 0) {
        return Ok(Vec::new());
    }
    parser::at(&data, &[0, 1, 0, 28, 0])
        .and_then(serde_json::Value::as_array)
        .and_then(|cards| card_overviews(cards, &[0], "list"))
        .ok_or_else(|| Error::unexpected("list", "invalid application-list root"))
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_list.rs"]
mod tests;
