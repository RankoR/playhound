use serde_json::Value;

use crate::{
    AppCluster, AppId, AppOverview, Error, Page, PageToken, Result, parser,
    protocol::common::{card_overviews, storefront_url},
};

/// Parses the clusters that belong to an application and returns the wanted one.
///
/// The page is empty when the application has no such cluster.
pub(crate) fn parse_similar(
    input: &str,
    app_id: &AppId,
    wanted: AppCluster,
) -> Result<Page<AppOverview>> {
    let data = match parser::parse_rpc_response(input, "ag2B9c", "similar") {
        Err(Error::RpcStatus { code: 5, .. }) => {
            return Err(Error::AppNotFound {
                app_id: app_id.to_string(),
            });
        }
        data => data?,
    };
    let mut unknown = false;
    for section in sections(&data, &[1, 1], "similar")? {
        match cluster_kind(section) {
            Some(kind) if kind == wanted => return parse_section(section, "similar"),
            Some(_) => {}
            None => {
                unknown = true;
                tracing::warn!(operation = "similar", "skipping unknown cluster");
            }
        }
    }
    if unknown {
        return Err(Error::unexpected("similar", "no recognized cluster"));
    }
    Ok(empty_page())
}

/// Parses the application list of a developer.
///
/// The page is empty for an unknown developer: Google does not report one.
pub(crate) fn parse_developer_apps(input: &str) -> Result<Page<AppOverview>> {
    let data = parser::parse_rpc_response(input, "MRTdke", "developer-apps")?;
    sections(&data, &[0, 1], "developer-apps")?
        .first()
        .map_or_else(
            || Ok(empty_page()),
            |section| parse_section(section, "developer-apps"),
        )
}

/// Parses a continuation page of any cluster.
pub(crate) fn parse_cluster_page(
    input: &str,
    operation: &'static str,
) -> Result<Page<AppOverview>> {
    let data = parser::parse_rpc_response(input, "qnKhOb", operation)?;
    parse_section(parser::at(&data, &[0]).unwrap_or(&Value::Null), operation)
}

/// Returns the sections of an answer. An answer without clusters has an explicit
/// null in their place.
fn sections<'a>(data: &'a Value, path: &[usize], operation: &'static str) -> Result<&'a [Value]> {
    match parser::at(data, path) {
        Some(Value::Null) => Ok(&[]),
        Some(Value::Array(sections)) if !sections.is_empty() => Ok(sections),
        _ => Err(Error::unexpected(operation, "missing cluster sections")),
    }
}

/// Tells clusters apart without their titles, which are localized.
fn cluster_kind(section: &Value) -> Option<AppCluster> {
    let name = parser::text(section, &[3, 1, 0, 0]).unwrap_or_default();
    if name.starts_with("similar_apps_") {
        return Some(AppCluster::Similar);
    }
    // For a developer with a branded page, the cluster has no name and links to that page.
    let links_to_developer = || {
        parser::text(section, &[21, 1, 2, 4, 2])
            .and_then(|link| storefront_url(&link))
            .is_some_and(|link| link.path() == "/store/apps/dev")
    };
    (name.starts_with("more_by_") || links_to_developer()).then_some(AppCluster::SameDeveloper)
}

fn parse_section(section: &Value, operation: &'static str) -> Result<Page<AppOverview>> {
    let items = parser::at(section, &[21, 0])
        .and_then(Value::as_array)
        .and_then(|cards| card_overviews(cards, &[], operation))
        .ok_or_else(|| Error::unexpected(operation, "invalid cluster items"))?;
    Ok(Page {
        items,
        next_page_token: parser::text(section, &[21, 1, 3, 1])
            .and_then(|token| PageToken::new(token).ok()),
    })
}

fn empty_page() -> Page<AppOverview> {
    Page {
        items: Vec::new(),
        next_page_token: None,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_clusters.rs"]
mod tests;
