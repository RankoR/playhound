use serde_json::{Value, json};

use super::{
    common::{card_overviews, drop_appended_header, lacks_sections},
    wire::rpc_request,
};
use crate::{
    AppOverview, Error, Locale, Page, PageToken, Promotion, Result, parser, transport::HttpRequest,
};

/// The two list layouts of promotions: a plain list and one with screenshots.
/// The storefront leaves a promotion out when its layout is not requested.
const LAYOUTS: [u16; 2] = [1, 122];

/// Numbers of all card fields that [`super::common`] reads. Google leaves a field
/// out without an error when its number is missing here. The price and the sale
/// need no number.
const CARD_FIELDS: [u16; 13] = [1, 10, 14, 20, 52, 69, 73, 79, 80, 95, 96, 97, 101];

/// Paging, layouts and card fields, the same for every page.
fn page_spec() -> Value {
    // An item type of 7 is an Android application.
    let fields = LAYOUTS.map(|layout| json!([[7, layout], [CARD_FIELDS]]));
    json!([
        // The first page holds 20 applications whatever is asked for, a
        // continuation page up to 200.
        [8, [20, 200]],
        null,
        null,
        LAYOUTS,
        [null, null, null, [fields]],
        null,
        null,
        // Copied from the website. The layout with screenshots needs it.
        [[[1, 2], [10, 8, 9]]]
    ])
}

pub(crate) fn promotion_request(promotion: &Promotion, locale: &Locale) -> HttpRequest {
    let inner = json!([[null, page_spec(), [[promotion.as_str(), 2]]], [1]]);
    rpc_request("WY8VIe", &inner, locale, Vec::new())
}

pub(crate) fn promotion_page_request(token: &PageToken, locale: &Locale) -> HttpRequest {
    let inner = json!([[null, page_spec(), null, token.expose()], [1]]);
    rpc_request("qnKhOb", &inner, locale, Vec::new())
}

/// Parses the first page of a promotion.
pub(crate) fn parse_promotion(input: &str) -> Result<Page<AppOverview>> {
    let data = parser::parse_rpc_response(input, "WY8VIe", "promotion")?;
    // This is also the answer for an unknown promotion.
    if lacks_sections(&data, 1) {
        return Ok(Page {
            items: Vec::new(),
            next_page_token: None,
        });
    }
    parser::at(&data, &[1, 1, 0])
        .and_then(parse_section)
        .ok_or_else(|| Error::unexpected("promotion", "missing recognized application list"))
}

/// Parses a continuation page.
pub(crate) fn parse_promotion_page(input: &str) -> Result<Page<AppOverview>> {
    let data = parser::parse_rpc_response(input, "qnKhOb", "promotion")?;
    parser::at(&data, &[0])
        .and_then(parse_section)
        .ok_or_else(|| Error::unexpected("promotion", "invalid continuation items"))
}

/// Reads the application list of a section: 21 is the plain layout, 22 the one
/// with screenshots, which wraps each card.
fn parse_section(section: &Value) -> Option<Page<AppOverview>> {
    let cards = |layout| parser::at(section, &[layout, 0]).and_then(Value::as_array);
    let (layout, items) = if let Some(cards) = cards(21) {
        (21, card_overviews(cards, &[], "promotion")?)
    } else {
        let mut apps = card_overviews(cards(22)?, &[0], "promotion")?;
        apps.iter_mut().for_each(drop_appended_header);
        (22, apps)
    };
    Some(Page {
        items,
        next_page_token: parser::text(section, &[layout, 1, 3, 1])
            .and_then(|token| PageToken::new(token).ok()),
    })
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_promotion.rs"]
mod tests;
