use serde::{Deserialize, Serialize};

/// Permissions of an application that Google Play lists under one heading.
///
/// Google groups and words the permissions for users. It does not send the
/// names of the Android permissions.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PermissionGroup {
    /// Localized heading, for example `Location`. `None` for the permissions
    /// that Google lists without a heading.
    pub name: Option<String>,
    /// Identifier of the group that does not depend on the locale, for example
    /// `location_on`. Google names the icon of the group with it.
    pub key: Option<String>,
    /// Localized descriptions of the permissions.
    pub permissions: Vec<String>,
}
