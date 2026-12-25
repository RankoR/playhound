use std::collections::HashSet;

use serde_json::Value;

use crate::{
    AppId, AppOverview, Error, Page, PageToken, Result, parser,
    protocol::common::{card_overviews, hero_overview, lacks_sections},
};

pub(crate) type SearchPage = Page<AppOverview>;

/// Parses the answer of the search call.
pub(crate) fn parse_search(input: &str) -> Result<SearchPage> {
    let data = parser::parse_rpc_response(input, "lGYRle", "search")?;
    if lacks_sections(&data) {
        return Ok(SearchPage {
            items: Vec::new(),
            next_page_token: None,
        });
    }
    parse_sections(&data)
        .ok_or_else(|| Error::unexpected("search", "missing recognized search-result sections"))
}

/// Parses the search page of the website, which embeds the same answer.
pub(crate) fn parse_search_html(html: &str) -> Result<SearchPage> {
    parser::parse_html_data(html)?
        .get("ds:4")
        .and_then(parse_sections)
        .ok_or_else(|| Error::unexpected("search", "missing recognized search-result payload"))
}

/// Parses a continuation page.
pub(crate) fn parse_search_page(input: &str) -> Result<SearchPage> {
    let data = parser::parse_rpc_response(input, "qnKhOb", "search")?;
    let mut results = Results::default();
    let section = parser::at(&data, &[0]).unwrap_or(&Value::Null);
    if !results.add_cards(section) {
        return Err(Error::unexpected("search", "invalid continuation items"));
    }
    Ok(SearchPage {
        next_page_token: section_token(section),
        items: results.items,
    })
}

#[derive(Default)]
struct Results {
    items: Vec<AppOverview>,
    seen: HashSet<AppId>,
}

impl Results {
    fn add(&mut self, app: AppOverview) {
        if self.seen.insert(app.app_id.clone()) {
            self.items.push(app);
        }
    }

    /// Adds the regular cards of a section and reports whether it has a readable card list.
    fn add_cards(&mut self, section: &Value) -> bool {
        let Some(apps) = parser::at(section, &[22, 0])
            .and_then(Value::as_array)
            .and_then(|cards| card_overviews(cards, &[0], "search"))
        else {
            return false;
        };
        for mut app in apps {
            // Google appends the header image to the screenshots of a search
            // card. A developer may also use it as a real screenshot.
            if app.header_image_url.is_some()
                && app.screenshot_urls.last() == app.header_image_url.as_ref()
            {
                app.screenshot_urls.pop();
            }
            self.add(app);
        }
        true
    }
}

fn section_token(section: &Value) -> Option<PageToken> {
    parser::text(section, &[22, 1, 3, 1]).and_then(|value| PageToken::new(value).ok())
}

fn parse_sections(root: &Value) -> Option<SearchPage> {
    let sections = parser::at(root, &[0, 1]).and_then(Value::as_array)?;
    let mut results = Results::default();
    let mut token = None;
    let mut recognized = false;
    let mut notice = false;
    let mut unparsed = false;

    for section in sections {
        // Section 23 holds the featured top ("hero") result promoted above regular cards.
        if let Some(hero) = parser::at(section, &[23]).filter(|value| !value.is_null()) {
            if let Some(app) = hero_overview(hero) {
                recognized = true;
                results.add(app);
            } else {
                unparsed = true;
                tracing::warn!(
                    operation = "search",
                    "skipping featured search result without required identity"
                );
            }
        }
        // Section 22 holds regular result cards at [22, 0] and an optional
        // qnKhOb continuation token at [22, 1, 3, 1]. The value at [1][0] of the
        // whole payload tracks impressions and is not a continuation token.
        if results.add_cards(section) {
            recognized = true;
            token = token.or_else(|| section_token(section));
        } else if parser::at(section, &[22]).is_some_and(|value| !value.is_null()) {
            // Without its cards the answer would look like a search with few or
            // no results.
            return None;
        }
        // Section 25 is a notice banner ("No results for...", or "Showing results
        // for..." above real results), so alone it does not prove an empty result.
        notice |= parser::at(section, &[25]).is_some_and(|value| !value.is_null());
    }

    (recognized || (notice && !unparsed)).then_some(SearchPage {
        items: results.items,
        next_page_token: token,
    })
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_search.rs"]
mod tests;
