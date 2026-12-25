use serde_json::Value;

use crate::{Category, CategoryInfo, Error, Result, parser};

/// Kind of the menu group that holds the categories. The other groups are
/// links such as the help page.
const CATEGORY_GROUP: u64 = 2;

/// Reads the categories from the navigation menu of the store.
pub(crate) fn parse_categories(input: &str) -> Result<Vec<CategoryInfo>> {
    let data = parser::parse_rpc_response(input, "KT5WVe", "categories")?;
    let mut categories = Vec::new();
    for group in parser::items(&data, &[0, 1]) {
        if parser::unsigned(group, &[0]) != Some(CATEGORY_GROUP) {
            continue;
        }
        for section in parser::items(group, &[3]) {
            // The heading of the games and of the kids section is a category
            // itself. The section of the other applications has no heading.
            let heading = category_link(section, None);
            let parent = heading.as_ref().map(|info| info.category.clone());
            categories.extend(heading);
            categories.extend(
                parser::items(section, &[3])
                    .iter()
                    .filter_map(|entry| category_link(entry, parent.clone())),
            );
        }
    }
    if categories.is_empty() {
        return Err(Error::unexpected(
            "categories",
            "no readable category in the store menu",
        ));
    }
    Ok(categories)
}

/// Reads the link of a menu item, or returns `None` when it leads elsewhere.
///
/// The menu also links a page about other application stores and the age ranges
/// of the kids category, which are a filter: `FAMILY?age=...`.
fn category_link(item: &Value, parent: Option<Category>) -> Option<CategoryInfo> {
    let path = parser::text(item, &[1, 0])?;
    let id = path.strip_prefix("/store/apps/category/")?;
    if id.contains(['?', '/']) {
        return None;
    }
    let info = id
        .parse()
        .ok()
        .zip(parser::nonempty_text(item, &[1, 1]))
        .map(|(category, name)| CategoryInfo {
            category,
            name,
            parent,
        });
    if info.is_none() {
        tracing::warn!(
            operation = "categories",
            "skipping category without ID or name"
        );
    }
    info
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_categories.rs"]
mod tests;
