use serde_json::Value;

use crate::{
    DeviceType, Error, HomeRow, PageToken, Result, parser,
    protocol::common::{card_overviews, lacks_sections, storefront_url},
};

/// The call that answers for a device type. The two answers have the same shape.
pub(crate) const fn home_rpc_id(device: DeviceType) -> &'static str {
    match device {
        DeviceType::Phone => "w3QCWb",
        _ => "di6f4",
    }
}

/// One page of rows. It can be without rows and still have a token for the next
/// one.
#[derive(Debug)]
pub(crate) struct HomePage {
    pub(crate) rows: Vec<HomeRow>,
    /// Whether the page has rows in an unknown format, which `rows` lacks.
    pub(crate) has_unreadable_rows: bool,
    pub(crate) next_page_token: Option<PageToken>,
}

pub(crate) fn parse_home(input: &str, device: DeviceType) -> Result<HomePage> {
    let data = parser::parse_rpc_response(input, home_rpc_id(device), "home")?;
    let sections = if lacks_sections(&data, 0) {
        &[]
    } else {
        parser::at(&data, &[0, 1])
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .ok_or_else(|| Error::unexpected("home", "missing row list"))?
    };

    let mut rows = Vec::new();
    let mut has_unreadable_rows = false;
    for section in sections {
        if let Some(row) = home_row(section) {
            rows.push(row);
        } else if !is_chart_block(section) {
            has_unreadable_rows = true;
            tracing::warn!(operation = "home", "skipping row in an unknown format");
        }
    }
    Ok(HomePage {
        rows,
        has_unreadable_rows,
        next_page_token: parser::text(&data, &[0, 3, 1])
            .and_then(|token| PageToken::new(token).ok()),
    })
}

/// Reads a section with application cards, which are in field 21.
fn home_row(section: &Value) -> Option<HomeRow> {
    let cards = parser::at(section, &[21, 0])?.as_array()?;
    Some(HomeRow {
        title: parser::nonempty_text(section, &[21, 1, 0])?,
        apps: card_overviews(cards, &[], "home")?,
        more_url: parser::text(section, &[21, 1, 2, 4, 2]).and_then(|link| storefront_url(&link)),
    })
}

/// Reports whether a section only links the charts, which `list` reads.
fn is_chart_block(section: &Value) -> bool {
    parser::at(section, &[27]).is_some_and(|value| !value.is_null())
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_home.rs"]
mod tests;
