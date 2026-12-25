use serde_json::Value;
use url::Url;

use crate::{AppId, AppOverview, Money, parser};

pub(crate) fn store_url(app_id: &AppId) -> Url {
    Url::parse(&format!(
        "https://play.google.com/store/apps/details?id={app_id}"
    ))
    .expect("validated app ID always creates a valid URL")
}

/// Resolves a link that may be relative to the storefront.
pub(crate) fn storefront_url(raw: &str) -> Option<Url> {
    Url::parse("https://play.google.com")
        .expect("static base URL is valid")
        .join(raw)
        .ok()
}

pub(crate) fn query_param(raw: &str, key: &str) -> Option<String> {
    storefront_url(raw)?
        .query_pairs()
        .find_map(|(name, value)| (name == key && !value.is_empty()).then(|| value.into_owned()))
}

/// Reads the numeric developer ID of an application record.
///
/// The developer link is no substitute: for a developer without a branded page
/// it holds the name.
pub(crate) fn developer_id(record: &Value) -> Option<String> {
    parser::nonempty_text(record, &[68, 2])
}

/// Reads the description of an application record, translated when Google has a
/// translation for the requested language.
pub(crate) fn description_html(record: &Value) -> Option<String> {
    parser::nonempty_text(record, &[12, 0, 0, 1]).or_else(|| parser::text(record, &[72, 0, 1]))
}

pub(crate) fn money(
    root: &Value,
    micros_path: &[usize],
    currency_path: &[usize],
    formatted_path: &[usize],
) -> Option<Money> {
    let micros = parser::signed(root, micros_path)?;
    Some(Money {
        micros,
        currency: parser::text(root, currency_path),
        formatted: parser::text(root, formatted_path),
    })
}

pub(crate) fn hero_overview(hero: &Value) -> Option<AppOverview> {
    let details = parser::at(hero, &[16, 2])?;
    let raw_id = parser::text(hero, &[16, 11, 0, 0]).or_else(|| {
        parser::text(hero, &[17, 0, 0, 4, 2]).and_then(|raw| query_param(&raw, "id"))
    })?;
    let app_id = AppId::new(raw_id).ok()?;
    let title = parser::text(details, &[0, 0])?;
    let price = money(
        details,
        &[57, 0, 0, 0, 0, 1, 0, 0],
        &[57, 0, 0, 0, 0, 1, 0, 1],
        &[57, 0, 0, 0, 0, 1, 0, 2],
    );
    let is_free = price.as_ref().map(Money::is_free);
    let description_html = description_html(details);
    Some(AppOverview {
        store_url: store_url(&app_id),
        app_id,
        title,
        icon_url: parser::url(details, &[95, 0, 3, 2]),
        developer: parser::text(details, &[68, 0]),
        developer_id: developer_id(details),
        score: parser::float(details, &[51, 0, 1]),
        score_text: parser::text(details, &[51, 0, 0]),
        price,
        is_free,
        summary: parser::plain_text(details, &[73, 0, 1]),
        description: description_html.as_deref().map(parser::html_to_plain_text),
        description_html,
    })
}

fn card_overview(raw: &Value) -> Option<AppOverview> {
    let item = parser::at(raw, &[0])?;
    let app_id = parser::text(item, &[0, 0]).and_then(|value| AppId::new(value).ok())?;
    let title = parser::text(item, &[3])?;
    let price = money(item, &[8, 1, 0, 0], &[8, 1, 0, 1], &[8, 1, 0, 2]);
    let is_free = price.as_ref().map(Money::is_free);
    Some(AppOverview {
        store_url: store_url(&app_id),
        app_id,
        title,
        icon_url: parser::url(item, &[1, 3, 2]),
        developer: parser::text(item, &[14]),
        // Cards carry no developer ID or developer URL.
        developer_id: None,
        score: parser::float(item, &[4, 1]),
        score_text: parser::text(item, &[4, 0]),
        price,
        is_free,
        // The only text on a card is the full description, never the summary.
        summary: None,
        description: parser::plain_text(item, &[13, 1]),
        description_html: parser::text(item, &[13, 1]),
    })
}

/// Reports whether a list answer is empty: it has no sections, but the empty
/// list that every known empty answer has two places behind them.
pub(crate) fn lacks_sections(answer: &Value) -> bool {
    parser::at(answer, &[0, 1]).is_none_or(Value::is_null)
        && parser::at(answer, &[0, 3]).is_some_and(Value::is_array)
}

/// Reads a list of cards and skips single unreadable ones.
///
/// Returns `None` when the list has cards but none of them is readable: then
/// Google changed the card format, and an empty result would be wrong.
pub(crate) fn card_overviews(cards: &[Value], operation: &'static str) -> Option<Vec<AppOverview>> {
    let apps = cards
        .iter()
        .filter_map(|card| {
            let app = card_overview(card);
            if app.is_none() {
                tracing::warn!(operation, "skipping card without required identity");
            }
            app
        })
        .collect::<Vec<_>>();
    (cards.is_empty() || !apps.is_empty()).then_some(apps)
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_common.rs"]
mod tests;
