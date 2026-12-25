use serde::{Deserialize, Serialize};
use url::Url;

use super::{DeviceType, RatingHistogram};

/// What a listing shows on one type of device.
///
/// The rating fields are empty when Google has no rating for the device type.
/// Google Play then shows the rating of phones, televisions, or cars, which their
/// own entries have.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DeviceDetails {
    /// Type of device.
    pub device: DeviceType,
    /// Average rating by users of the device type.
    pub score: Option<f64>,
    /// Number of ratings by users of the device type.
    pub ratings: Option<u64>,
    /// Number of written reviews by users of the device type.
    pub reviews: Option<u64>,
    /// Ratings by star value.
    pub histogram: Option<RatingHistogram>,
    /// Screenshots that Google Play shows on the device type. Without
    /// screenshots made for it, they are those of a similar type, and Google
    /// does not mark that.
    pub screenshot_urls: Vec<Url>,
    /// Features of the application that Google Play points out on the device
    /// type, in a fixed order. Google leaves some of them out of a part of its
    /// answers, so one missing feature proves nothing.
    pub integrations: Vec<DeviceIntegration>,
}

/// Feature that connects an application with a device or its system.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DeviceIntegration {
    /// Kind of feature.
    pub kind: IntegrationKind,
    /// Localized name, for example `Android Auto`.
    pub name: String,
}

/// Kind of a [`DeviceIntegration`].
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum IntegrationKind {
    /// Complications, which are small displays on a watch face.
    Complications,
    /// Widgets on the home screen.
    Widgets,
    /// Use on the display of a car through Android Auto.
    AndroidAuto,
    /// Controllers of an XR headset, which the application can do without.
    OptionalControllers,
    /// Play with a gamepad.
    Gamepad,
    /// Exchange of data with Health Connect.
    HealthConnect,
    /// Use with smart glasses.
    Glasses,
    /// Widgets on a watch.
    WatchWidgets,
    /// Use with a keyboard and a trackpad.
    Keyboard,
    /// A feature that this version does not know.
    #[serde(other)]
    Unknown,
}
