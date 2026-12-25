use std::fmt::Write as _;

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::Value;

use crate::{SigningCertificate, parser};

/// Reads the certificates that sign the packages of an application record.
pub(crate) fn signing_certificates(record: &Value) -> Vec<SigningCertificate> {
    parser::items(record, &[71, 0])
        .iter()
        .filter_map(|certificate| {
            Some(SigningCertificate {
                sha1: fingerprint(certificate, 0, 20)?,
                sha256: fingerprint(certificate, 1, 32)?,
            })
        })
        .collect()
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
