use serde_json::Value;

use super::reviews::{answers, device_type, review_row};
use crate::{Error, Result, Review, ReviewVersion, parser};

/// Status that Google sends for a malformed review ID, for an ID of another
/// application, and for an unknown application.
const NO_SUCH_REVIEW: u32 = 3;

/// Parses the answer to a call for one review.
pub(crate) fn parse_review(input: &str, review_id: &str) -> Result<Review> {
    let rows = review_rows(input, "review", review_id)?;
    let row = rows.first().ok_or_else(|| Error::ReviewNotFound {
        review_id: review_id.to_owned(),
    })?;
    review_row(row, false)
        .filter(|review| review.id == review_id)
        .ok_or_else(|| Error::unexpected("review", "the answer holds no such review"))
}

/// Parses the versions of a review, newest first.
///
/// The result is empty for a review that does not exist, and for some that do.
/// The first version must be readable, because callers take it for the current
/// one. Later versions that cannot be read are left out.
pub(crate) fn parse_review_history(input: &str, review_id: &str) -> Result<Vec<ReviewVersion>> {
    let rows = review_rows(input, "review history", review_id)?;
    let Some((current, earlier)) = rows.split_first() else {
        return Ok(Vec::new());
    };
    let current = version_row(current)
        .ok_or_else(|| Error::unexpected("review history", "the current version cannot be read"))?;
    Ok(std::iter::once(current)
        .chain(earlier.iter().filter_map(version_row))
        .collect())
}

fn review_rows(input: &str, operation: &'static str, review_id: &str) -> Result<Vec<Value>> {
    let data = match parser::parse_rpc_response(input, "oCPfdb", operation) {
        Err(Error::RpcStatus {
            code: NO_SUCH_REVIEW,
            ..
        }) => {
            return Err(Error::ReviewNotFound {
                review_id: review_id.to_owned(),
            });
        }
        data => data?,
    };
    if !data.is_array() {
        return Err(Error::unexpected(operation, "invalid review-list root"));
    }
    match parser::at(&data, &[0]) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(rows)) => Ok(rows.clone()),
        Some(_) => Err(Error::unexpected(operation, "invalid review-list root")),
    }
}

/// Reads a history row. It has the form of a review row, but Google leaves out
/// the reply and sends zero helpful votes whatever the real count is.
fn version_row(raw: &Value) -> Option<ReviewVersion> {
    let score = parser::unsigned(raw, &[2]).and_then(|value| u8::try_from(value).ok());
    let Some(score) = score else {
        tracing::warn!(
            operation = "review history",
            "skipping version without a score"
        );
        return None;
    };
    Some(ReviewVersion {
        date: parser::timestamp(raw, &[5, 0]),
        score,
        title: parser::nonempty_text(raw, &[3]),
        text: parser::text(raw, &[4]),
        app_version: parser::text(raw, &[10]),
        device_type: parser::unsigned(raw, &[16]).and_then(device_type),
        answers: answers(raw),
    })
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_review_history.rs"]
mod tests;
