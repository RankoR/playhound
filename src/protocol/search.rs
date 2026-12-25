use std::collections::HashSet;

use crate::{
    AppId, AppOverview, Error, PageToken, Result, parser,
    protocol::common::{card_overview, hero_overview, search_overview},
};

pub(crate) fn parse_initial_search(html: &str) -> Result<(Vec<AppOverview>, Option<PageToken>)> {
    let data = parser::parse_html_data(html)?;
    if let Some(ds4) = data.get("ds:4")
        && let Some(parsed) = parse_current_search(ds4)
    {
        return Ok(parsed);
    }
    let ds1 = data
        .get("ds:1")
        .ok_or_else(|| Error::unexpected("search", "missing recognized search-result payload"))?;
    let sections = parser::at(ds1, &[0, 1, 0, 0])
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| Error::unexpected("search", "invalid search section root"))?;
    let items = sections
        .first()
        .and_then(serde_json::Value::as_array)
        .map_or(&[] as &[serde_json::Value], Vec::as_slice);
    let results = extract(items, "search");
    let token = sections
        .iter()
        .find_map(|section| parser::text(section, &[1]))
        .and_then(|value| PageToken::new(value).ok());
    Ok((results, token))
}

fn parse_current_search(root: &serde_json::Value) -> Option<(Vec<AppOverview>, Option<PageToken>)> {
    let sections = parser::at(root, &[0, 1]).and_then(serde_json::Value::as_array)?;
    let mut results = Vec::new();
    let mut seen = HashSet::<AppId>::new();
    let mut token = None;
    let mut recognized = false;
    let mut notice = false;
    let mut unparsed = false;

    for section in sections {
        // Section 23 holds the featured top ("hero") result promoted above regular cards.
        if let Some(hero) = parser::at(section, &[23]).filter(|value| !value.is_null()) {
            if let Some(app) = hero_overview(hero) {
                recognized = true;
                if seen.insert(app.app_id.clone()) {
                    results.push(app);
                }
            } else {
                unparsed = true;
                tracing::warn!(
                    operation = "search",
                    "skipping featured search result without required identity"
                );
            }
        }
        // Section 22 holds regular result cards at [22, 0] and an optional
        // qnKhOb continuation token at [22, 1, 3, 1]. ds:4[1][0] is an
        // impression-tracking value, not a search continuation token.
        if let Some(cards) = parser::at(section, &[22, 0]).and_then(serde_json::Value::as_array) {
            recognized = true;
            for card in cards {
                match card_overview(card) {
                    Some(app) => {
                        if seen.insert(app.app_id.clone()) {
                            results.push(app);
                        }
                    }
                    None => {
                        tracing::warn!(
                            operation = "search",
                            "skipping search card without required identity"
                        );
                    }
                }
            }
            if token.is_none() {
                token = parser::text(section, &[22, 1, 3, 1])
                    .and_then(|value| PageToken::new(value).ok());
            }
        } else if parser::at(section, &[22]).is_some_and(|value| !value.is_null()) {
            unparsed = true;
        }
        // Section 25 is a notice banner ("No results for...", or "Showing results
        // for..." above real results), so alone it does not prove an empty result.
        notice |= parser::at(section, &[25]).is_some_and(|value| !value.is_null());
    }

    (recognized || (notice && !unparsed)).then_some((results, token))
}

pub(crate) fn parse_search_page(input: &str) -> Result<(Vec<AppOverview>, Option<PageToken>)> {
    let data = parser::parse_rpc_response(input, "qnKhOb", "search")?;
    let items = parser::at(&data, &[0, 0, 0])
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| Error::unexpected("search", "invalid continuation items"))?;
    let token = parser::text(&data, &[0, 0, 7, 1]).and_then(|value| PageToken::new(value).ok());
    Ok((extract(items, "search continuation"), token))
}

fn extract(items: &[serde_json::Value], operation: &'static str) -> Vec<AppOverview> {
    items
        .iter()
        .filter_map(|item| {
            let parsed = search_overview(item);
            if parsed.is_none() {
                tracing::warn!(operation, "skipping search item without required identity");
            }
            parsed
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_search.rs"]
mod tests;
