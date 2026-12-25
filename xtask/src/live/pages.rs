//! Compares the details page of the website with the details call.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{
    outcome::Break,
    shares::{has_value, too_small_share},
};

/// Fields that the page lacks. The documentation of `AppDetails` says so.
const NOT_ON_PAGE: &[&str] = &[
    "data_safety",
    "signing_certificates",
    "countries",
    "wear_os",
    "children.teacher_notes",
    // The mark that tells the two apart.
    "from_web_page",
];

/// Counters that change between two requests. The page only has to have them.
const LIVE: &[&str] = &[
    "score",
    "score_text",
    "ratings",
    "reviews",
    "histogram",
    "max_installs",
    "chart_rank",
];

/// Applications that must have a field before it is judged. One could be the
/// application that was updated between the two requests.
const MIN_APPS: usize = 2;
/// Share of the applications with a field for which both sides must agree.
const MIN_PERCENT: usize = 50;

/// Compares pairs of the same application from the call and from the page.
///
/// A field counts for the applications where one of the two sides has it.
#[must_use]
pub fn compare(check: &str, pairs: &[(Value, Value)]) -> Vec<Break> {
    let mut agreed = BTreeMap::<String, (usize, usize)>::new();
    for (call, page) in pairs {
        let (call, page) = (fields(call), fields(page));
        for path in call
            .keys()
            .chain(page.keys().filter(|p| !call.contains_key(*p)))
        {
            if covers(NOT_ON_PAGE, path) {
                continue;
            }
            let (left, right) = (call.get(path), page.get(path));
            let is_same = if covers(LIVE, path) {
                left.is_some() && right.is_some()
            } else {
                left == right
            };
            let (passed, total) = agreed.entry(path.clone()).or_default();
            *passed += usize::from(is_same);
            *total += 1;
        }
    }
    agreed
        .iter()
        .filter(|(_, (_, total))| *total >= MIN_APPS)
        .filter_map(|(path, counts)| {
            let wanted = format!("the same `{path}` as in the call");
            too_small_share(check, path, &wanted, *counts, MIN_PERCENT)
        })
        .collect()
}

fn covers(list: &[&str], path: &str) -> bool {
    list.iter().any(|name| {
        path.strip_prefix(name)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    })
}

/// Lists the fields with a value under their full path. A list is one field.
fn fields(record: &Value) -> BTreeMap<String, &Value> {
    let mut found = BTreeMap::new();
    let mut open = vec![(String::new(), record)];
    while let Some((path, value)) = open.pop() {
        if let Value::Object(object) = value {
            open.extend(object.iter().map(|(name, value)| {
                let path = if path.is_empty() {
                    name.clone()
                } else {
                    format!("{path}.{name}")
                };
                (path, value)
            }));
        } else if has_value(value) {
            found.insert(path, value);
        }
    }
    found
}
