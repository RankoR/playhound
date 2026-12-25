use serde_json::Value;

use super::{
    common::{query_param, storefront_url},
    events::{app_row, app_row_request},
};
use crate::{AppId, EditorialStory, Error, Locale, Result, parser, transport::HttpRequest};

pub(crate) fn stories_request(app_id: &AppId, locale: &Locale) -> HttpRequest {
    app_row_request("yowZ5", app_id, locale)
}

pub(crate) fn parse_stories(input: &str) -> Result<Vec<EditorialStory>> {
    let data = parser::parse_rpc_response(input, "yowZ5", "stories")?;
    let entries = app_row(&data)
        .ok_or_else(|| Error::unexpected("stories", "missing recognized story list"))?;
    let stories = entries.iter().filter_map(parse_story).collect::<Vec<_>>();
    if stories.len() < entries.len() {
        if stories.is_empty() {
            return Err(Error::unexpected("stories", "no story is readable"));
        }
        tracing::warn!(
            operation = "stories",
            "skipping stories without required fields"
        );
    }
    Ok(stories)
}

fn parse_story(entry: &Value) -> Option<EditorialStory> {
    let link = parser::text(entry, &[7, 4, 2])?;
    let url = storefront_url(&link).filter(|url| url.path() == "/store/apps/editorial")?;
    Some(EditorialStory {
        id: query_param(&link, "id")?,
        url,
        title: parser::plain_text(entry, &[2, 1])?,
        subtitle: parser::nonempty_text(entry, &[3, 1])
            .map(|text| parser::html_to_plain_text(&text)),
        label: parser::nonempty_text(entry, &[6]),
        image_url: parser::url(entry, &[4, 3, 2]),
    })
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_stories.rs"]
mod tests;
