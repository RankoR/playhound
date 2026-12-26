use serde_json::json;

use super::*;
use crate::test_support::fixtures::{app_root, fold_tail, set_path, signing_certificate};

fn parse(certificates: Value) -> Option<Vec<SigningCertificate>> {
    let mut record = json!([]);
    set_path(&mut record, &[71, 0], certificates);
    signing_certificates(&record)
}

/// Makes a certificate with another digest at an index: 0 is SHA-1, 1 is SHA-256.
fn with_digest(index: usize, digest: Value) -> Value {
    let mut certificate = signing_certificate();
    set_path(&mut certificate, &[index, 0, 0], digest);
    certificate
}

#[test]
fn reads_fingerprints_as_hexadecimal_text() {
    let certificates = parse(json!([signing_certificate()])).unwrap();
    assert_eq!(certificates.len(), 1);
    assert_eq!(certificates[0].sha1, format!("{}ff", "00".repeat(19)));
    assert_eq!(certificates[0].sha256, "ab".repeat(32));
}

#[test]
fn keeps_all_certificates_in_order() {
    let other = with_digest(0, json!("AAAAAAAAAAAAAAAAAAAAAAAAAAA"));
    let certificates = parse(json!([signing_certificate(), other])).unwrap();
    assert_eq!(certificates.len(), 2);
    assert_eq!(certificates[0].sha1, format!("{}ff", "00".repeat(19)));
    assert_eq!(certificates[1].sha1, "00".repeat(20));
}

#[test]
fn issuers_in_the_chain_of_a_certificate_are_no_signers() {
    let mut chain = signing_certificate();
    set_path(&mut chain, &[0, 1], json!(["AAAAAAAAAAAAAAAAAAAAAAAAAAA"]));
    let issuer = json!(["AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"]);
    set_path(&mut chain, &[1, 1], issuer);
    assert_eq!(parse(json!([chain])), parse(json!([signing_certificate()])));
}

#[test]
fn one_unreadable_certificate_makes_all_unknown() {
    let unreadable = [
        ("no digest", with_digest(0, json!("not a digest"))),
        ("short SHA-1", with_digest(0, json!("AAAA"))),
        ("short SHA-256", with_digest(1, json!("AAAA"))),
        ("no text", with_digest(1, json!(1))),
        ("no SHA-256", json!([signing_certificate()[0]])),
        ("null SHA-256", with_digest(1, Value::Null)),
        ("null", Value::Null),
    ];
    for (name, bad) in unreadable {
        let good = signing_certificate();
        assert_eq!(parse(json!([bad])), None, "{name}");
        assert_eq!(parse(json!([bad, good])), None, "{name} first");
        assert_eq!(parse(json!([good, bad])), None, "{name} last");
    }
}

#[test]
fn missing_certificates_are_unknown() {
    assert_eq!(signing_certificates(&json!([])), None);
    assert_eq!(parse(Value::Null), None);
    assert_eq!(parse(json!([])), None);
    assert_eq!(parse(json!("other")), None);
}

#[test]
fn reads_certificates_of_a_folded_record() {
    let folded = fold_tail(&app_root(), 60);
    assert_eq!(
        signing_certificates(&folded).map(|list| list.len()),
        Some(1)
    );
}
