use serde::{Deserialize, Serialize};

/// Legal identity of a developer, which can be a person or a company.
///
/// Google Play shows it in the contact details of a listing.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DeveloperLegalInfo {
    /// Legal name, which often differs from the developer name of the listing.
    pub name: String,
    /// Email address for legal matters.
    pub email: Option<String>,
    /// Postal address, usually on several lines.
    pub address: Option<String>,
    /// Phone number.
    pub phone: Option<String>,
}
