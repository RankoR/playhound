use std::collections::HashMap;

use jiff::Timestamp;
use scraper::{Html, Node, Selector};
use serde_json::Value;
use url::Url;

use crate::{Error, Result};

pub(crate) fn parse_html_data(html: &str) -> Result<HashMap<String, Value>> {
    let document = Html::parse_document(html);
    let selector = Selector::parse("script")
        .map_err(|_| Error::unexpected("HTML", "internal script selector is invalid"))?;
    let mut output = HashMap::new();

    for script in document.select(&selector) {
        let text = script.text().collect::<String>();
        if !text.contains("AF_initDataCallback") {
            continue;
        }
        let Some(key) = extract_ds_key(&text) else {
            continue;
        };
        let Some(data_start) = text.find("data:").map(|index| index + "data:".len()) else {
            continue;
        };
        let input = text[data_start..].trim_start();
        let mut values = serde_json::Deserializer::from_str(input).into_iter::<Value>();
        if let Some(Ok(value)) = values.next() {
            output.insert(key, value);
        }
    }

    Ok(output)
}

fn extract_ds_key(script: &str) -> Option<String> {
    let key_start = script.find("key:")? + 4;
    let input = script[key_start..].trim_start();
    let quote = input.chars().next()?;
    if quote != '\'' && quote != '"' {
        return None;
    }
    let rest = &input[quote.len_utf8()..];
    let end = rest.find(quote)?;
    let key = &rest[..end];
    key.starts_with("ds:").then(|| key.to_owned())
}

/// One `wrb.fr` row of a batchexecute response.
struct RpcRow<'a> {
    rpc_id: &'a str,
    /// Echo of the tag the request gave to this call.
    tag: Option<&'a str>,
    body: Option<&'a str>,
    status: Option<u32>,
}

/// Decodes the payload of the first row that answers `rpc_id`.
pub(crate) fn parse_rpc_response(
    input: &str,
    rpc_id: &str,
    operation: &'static str,
) -> Result<Value> {
    for envelope in rpc_envelopes(input) {
        let mut rows = Vec::new();
        collect_rpc_rows(&envelope, &mut rows);
        if let Some(row) = rows.iter().find(|row| row.rpc_id == rpc_id) {
            return rpc_payload(row, operation);
        }
    }
    Err(Error::unexpected(
        operation,
        format!("no valid {rpc_id} envelope"),
    ))
}

/// Decodes the payloads of `count` calls of `rpc_id` sent in one request.
///
/// The calls carry their position as the tag. Google answers in any order.
///
/// # Errors
///
/// Returns an error when the response holds no answer to `rpc_id` at all. A
/// single call without an answer yields an error in its place.
pub(crate) fn parse_rpc_batch(
    input: &str,
    rpc_id: &str,
    count: usize,
    operation: &'static str,
) -> Result<Vec<Result<Value>>> {
    let mut answers: Vec<Option<Result<Value>>> = (0..count).map(|_| None).collect();
    let mut answered = false;
    for envelope in rpc_envelopes(input) {
        let mut rows = Vec::new();
        collect_rpc_rows(&envelope, &mut rows);
        for row in rows.iter().filter(|row| row.rpc_id == rpc_id) {
            answered = true;
            let position = row.tag.and_then(|tag| tag.parse::<usize>().ok());
            if let Some(answer) = position.and_then(|position| answers.get_mut(position)) {
                answer.get_or_insert_with(|| rpc_payload(row, operation));
            }
        }
    }
    if !answered {
        return Err(Error::unexpected(
            operation,
            format!("no valid {rpc_id} envelope"),
        ));
    }
    Ok(answers
        .into_iter()
        .map(|answer| {
            answer.unwrap_or_else(|| {
                Err(Error::unexpected(
                    operation,
                    format!("missing answer to one {rpc_id} call"),
                ))
            })
        })
        .collect())
}

/// Returns the plain envelope, or every chunk of a length-prefixed response.
fn rpc_envelopes(input: &str) -> Vec<Value> {
    let input = input.strip_prefix(")]}'").unwrap_or(input).trim();
    serde_json::from_str(input).map_or_else(
        |_| {
            input
                .lines()
                .map(str::trim)
                .filter(|line| line.starts_with("[["))
                .filter_map(|line| serde_json::from_str(line).ok())
                .collect()
        },
        |envelope| vec![envelope],
    )
}

fn collect_rpc_rows<'a>(value: &'a Value, output: &mut Vec<RpcRow<'a>>) {
    for row in value.as_array().into_iter().flatten() {
        let Some(columns) = row.as_array() else {
            continue;
        };
        if columns.first().and_then(Value::as_str) == Some("wrb.fr")
            && let Some(rpc_id) = columns.get(1).and_then(Value::as_str)
        {
            output.push(RpcRow {
                rpc_id,
                tag: columns.last().and_then(Value::as_str),
                body: columns.get(2).and_then(Value::as_str),
                // A failed call has no body and carries `[code, ...]` here.
                status: columns
                    .get(5)
                    .and_then(|status| status.get(0))
                    .and_then(Value::as_u64)
                    .and_then(|code| u32::try_from(code).ok()),
            });
        } else {
            collect_rpc_rows(row, output);
        }
    }
}

fn rpc_payload(row: &RpcRow<'_>, operation: &'static str) -> Result<Value> {
    let Some(body) = row.body else {
        return Err(row.status.map_or_else(
            || Error::unexpected(operation, "matched envelope has no JSON body"),
            |code| Error::RpcStatus { operation, code },
        ));
    };
    serde_json::from_str(body).map_err(|error| Error::Parse {
        operation,
        message: error.to_string(),
    })
}

/// Walks a path of zero-based protobuf field indexes through nested messages.
///
/// Field `n` of a message normally sits at index `n - 1` of its JSON array. The
/// storefront may instead fold any run of fields into one trailing object keyed
/// by the decimal field number, for example `["title", {"146": [...]}]`. Both
/// forms can appear for the same message, so every lookup accepts either.
pub(crate) fn at<'a>(value: &'a Value, path: &[usize]) -> Option<&'a Value> {
    path.iter()
        .try_fold(value, |current, index| field(current, *index))
}

fn field(message: &Value, index: usize) -> Option<&Value> {
    let items = message.as_array()?;
    let Some((Value::Object(folded), positional)) = items.split_last() else {
        return items.get(index);
    };
    let value = positional.get(index);
    if value.is_some_and(|value| !value.is_null()) {
        return value;
    }
    folded.get(&(index + 1).to_string()).or(value)
}

/// Returns the elements of a list, or nothing when the list is missing.
pub(crate) fn items<'a>(value: &'a Value, path: &[usize]) -> &'a [Value] {
    at(value, path)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// Returns the fields of a message that are set, with their numbers.
pub(crate) fn fields(message: &Value) -> Vec<(u64, &Value)> {
    let (folded, positional) = match items(message, &[]).split_last() {
        Some((Value::Object(folded), positional)) => (Some(folded), positional),
        _ => (None, items(message, &[])),
    };
    let folded = folded
        .into_iter()
        .flatten()
        .filter_map(|(number, value)| Some((number.parse().ok()?, value)));
    (1..)
        .zip(positional)
        .chain(folded)
        .filter(|(_, value)| !value.is_null())
        .collect()
}

pub(crate) fn text(value: &Value, path: &[usize]) -> Option<String> {
    at(value, path)?.as_str().map(ToOwned::to_owned)
}

pub(crate) fn html_to_plain_text(input: &str) -> String {
    let fragment = Html::parse_fragment(input);
    let mut output = String::with_capacity(input.len());
    for node in fragment.tree.root().descendants() {
        match node.value() {
            Node::Text(text) => output.push_str(text),
            Node::Element(element) if element.name() == "br" => {
                output.push_str("\r\n");
            }
            _ => {}
        }
    }
    output
}

pub(crate) fn plain_text(value: &Value, path: &[usize]) -> Option<String> {
    text(value, path).map(|raw| html_to_plain_text(&raw))
}

pub(crate) fn nonempty_text(value: &Value, path: &[usize]) -> Option<String> {
    text(value, path).filter(|raw| !raw.trim().is_empty())
}

pub(crate) fn unsigned(value: &Value, path: &[usize]) -> Option<u64> {
    let value = at(value, path)?;
    value
        .as_u64()
        .or_else(|| value.as_i64().and_then(|number| u64::try_from(number).ok()))
        .or_else(|| {
            value.as_str().and_then(|string| {
                let digits: String = string.chars().filter(char::is_ascii_digit).collect();
                (!digits.is_empty()).then(|| digits.parse().ok()).flatten()
            })
        })
}

pub(crate) fn signed(value: &Value, path: &[usize]) -> Option<i64> {
    let value = at(value, path)?;
    value
        .as_i64()
        .or_else(|| value.as_u64().and_then(|number| i64::try_from(number).ok()))
}

pub(crate) fn float(value: &Value, path: &[usize]) -> Option<f64> {
    let value = at(value, path)?;
    value
        .as_f64()
        .or_else(|| value.as_str()?.replace(',', ".").parse().ok())
}

pub(crate) fn boolean(value: &Value, path: &[usize]) -> Option<bool> {
    let value = at(value, path)?;
    value
        .as_bool()
        .or_else(|| value.as_i64().map(|number| number != 0))
}

pub(crate) fn url(value: &Value, path: &[usize]) -> Option<Url> {
    text(value, path).and_then(|raw| Url::parse(&raw).ok())
}

pub(crate) fn timestamp(value: &Value, path: &[usize]) -> Option<Timestamp> {
    signed(value, path).and_then(|seconds| Timestamp::from_second(seconds).ok())
}

#[cfg(test)]
#[path = "../tests/unit/parser.rs"]
mod tests;
