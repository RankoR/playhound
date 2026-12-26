use serde::{Deserialize, Deserializer, Serialize};

/// Fingerprints of a certificate that signs the installed application.
///
/// Both are lowercase hexadecimal text without separators, as `apksigner`
/// prints them. When the certificate has issuers, they are not listed.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SigningCertificate {
    /// SHA-1 fingerprint, 40 characters.
    pub sha1: String,
    /// SHA-256 fingerprint, 64 characters.
    pub sha256: String,
}

/// Reads an empty list as `None`. Version 0.3.0 wrote it for unknown certificates.
pub(super) fn nonempty<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<SigningCertificate>>, D::Error> {
    let certificates = Option::<Vec<_>>::deserialize(deserializer)?;
    Ok(certificates.filter(|certificates| !certificates.is_empty()))
}
