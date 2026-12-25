use serde_json::Value;

use crate::{
    AnswerValue, DeveloperReply, DeviceType, Error, Page, PageToken, Result, Review, ReviewAnswer,
    parser,
};

/// Parses a review page.
///
/// `keyword` tells that the request had a keyword filter. Google then sends the
/// review text as HTML, with the matches in bold, and otherwise as plain text.
pub(crate) fn parse_reviews(input: &str, keyword: bool) -> Result<Page<Review>> {
    let data = parser::parse_rpc_response(input, "UsvDTd", "reviews")?;
    if !data.is_array() {
        return Err(Error::unexpected("reviews", "invalid review-list root"));
    }
    let Some(reviews) = parser::at(&data, &[0]).filter(|value| !value.is_null()) else {
        return Ok(Page {
            items: Vec::new(),
            next_page_token: None,
        });
    };
    let reviews = reviews
        .as_array()
        .ok_or_else(|| Error::unexpected("reviews", "invalid review-list root"))?;
    let next_page_token = parser::text(&data, &[1, 1]).and_then(|value| PageToken::new(value).ok());
    let items = reviews
        .iter()
        .filter_map(|raw| {
            let id = parser::text(raw, &[0]);
            let user_name = parser::text(raw, &[1, 0]);
            let score = parser::unsigned(raw, &[2]).and_then(|value| u8::try_from(value).ok());
            let (Some(id), Some(user_name), Some(score)) = (id, user_name, score) else {
                tracing::warn!(
                    operation = "reviews",
                    "skipping review without required identity"
                );
                return None;
            };
            let reply_text = parser::text(raw, &[7, 1]);
            Some(Review {
                id,
                user_name,
                score,
                user_image_url: parser::url(raw, &[1, 1, 3, 2]),
                date: parser::timestamp(raw, &[5, 0]),
                title: parser::nonempty_text(raw, &[3]),
                text: if keyword {
                    parser::plain_text(raw, &[4])
                } else {
                    parser::text(raw, &[4])
                },
                developer_reply: reply_text.map(|text| DeveloperReply {
                    text,
                    date: parser::timestamp(raw, &[7, 2, 0]),
                    author_name: parser::nonempty_text(raw, &[7, 0]),
                }),
                app_version: parser::text(raw, &[10]),
                thumbs_up: parser::unsigned(raw, &[6]),
                device_type: parser::unsigned(raw, &[16]).and_then(device_type),
                edited: parser::boolean(raw, &[14, 0]).unwrap_or(false),
                answers: answers(raw),
            })
        })
        .collect();
    Ok(Page {
        items,
        next_page_token,
    })
}

/// Device type of a review row, where every number is one lower than in the
/// review filter.
const fn device_type(code: u64) -> Option<DeviceType> {
    Some(match code {
        1 => DeviceType::Phone,
        2 => DeviceType::Tablet,
        3 => DeviceType::Watch,
        4 => DeviceType::Chromebook,
        5 => DeviceType::Tv,
        6 => DeviceType::Car,
        7 => DeviceType::Pc,
        8 => DeviceType::Xr,
        _ => return None,
    })
}

fn answers(raw: &Value) -> Vec<ReviewAnswer> {
    parser::at(raw, &[12, 0])
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|answer| {
            Some(ReviewAnswer {
                question: parser::nonempty_text(answer, &[0])?,
                answer: answer_value(answer),
            })
        })
        .collect()
}

/// Reads a choice at index 1 or a rating at index 2, whichever is there.
fn answer_value(answer: &Value) -> Option<AnswerValue> {
    match parser::unsigned(answer, &[1, 0]) {
        Some(1) => Some(AnswerValue::Yes),
        Some(2) => Some(AnswerValue::No),
        Some(3) => Some(AnswerValue::NotSure),
        Some(_) => None,
        None => parser::unsigned(answer, &[2, 0])
            .and_then(|rating| u8::try_from(rating).ok())
            .filter(|rating| (1..=5).contains(rating))
            .map(AnswerValue::Rating),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_reviews.rs"]
mod tests;
