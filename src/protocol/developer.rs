use url::Url;

use crate::{Developer, Error, Result, parser};

/// Parses the profile of a developer.
///
/// Returns `None` when Google has no such profile.
pub(crate) fn parse_developer(input: &str, developer_id: &str) -> Result<Option<Developer>> {
    let data = match parser::parse_rpc_response(input, "Ws7gDc", "developer") {
        Err(Error::RpcStatus { code: 5, .. }) => return Ok(None),
        data => data?,
    };
    // An answer for an application has its record at index 2 instead.
    let record = parser::at(&data, &[1, 12])
        .ok_or_else(|| Error::unexpected("developer", "missing developer record"))?;
    let name = parser::nonempty_text(record, &[4, 0])
        .ok_or_else(|| Error::unexpected("developer", "developer name is missing"))?;
    Ok(Some(Developer {
        developer_id: developer_id.to_owned(),
        name,
        store_url: developer_store_url(developer_id),
        website: parser::url(record, &[0, 0, 5, 2]),
        description: parser::plain_text(record, &[5, 1, 1]),
        icon_url: parser::url(record, &[2, 0, 3, 2]),
        header_image_url: parser::url(record, &[1, 0, 3, 2]),
    }))
}

fn developer_store_url(developer_id: &str) -> Url {
    Url::parse(&format!(
        "https://play.google.com/store/apps/dev?id={developer_id}"
    ))
    .expect("validated developer ID always creates a valid URL")
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_developer.rs"]
mod tests;
