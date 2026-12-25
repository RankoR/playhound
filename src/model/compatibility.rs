use serde::{Deserialize, Serialize};

/// Kind of support for watches with Wear OS.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum WearOsSupport {
    /// The application has a version for watches.
    App,
    /// The application is a watch face.
    WatchFace,
}

/// Version of a game for computers.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PcVersion {
    /// Whether the developer offers a build for Windows. Without one, the
    /// Android version runs in Google Play Games on PC.
    pub native: bool,
    /// Localized requirements of the Windows build, in listing order. Always
    /// empty for the Android version.
    pub requirements: Vec<SystemRequirement>,
}

/// One requirement of a [`PcVersion`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SystemRequirement {
    /// Localized component, for example `Graphics card`. Some games list only
    /// values.
    pub name: Option<String>,
    /// What the component has to be, in the words of the developer.
    pub value: String,
}
