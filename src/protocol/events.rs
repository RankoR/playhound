use serde_json::{Value, json};
use url::Url;

use super::{
    common::{lacks_sections, storefront_url},
    wire::{rpc_batch_request, rpc_request},
};
use crate::{AppEvent, AppEventKind, AppId, Error, Locale, Result, parser, transport::HttpRequest};

/// Asks for the row of an application page that `rpc_id` serves, such as its events or stories.
pub(super) fn app_row_request(rpc_id: &str, app_id: &AppId, locale: &Locale) -> HttpRequest {
    // 184 is the row component. The storefront sends every entry whatever the
    // page size is, but refuses the call without one.
    let inner = json!([[null, [[3, [10]], null, null, [184]], [app_id.as_str(), 7]]]);
    rpc_request(rpc_id, &inner, locale, Vec::new())
}

/// Returns the entries of such a row. An application without entries has none.
pub(super) fn app_row(data: &Value) -> Option<&[Value]> {
    if lacks_sections(data, 1) {
        return Some(&[]);
    }
    parser::at(data, &[1, 1, 0, 52, 0])
        .and_then(Value::as_array)
        .map(Vec::as_slice)
}

pub(crate) fn event_list_request(app_id: &AppId, locale: &Locale) -> HttpRequest {
    app_row_request("ZittHe", app_id, locale)
}

/// Parses the event list of an application into the event IDs.
pub(crate) fn parse_event_list(input: &str) -> Result<Vec<String>> {
    let data = parser::parse_rpc_response(input, "ZittHe", "events")?;
    let entries = app_row(&data)
        .ok_or_else(|| Error::unexpected("events", "missing recognized event list"))?;
    let ids = entries.iter().filter_map(event_id).collect::<Vec<_>>();
    if ids.len() < entries.len() {
        if ids.is_empty() {
            return Err(Error::unexpected("events", "no event has a readable link"));
        }
        tracing::warn!(
            operation = "events",
            "skipping events without a readable link"
        );
    }
    Ok(ids)
}

/// The list names an event only in the link to its page.
fn event_id(entry: &Value) -> Option<String> {
    let link = storefront_url(&parser::text(entry, &[7, 4, 2])?)?;
    let id = link.path().strip_prefix("/store/apps/eventdetails/")?;
    (!id.is_empty()).then(|| id.to_owned())
}

/// Asks for the details of all events in one request.
pub(crate) fn events_request(event_ids: &[String], locale: &Locale) -> HttpRequest {
    let calls = event_ids
        .iter()
        .map(|event_id| {
            // 68 is the event component, 7 an Android application.
            json!([
                null,
                event_id,
                [
                    [8, [20, 50]],
                    null,
                    null,
                    [68],
                    [null, null, null, [[[[7, 68], [[1]]]]]]
                ]
            ])
        })
        .collect::<Vec<_>>();
    rpc_batch_request("QegzEc", &calls, locale)
}

/// Parses the details of the events, in the order of `event_ids`.
///
/// An event that is gone by now is left out. One that cannot be read is skipped,
/// unless that holds for all of them.
pub(crate) fn parse_events(input: &str, event_ids: &[String]) -> Result<Vec<AppEvent>> {
    let answers = parser::parse_rpc_batch(input, "QegzEc", event_ids.len(), "events")?;
    let mut events = Vec::new();
    let mut failure = None;
    for (event_id, answer) in event_ids.iter().zip(answers) {
        match answer.and_then(|data| parse_event(&data, event_id)) {
            Ok(event) => events.extend(event),
            Err(error) => {
                tracing::warn!(operation = "events", event_id, %error, "skipping unreadable event");
                failure.get_or_insert(error);
            }
        }
    }
    match failure {
        Some(error) if events.is_empty() => Err(error),
        _ => Ok(events),
    }
}

/// Returns `None` for an event that no longer exists.
fn parse_event(data: &Value, event_id: &str) -> Result<Option<AppEvent>> {
    let Some(event) = parser::at(data, &[0, 1, 0, 35, 4]) else {
        // The storefront sends the visitor to another page in that case.
        let redirect = parser::text(data, &[1, 4, 2]);
        return if redirect.as_deref() == Some("/store/apps/eventdetails/notfound") {
            Ok(None)
        } else {
            Err(Error::unexpected("events", "missing recognized event"))
        };
    };
    let title = parser::text(event, &[1, 0])
        .ok_or_else(|| Error::unexpected("events", "event without a title"))?;
    Ok(Some(AppEvent {
        id: event_id.to_owned(),
        url: event_url(event_id)?,
        kind: event_kind(event),
        kind_text: parser::nonempty_text(event, &[3, 0]),
        title,
        description: parser::nonempty_text(event, &[1, 1]),
        start: parser::timestamp(event, &[2, 1, 0, 0, 0]),
        end: parser::timestamp(event, &[2, 1, 0, 1, 0]),
        image_url: parser::url(event, &[4, 0, 3, 2]),
    }))
}

fn event_url(event_id: &str) -> Result<Url> {
    storefront_url(&format!("/store/apps/eventdetails/{event_id}"))
        .ok_or_else(|| Error::unexpected("events", "event ID does not fit into a link"))
}

/// The kind has no code of its own: each one fills another field.
fn event_kind(event: &Value) -> Option<AppEventKind> {
    [
        AppEventKind::Event,
        AppEventKind::Offer,
        AppEventKind::MajorUpdate,
    ]
    .into_iter()
    .enumerate()
    .find_map(|(field, kind)| {
        parser::at(event, &[3, 1, field])
            .is_some_and(|value| !value.is_null())
            .then_some(kind)
    })
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_events.rs"]
mod tests;
