use serde_json::json;

use super::*;
use crate::test_support::fixtures::{set_path, signing_certificate};

fn parse(certificates: Value) -> Vec<SigningCertificate> {
    let mut record = json!([]);
    set_path(&mut record, &[71, 0], certificates);
    signing_certificates(&record)
}

#[test]
fn reads_fingerprints_as_hexadecimal_text() {
    let certificates = parse(json!([signing_certificate(), signing_certificate()]));
    assert_eq!(certificates.len(), 2);
    assert_eq!(certificates[0].sha1, format!("{}ff", "00".repeat(19)));
    assert_eq!(certificates[0].sha256, "ab".repeat(32));
}

#[test]
fn skips_values_that_are_no_digest() {
    let mut short = signing_certificate();
    set_path(&mut short, &[1, 0, 0], json!("AAAA"));
    let mut other = signing_certificate();
    set_path(&mut other, &[0, 0, 0], json!("not a digest"));
    let sha1_only = json!([signing_certificate()[0]]);
    assert_eq!(parse(json!([short, other, sha1_only, null])), []);
    assert_eq!(parse(Value::Null), []);
}
