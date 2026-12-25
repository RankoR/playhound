use serde_json::Value;
use url::Url;

use crate::{AppId, AppOverview, Money, Sale, parser};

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

fn money(root: &Value) -> Option<Money> {
    Some(Money {
        micros: parser::signed(root, &[0])?,
        currency: parser::text(root, &[1]),
        formatted: parser::text(root, &[2]),
    })
}

/// Reads the current price and the running sale of an offer. Records and cards
/// hold it in the same form.
fn price_and_sale(offer: &Value) -> (Option<Money>, Option<Sale>) {
    let price = parser::at(offer, &[1, 0]).and_then(money);
    let sale = parser::at(offer, &[1, 1])
        .and_then(money)
        .map(|original_price| Sale {
            original_price,
            discount_percent: parser::unsigned(offer, &[1, 3, 0])
                .and_then(|percent| percent.try_into().ok()),
            ends: parser::timestamp(offer, &[14, 0, 0]),
        });
    (price, sale)
}

/// Reports whether an optional field is there. Google leaves a field out when
/// the badge or notice it stands for does not apply.
pub(crate) fn has_field(root: &Value, index: usize) -> bool {
    parser::at(root, &[index]).is_some_and(|field| !field.is_null())
}

/// Reads the shared fields of a full application record, which details and the
/// featured search result have in common.
pub(crate) fn record_overview(record: &Value, app_id: AppId) -> Option<AppOverview> {
    let title = parser::text(record, &[0, 0])?;
    let offer = parser::at(record, &[57, 0, 0, 0, 0]).unwrap_or(&Value::Null);
    let (price, sale) = price_and_sale(offer);
    let is_free = price.as_ref().map(Money::is_free);
    // Google puts its translation, when there is one, next to the original.
    let description_html =
        parser::nonempty_text(record, &[12, 0, 0, 1]).or_else(|| parser::text(record, &[72, 0, 1]));
    Some(AppOverview {
        store_url: store_url(&app_id),
        app_id,
        title,
        icon_url: parser::url(record, &[95, 0, 3, 2]),
        developer: parser::text(record, &[68, 0]),
        // The developer link is no substitute: for a developer without a
        // branded page it holds the name.
        developer_id: parser::nonempty_text(record, &[68, 2]),
        score: parser::float(record, &[51, 0, 1]),
        score_text: parser::text(record, &[51, 0, 0]),
        price,
        is_free,
        summary: parser::plain_text(record, &[73, 0, 1]),
        description: description_html.as_deref().map(parser::html_to_plain_text),
        description_html,
        genre: parser::text(record, &[79, 0, 0, 0]),
        installs_text: parser::text(record, &[13, 0]),
        content_rating: parser::text(record, &[9, 0]),
        header_image_url: parser::url(record, &[96, 0, 3, 2]),
        screenshot_urls: image_urls(record, &[78, 0]),
        video_url: parser::url(record, &[100, 0, 0, 3, 2]),
        sale,
        in_app_price_range: parser::nonempty_text(record, &[19, 0]),
        in_play_pass: Some(has_field(record, 94)),
    })
}

pub(crate) fn hero_overview(hero: &Value) -> Option<AppOverview> {
    let raw_id = parser::text(hero, &[16, 11, 0, 0]).or_else(|| {
        parser::text(hero, &[17, 0, 0, 4, 2]).and_then(|raw| query_param(&raw, "id"))
    })?;
    record_overview(parser::at(hero, &[16, 2])?, AppId::new(raw_id).ok()?)
}

fn card_overview(item: &Value) -> Option<AppOverview> {
    let app_id = parser::text(item, &[0, 0]).and_then(|value| AppId::new(value).ok())?;
    let title = parser::text(item, &[3])?;
    let (price, sale) = price_and_sale(parser::at(item, &[8]).unwrap_or(&Value::Null));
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
        genre: parser::nonempty_text(item, &[5]),
        installs_text: parser::nonempty_text(item, &[15]),
        content_rating: parser::nonempty_text(item, &[24, 0]),
        header_image_url: parser::url(item, &[22, 3, 2]),
        screenshot_urls: image_urls(item, &[2]),
        video_url: parser::url(item, &[12, 0, 0, 3, 2]),
        sale,
        in_app_price_range: parser::nonempty_text(item, &[29, 0]),
        in_play_pass: Some(has_field(item, 33)),
    })
}

/// Reports whether the page at index `page` of an answer is empty: it has no
/// sections, but the empty list that every known empty answer has two places
/// behind them.
pub(crate) fn lacks_sections(answer: &Value, page: usize) -> bool {
    parser::at(answer, &[page, 1]).is_none_or(Value::is_null)
        && parser::at(answer, &[page, 3]).is_some_and(Value::is_array)
}

/// Reads a list of cards and skips single unreadable ones. `card_path` leads
/// from a list entry to its card.
///
/// Returns `None` when the list has cards but none of them is readable: then
/// Google changed the card format, and an empty result would be wrong.
pub(crate) fn card_overviews(
    cards: &[Value],
    card_path: &[usize],
    operation: &'static str,
) -> Option<Vec<AppOverview>> {
    let apps = cards
        .iter()
        .filter_map(|card| {
            let card = parser::at(card, card_path);
            let app = card.and_then(card_overview);
            if app.is_none() {
                let app_id = card.and_then(|card| parser::text(card, &[0, 0]));
                tracing::warn!(operation, app_id, "skipping card without required identity");
            }
            app
        })
        .collect::<Vec<_>>();
    (cards.is_empty() || !apps.is_empty()).then_some(apps)
}

/// Removes the header image that Google appends to the screenshots of some cards.
///
/// A developer may also use it as a real screenshot, so only the last one goes.
pub(crate) fn drop_appended_header(app: &mut AppOverview) {
    if app.header_image_url.is_some() && app.screenshot_urls.last() == app.header_image_url.as_ref()
    {
        app.screenshot_urls.pop();
    }
}

pub(super) fn image_urls(root: &Value, path: &[usize]) -> Vec<Url> {
    parser::items(root, path)
        .iter()
        .filter_map(|image| parser::url(image, &[3, 2]))
        .collect()
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_common.rs"]
mod tests;
