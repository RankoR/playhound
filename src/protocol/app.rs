use crate::{
    AppDetails, AppId, Availability, DescriptionTranslation, DeveloperLegalInfo, Error,
    RatingHistogram, Result, parser,
    protocol::{
        common::{has_field, record_overview, storefront_url},
        compatibility::{MIN_SDK, TARGET_SDK, api_level, countries, pc_version, wear_os},
        data_safety::data_safety,
        labels::{chart_rank, children, tags},
        permissions::permissions,
        signing::signing_certificates,
    },
};

/// Parses one answer for each of the applications of a details request.
pub(crate) fn parse_apps(input: &str, app_ids: &[AppId]) -> Result<Vec<Result<AppDetails>>> {
    let answers = parser::parse_rpc_batch(input, "Ws7gDc", app_ids.len(), "app")?;
    Ok(answers
        .into_iter()
        .zip(app_ids)
        .map(|(answer, app_id)| match answer {
            Err(Error::RpcStatus { code: 5, .. }) => Err(Error::AppNotFound {
                app_id: app_id.to_string(),
            }),
            answer => parse_payload(&answer?, app_id.clone()),
        })
        .collect())
}

/// Parses the details page of the website, which embeds the same answer.
pub(crate) fn parse_app_html(html: &str, requested_id: AppId) -> Result<AppDetails> {
    let data = parser::parse_html_data(html);
    let ds5 = data.get("ds:5").ok_or_else(|| {
        if html.contains("id=\"error-section\"")
            || html.contains("not found")
            || html.contains("We're sorry")
        {
            Error::AppNotFound {
                app_id: requested_id.to_string(),
            }
        } else {
            Error::unexpected("app", "missing ds:5 application payload")
        }
    })?;
    let details = parse_payload(ds5, requested_id)?;
    Ok(AppDetails {
        from_web_page: true,
        // The page has none. If it ever gets some, nobody has checked them.
        signing_certificates: None,
        ..details
    })
}

fn parse_payload(payload: &serde_json::Value, requested_id: AppId) -> Result<AppDetails> {
    let root = parser::at(payload, &[1, 2])
        .ok_or_else(|| Error::unexpected("app", "invalid application record"))?;
    let overview = record_overview(root, requested_id)
        .ok_or_else(|| Error::unexpected("app", "application title is missing"))?;
    let availability = availability(root);

    Ok(AppDetails {
        overview,
        description_translation: description_translation(root),
        min_installs: parser::unsigned(root, &[13, 1]),
        max_installs: parser::unsigned(root, &[13, 2]),
        ratings: parser::unsigned(root, &[51, 2, 1]),
        reviews: parser::unsigned(root, &[51, 3, 1]),
        histogram: histogram(root),
        available: availability.map(|status| status == Availability::Available),
        availability,
        offers_in_app_purchases: offers_in_app_purchases(root),
        contains_ads: Some(has_field(root, 48)),
        android_version: parser::nonempty_text(root, &[140, 1, 1, 0, 0, 1]),
        developer_url: parser::nonempty_text(root, &[68, 1, 4, 2])
            .and_then(|link| storefront_url(&link)),
        developer_email: parser::text(root, &[69, 1, 0]),
        developer_website: parser::url(root, &[69, 0, 5, 2]),
        developer_address: parser::nonempty_text(root, &[69, 2, 0])
            .or_else(|| parser::nonempty_text(root, &[69, 4, 2, 0])),
        privacy_policy: parser::url(root, &[99, 0, 5, 2]),
        genre_id: parser::text(root, &[79, 0, 0, 2]),
        released: parser::text(root, &[10, 0]),
        updated: parser::timestamp(root, &[145, 0, 1, 0]),
        version: parser::text(root, &[140, 0, 0, 0]),
        recent_changes: parser::plain_text(root, &[144, 1, 1]),
        comments: Vec::new(),
        data_safety: data_safety(root),
        permissions: permissions(root),
        signing_certificates: signing_certificates(root),
        target_sdk: api_level(root, TARGET_SDK),
        min_sdk: api_level(root, MIN_SDK),
        countries: countries(root),
        wear_os: wear_os(root),
        pc_version: pc_version(root),
        chart_rank: chart_rank(root),
        tags: tags(root),
        content_descriptors: parser::nonempty_text(root, &[9, 2, 1]),
        interactive_elements: parser::nonempty_text(root, &[9, 3, 1]),
        children: children(root),
        is_government: Some(has_field(root, 168)),
        developer_phone: parser::nonempty_text(root, &[69, 3]),
        developer_legal: developer_legal(root),
        from_web_page: false,
    })
}

fn developer_legal(root: &serde_json::Value) -> Option<DeveloperLegalInfo> {
    let legal = parser::at(root, &[69, 4])?;
    Some(DeveloperLegalInfo {
        name: parser::nonempty_text(legal, &[0])?,
        email: parser::nonempty_text(legal, &[1, 0]),
        address: parser::nonempty_text(legal, &[2, 0]),
        phone: parser::nonempty_text(legal, &[3]),
    })
}

fn description_translation(root: &serde_json::Value) -> Option<DescriptionTranslation> {
    parser::nonempty_text(root, &[12, 0, 0, 1])?;
    Some(DescriptionTranslation {
        source_language: parser::nonempty_text(root, &[12, 1]),
        target_language: parser::nonempty_text(root, &[12, 2]),
        original_description: parser::plain_text(root, &[72, 0, 1]),
        original_description_html: parser::text(root, &[72, 0, 1]),
    })
}

fn availability(root: &serde_json::Value) -> Option<Availability> {
    let status = parser::at(root, &[18])?.as_array()?;
    if status.is_empty() {
        return Some(Availability::Unavailable);
    }
    match parser::unsigned(root, &[18, 0])? {
        1 => Some(Availability::PreRegistration),
        2 => Some(Availability::Available),
        _ => None,
    }
}

fn offers_in_app_purchases(root: &serde_json::Value) -> Option<bool> {
    // An omitted field and an explicit null are the same thing on the wire.
    let Some(slot) = parser::at(root, &[19]).filter(|slot| !slot.is_null()) else {
        return Some(false);
    };
    parser::boolean(slot, &[0])
        .or_else(|| parser::text(slot, &[0]).map(|text| !text.trim().is_empty()))
        .or_else(|| slot.as_array().map(|items| !items.is_empty()))
}

pub(super) fn histogram(root: &serde_json::Value) -> Option<RatingHistogram> {
    let value = parser::at(root, &[51, 1])?;
    Some(RatingHistogram {
        one_star: parser::unsigned(value, &[1, 1])?,
        two_star: parser::unsigned(value, &[2, 1])?,
        three_star: parser::unsigned(value, &[3, 1])?,
        four_star: parser::unsigned(value, &[4, 1])?,
        five_star: parser::unsigned(value, &[5, 1])?,
    })
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_app.rs"]
mod tests;
