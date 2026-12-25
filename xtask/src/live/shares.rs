//! Rules about the share of records that must have a field.
//!
//! One record proves nothing, because every application lacks some fields. When
//! Google moves a field, no record has it any more, and the share drops to zero.

use serde::Serialize;
use serde_json::Value;

use super::outcome::Break;

/// What a rule wants from the value of a field.
#[derive(Clone, Copy, Debug)]
pub enum Test {
    /// The value says something; see [`has_value`].
    Present,
    /// A number in this range, ends included.
    Between(f64, f64),
    /// This number or a higher one.
    AtLeast(f64),
    /// This exact text.
    Is(&'static str),
    /// A text with this part.
    Contains(&'static str),
    /// A number not above the one in another field of the same record.
    NotAbove(&'static str),
}

/// The smallest share of records that must pass a test.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// Path of the field, for example `price.micros`. A list on the way passes
    /// when one of its entries does.
    pub path: &'static str,
    /// The test.
    pub test: Test,
    /// Minimum share in percent. With 0, one record is enough.
    pub min_percent: usize,
}

/// Makes a rule for a field that must be present.
#[must_use]
pub const fn present(path: &'static str, min_percent: usize) -> Rule {
    rule(path, Test::Present, min_percent)
}

/// Makes a rule with any test.
#[must_use]
pub const fn rule(path: &'static str, test: Test, min_percent: usize) -> Rule {
    Rule {
        path,
        test,
        min_percent,
    }
}

/// Serializes public models for the rules.
///
/// # Panics
///
/// Panics when a model has no JSON form, which the library excludes.
pub fn records<T: Serialize>(models: impl IntoIterator<Item = T>) -> Vec<Value> {
    models
        .into_iter()
        .map(|model| serde_json::to_value(model).expect("public models serialize to JSON"))
        .collect()
}

/// Returns the values at a path, with one for each entry of the lists on the way
/// and at the end.
#[must_use]
pub fn values<'a>(record: &'a Value, path: &str) -> Vec<&'a Value> {
    path.split('.').fold(vec![record], |found, name| {
        found
            .into_iter()
            .filter_map(|value| value.get(name))
            .flat_map(|value| match value {
                Value::Array(items) => items.iter().collect(),
                value => vec![value],
            })
            .collect()
    })
}

/// Reports whether a value says something.
///
/// The library fills a field that it cannot find with `null`, `false`, zero, or
/// an empty list, and writes `unknown` for a code that it does not know.
#[must_use]
pub fn has_value(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.trim().is_empty() && text != "unknown",
        Value::Array(items) => items.iter().any(has_value),
        Value::Object(fields) => fields.values().any(has_value),
    }
}

fn passes(record: &Value, rule: &Rule) -> bool {
    values(record, rule.path)
        .into_iter()
        .any(|value| match rule.test {
            Test::Present => has_value(value),
            Test::Between(low, high) => value
                .as_f64()
                .is_some_and(|number| (low..=high).contains(&number)),
            Test::AtLeast(low) => value.as_f64().is_some_and(|number| number >= low),
            Test::Is(text) => value.as_str() == Some(text),
            Test::Contains(part) => value.as_str().is_some_and(|text| text.contains(part)),
            Test::NotAbove(other) => values(record, other)
                .first()
                .and_then(|other| other.as_f64())
                .zip(value.as_f64())
                .is_some_and(|(limit, number)| number <= limit),
        })
}

fn wanted(rule: &Rule) -> String {
    let path = rule.path;
    match rule.test {
        Test::Present => format!("`{path}`"),
        Test::Between(low, high) => format!("`{path}` from {low} to {high}"),
        Test::AtLeast(low) => format!("`{path}` of at least {low}"),
        Test::Is(text) => format!("`{path}` = `{text}`"),
        Test::Contains(part) => format!("`{path}` with `{part}`"),
        Test::NotAbove(other) => format!("`{path}` not above `{other}`"),
    }
}

/// Judges a list of records.
///
/// Fewer records than `min_records` are a break of their own. The rules are
/// skipped then, because shares of a few records say little.
#[must_use]
pub fn judge(check: &str, records: &[Value], min_records: usize, rules: &[Rule]) -> Vec<Break> {
    if let Some(problem) = too_few(check, "results", records.len(), min_records) {
        return vec![problem];
    }
    rules
        .iter()
        .filter_map(|rule| {
            let passed = records.iter().filter(|record| passes(record, rule)).count();
            too_small_share(
                check,
                rule.path,
                &wanted(rule),
                (passed, records.len()),
                rule.min_percent,
            )
        })
        .collect()
}

/// Returns a break when a check got fewer results than it needs.
#[must_use]
pub fn too_few(check: &str, problem: &str, count: usize, min: usize) -> Option<Break> {
    (count < min).then(|| Break::new(check, problem, format!("at least {min}"), count.to_string()))
}

/// Returns a break when `passed` of `total` is below a share.
///
/// Nothing at all is below every share, also below 0 %.
#[must_use]
pub fn too_small_share(
    check: &str,
    problem: &str,
    wanted: &str,
    (passed, total): (usize, usize),
    min_percent: usize,
) -> Option<Break> {
    (passed == 0 || passed * 100 < min_percent * total).then(|| {
        let min = if min_percent == 0 {
            "one record".to_owned()
        } else {
            format!("{min_percent} %")
        };
        Break::new(
            check,
            problem,
            format!("{wanted} in at least {min}"),
            format!("{passed} of {total}"),
        )
    })
}
