use serde::{Deserialize, Serialize};

/// Fingerprints of a certificate that signs the installed application.
///
/// Both are lowercase hexadecimal text without separators, as `apksigner`
/// prints them.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SigningCertificate {
    /// SHA-1 fingerprint, 40 characters.
    pub sha1: String,
    /// SHA-256 fingerprint, 64 characters.
    pub sha256: String,
}
