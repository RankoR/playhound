use serde_json::{Value, json};

use super::{
    app::histogram,
    common::image_urls,
    wire::{app_options, rpc_batch_request},
};
use crate::{
    AppId, DeviceDetails, DeviceIntegration, DeviceType, Error, IntegrationKind, Locale, Result,
    parser, transport::HttpRequest,
};

/// All device types with their numbers in a details call. Reviews and the store
/// home use other numbers.
const DEVICES: [(DeviceType, u8); 8] = [
    (DeviceType::Phone, 6),
    (DeviceType::Tablet, 4),
    (DeviceType::Watch, 2),
    (DeviceType::Chromebook, 5),
    (DeviceType::Tv, 1),
    (DeviceType::Car, 3),
    (DeviceType::Pc, 7),
    (DeviceType::Xr, 8),
];

/// The record fields that depend on the device: rating, screenshots, and
/// integrations. Field 175 does too, but it only repeats some reviews.
const DEVICE_FIELDS: [u16; 3] = [52, 79, 182];

/// Asks for the record once for each device type, in one request.
pub(crate) fn device_details_request(app_id: &AppId, locale: &Locale) -> HttpRequest {
    let options = app_options();
    let calls = DEVICES.map(|(_, number)| {
        let context = json!([[null, null, null, null, null, [null, number]]]);
        let item = json!([[app_id.as_str(), 7], context]);
        json!([null, null, [DEVICE_FIELDS], options, null, item])
    });
    rpc_batch_request("Ws7gDc", &calls, locale)
}

pub(crate) fn parse_device_details(input: &str, app_id: &AppId) -> Result<Vec<DeviceDetails>> {
    let answers = parser::parse_rpc_batch(input, "Ws7gDc", DEVICES.len(), "device details")?;
    DEVICES
        .into_iter()
        .zip(answers)
        .map(|((device, _), answer)| {
            let payload = answer.map_err(|error| match error {
                Error::RpcStatus { code: 5, .. } => Error::AppNotFound {
                    app_id: app_id.to_string(),
                },
                error => error,
            })?;
            let record = parser::at(&payload, &[1, 2])
                .filter(|record| record.is_array())
                .ok_or_else(|| Error::unexpected("device details", "invalid application record"))?;
            Ok(device_details(record, device))
        })
        .collect()
}

fn device_details(record: &Value, device: DeviceType) -> DeviceDetails {
    // For a device type without ratings, Google sends those of another one and
    // puts the number of that type here.
    let is_own_rating = parser::items(record, &[51, 5, 2]).is_empty();
    let rating = if is_own_rating { record } else { &Value::Null };
    DeviceDetails {
        device,
        score: parser::float(rating, &[51, 0, 1]),
        ratings: parser::unsigned(rating, &[51, 2, 1]),
        reviews: parser::unsigned(rating, &[51, 3, 1]),
        histogram: histogram(rating),
        screenshot_urls: image_urls(record, &[78, 0]),
        integrations: integrations(record),
    }
}

/// Reads the integrations and sorts them, because Google changes their order
/// from call to call.
fn integrations(record: &Value) -> Vec<DeviceIntegration> {
    let mut integrations = parser::items(record, &[181, 0])
        .iter()
        .filter_map(|entry| {
            Some(DeviceIntegration {
                kind: integration_kind(parser::unsigned(entry, &[0])?),
                name: parser::nonempty_text(entry, &[2, 1])?,
            })
        })
        .collect::<Vec<_>>();
    integrations.sort_unstable();
    integrations
}

const fn integration_kind(code: u64) -> IntegrationKind {
    match code {
        2 => IntegrationKind::Complications,
        3 => IntegrationKind::Widgets,
        6 => IntegrationKind::OptionalControllers,
        7 => IntegrationKind::AndroidAuto,
        8 => IntegrationKind::Gamepad,
        9 => IntegrationKind::HealthConnect,
        10 => IntegrationKind::Glasses,
        11 => IntegrationKind::WatchWidgets,
        12 => IntegrationKind::Keyboard,
        _ => IntegrationKind::Unknown,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_devices.rs"]
mod tests;
