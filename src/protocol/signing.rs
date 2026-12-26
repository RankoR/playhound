use std::fmt::Write as _;

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::Value;

use crate::{SigningCertificate, parser};

/// Reads the certificates that sign the packages of an application record.
///
/// An entry can hold the chain of a certificate: its own digests come first, and
/// those of its issuers follow. The issuers sign no package, so only the first
/// digests count.
///
/// Returns `None` unless there is a certificate and all of them are readable. A
/// part of the list would look like the whole one.
pub(crate) fn signing_certificates(record: &Value) -> Option<Vec<SigningCertificate>> {
    parser::items(record, &[71, 0])
        .iter()
        .map(|certificate| {
            Some(SigningCertificate {
                sha1: fingerprint(certificate, 0, 20)?,
                sha256: fingerprint(certificate, 1, 32)?,
            })
        })
        .collect::<Option<Vec<_>>>()
        .filter(|certificates| !certificates.is_empty())
}

/// Turns a digest from unpadded URL-safe Base64 into hexadecimal text.
fn fingerprint(certificate: &Value, index: usize, length: usize) -> Option<String> {
    let digest = BASE64_URL_SAFE_NO_PAD
        .decode(parser::text(certificate, &[index, 0, 0])?)
        .ok()
        .filter(|digest| digest.len() == length)?;
    Some(digest.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    }))
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_signing.rs"]
mod tests;
