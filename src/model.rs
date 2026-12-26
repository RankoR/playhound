use std::{fmt, str::FromStr};

use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use url::Url;

use crate::{Error, Result};

mod compatibility;
mod data_safety;
mod devices;
mod labels;
mod legal;
mod permissions;
mod signing;

pub use compatibility::{PcVersion, SystemRequirement, WearOsSupport};
pub use data_safety::{DataCategory, DataPurpose, DataSafety, DataType, DeclaredData};
pub use devices::{DeviceDetails, DeviceIntegration, IntegrationKind};
pub use labels::{ChartRank, ChildrenAudience, Tag, TeacherNote};
pub use legal::DeveloperLegalInfo;
pub use permissions::PermissionGroup;
pub use signing::SigningCertificate;

macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $value:literal),+ $(,)? }) => {
        #[doc = concat!("A typed ", stringify!($name), " value accepted by Google Play.")]
        $(#[$meta])*
        #[derive(Clone, Debug, Eq, Hash, PartialEq)]
        #[non_exhaustive]
        pub enum $name {
            $(#[doc = concat!("The `", $value, "` wire value.")]
            $variant,)+
            /// A forward-compatible raw value.
            Custom(String),
        }

        impl $name {
            /// Returns the wire-format value.
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $value,)+
                    Self::Custom(value) => value,
                }
            }

            /// Creates a custom value, rejecting empty or control-character input.
            ///
            /// # Errors
            ///
            /// Returns an error if the value is empty or contains control characters.
            pub fn custom(value: impl Into<String>) -> Result<Self> {
                let value = value.into();
                if value.trim().is_empty() || value.chars().any(char::is_control) {
                    return Err(Error::invalid(stringify!($name), "value must be nonempty and printable"));
                }
                Ok(Self::Custom(value))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl FromStr for $name {
            type Err = Error;

            fn from_str(value: &str) -> Result<Self> {
                Ok(match value {
                    $($value => Self::$variant,)+
                    other => Self::custom(other)?,
                })
            }
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
            where S: Serializer {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
            where D: Deserializer<'de> {
                let value = String::deserialize(deserializer)?;
                value.parse().map_err(de::Error::custom)
            }
        }
    };
}

/// Validated Google Play application identifier.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AppId(String);

impl AppId {
    /// Validates and creates an application ID.
    ///
    /// # Errors
    ///
    /// Returns an error if the ID is empty or contains whitespace or control characters.
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        if value.is_empty()
            || value.chars().any(char::is_whitespace)
            || value.chars().any(char::is_control)
        {
            return Err(Error::invalid(
                "app_id",
                "must be nonempty and contain no whitespace or control characters",
            ));
        }
        Ok(Self(value))
    }

    /// Returns the application ID as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<AppId> for String {
    fn from(app_id: AppId) -> Self {
        app_id.0
    }
}

impl From<&AppId> for String {
    fn from(app_id: &AppId) -> Self {
        app_id.0.clone()
    }
}

impl FromStr for AppId {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

/// Validated Google Play language code.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Language(String);

impl Language {
    /// Creates a normalized language code.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is not a nonempty BCP-47-style code.
    pub fn new(value: impl AsRef<str>) -> Result<Self> {
        let value = value.as_ref().trim().to_ascii_lowercase();
        let valid = !value.is_empty()
            && value.len() <= 35
            && value
                .split('-')
                .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric()));
        if !valid {
            return Err(Error::invalid(
                "language",
                "must be a BCP-47-style language code",
            ));
        }
        Ok(Self(value))
    }
    /// Returns the wire value.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Validated two-letter country code.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Country(String);

impl Country {
    /// Creates a normalized country code.
    ///
    /// # Errors
    ///
    /// Returns an error unless the input contains exactly two ASCII letters.
    pub fn new(value: impl AsRef<str>) -> Result<Self> {
        let value = value.as_ref().trim().to_ascii_lowercase();
        if value.len() != 2 || !value.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(Error::invalid(
                "country",
                "must contain exactly two ASCII letters",
            ));
        }
        Ok(Self(value))
    }
    /// Returns the wire value.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Language and country used for localized Google Play responses.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Locale {
    /// Response language.
    pub language: Language,
    /// Store country.
    pub country: Country,
}

impl Locale {
    /// Creates a validated locale.
    ///
    /// # Errors
    ///
    /// Returns an error when either locale component is invalid.
    pub fn new(language: impl AsRef<str>, country: impl AsRef<str>) -> Result<Self> {
        Ok(Self {
            language: Language::new(language)?,
            country: Country::new(country)?,
        })
    }
}

impl Default for Locale {
    fn default() -> Self {
        Self {
            language: Language("en".into()),
            country: Country("us".into()),
        }
    }
}

/// Price filter for search operations.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceFilter {
    /// Return free and paid applications.
    #[default]
    All,
    /// Return only applications available at no cost.
    Free,
    /// Return only paid applications.
    Paid,
}

string_enum!(Collection {
    TopFree => "topselling_free",
    TopPaid => "topselling_paid",
    TopGrossing => "topgrossing",
    TopNewFree => "topselling_new_free",
    TopNewPaid => "topselling_new_paid",
    Trending => "movers_shakers",
});

string_enum!(Category {
    Game => "GAME", Family => "FAMILY", Application => "APPLICATION",
    AndroidWear => "ANDROID_WEAR", ArtAndDesign => "ART_AND_DESIGN",
    AutoAndVehicles => "AUTO_AND_VEHICLES", Beauty => "BEAUTY",
    BooksAndReference => "BOOKS_AND_REFERENCE", Business => "BUSINESS",
    Comics => "COMICS", Communication => "COMMUNICATION", Dating => "DATING",
    Education => "EDUCATION", Entertainment => "ENTERTAINMENT", Events => "EVENTS",
    Finance => "FINANCE", FoodAndDrink => "FOOD_AND_DRINK",
    HealthAndFitness => "HEALTH_AND_FITNESS", HouseAndHome => "HOUSE_AND_HOME",
    LibrariesAndDemo => "LIBRARIES_AND_DEMO", Lifestyle => "LIFESTYLE",
    MapsAndNavigation => "MAPS_AND_NAVIGATION", Medical => "MEDICAL",
    MusicAndAudio => "MUSIC_AND_AUDIO", NewsAndMagazines => "NEWS_AND_MAGAZINES",
    Parenting => "PARENTING", Personalization => "PERSONALIZATION",
    Photography => "PHOTOGRAPHY", Productivity => "PRODUCTIVITY", Shopping => "SHOPPING",
    Social => "SOCIAL", Sports => "SPORTS", Tools => "TOOLS",
    TravelAndLocal => "TRAVEL_AND_LOCAL", VideoPlayers => "VIDEO_PLAYERS",
    WatchFace => "WATCH_FACE", Weather => "WEATHER", GameAction => "GAME_ACTION",
    GameAdventure => "GAME_ADVENTURE", GameArcade => "GAME_ARCADE", GameBoard => "GAME_BOARD",
    GameCard => "GAME_CARD", GameCasino => "GAME_CASINO", GameCasual => "GAME_CASUAL",
    GameEducational => "GAME_EDUCATIONAL", GameMusic => "GAME_MUSIC",
    GamePuzzle => "GAME_PUZZLE", GameRacing => "GAME_RACING",
    GameRolePlaying => "GAME_ROLE_PLAYING", GameSimulation => "GAME_SIMULATION",
    GameSports => "GAME_SPORTS", GameStrategy => "GAME_STRATEGY",
    GameTrivia => "GAME_TRIVIA", GameWord => "GAME_WORD",
    FamilyAction => "FAMILY_ACTION", FamilyBrainGames => "FAMILY_BRAINGAMES",
    FamilyCreate => "FAMILY_CREATE", FamilyEducation => "FAMILY_EDUCATION",
    FamilyMusicVideo => "FAMILY_MUSICVIDEO", FamilyPretend => "FAMILY_PRETEND",
    AndroidAuto => "ANDROID_AUTO_PROJECTED",
});

/// Optional child age range for list requests.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgeRange {
    /// Content intended for children aged five and under.
    FiveAndUnder,
    /// Content intended for children aged six through eight.
    SixToEight,
    /// Content intended for children aged nine through twelve.
    NineAndUp,
}

impl AgeRange {
    pub(crate) const fn wire_value(self) -> u8 {
        match self {
            Self::FiveAndUnder => 2,
            Self::SixToEight => 3,
            Self::NineAndUp => 4,
        }
    }

    pub(crate) const fn from_wire(value: u64) -> Option<Self> {
        match value {
            2 => Some(Self::FiveAndUnder),
            3 => Some(Self::SixToEight),
            4 => Some(Self::NineAndUp),
            _ => None,
        }
    }
}

/// Review ordering.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewSort {
    /// Most recent reviews first.
    #[default]
    Newest,
    /// Reviews ordered by rating.
    Rating,
    /// Most helpful reviews first.
    Helpfulness,
}

impl ReviewSort {
    pub(crate) const fn wire_value(self) -> u8 {
        match self {
            Self::Newest => 2,
            Self::Rating => 3,
            Self::Helpfulness => 1,
        }
    }
}

/// Exact price representation used by Google Play.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Money {
    /// Millionths of a currency unit.
    pub micros: i64,
    /// ISO-style currency code when provided.
    pub currency: Option<String>,
    /// Localized price text when provided.
    pub formatted: Option<String>,
}

impl Money {
    /// Creates an exact price from integer micros and optional display metadata.
    #[must_use]
    pub fn new(micros: i64, currency: Option<String>, formatted: Option<String>) -> Self {
        Self {
            micros,
            currency,
            formatted,
        }
    }

    /// Returns an approximate major-unit value for display only.
    #[allow(clippy::cast_precision_loss)]
    pub fn as_major_units(&self) -> f64 {
        self.micros as f64 / 1_000_000.0
    }
    /// Returns whether the exact price is zero.
    pub const fn is_free(&self) -> bool {
        self.micros == 0
    }
}

/// Rating counts by star value.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RatingHistogram {
    /// Number of one-star ratings.
    pub one_star: u64,
    /// Number of two-star ratings.
    pub two_star: u64,
    /// Number of three-star ratings.
    pub three_star: u64,
    /// Number of four-star ratings.
    pub four_star: u64,
    /// Number of five-star ratings.
    pub five_star: u64,
}

/// Whether an application can be installed in the requested country.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Availability {
    /// The application can be installed or bought.
    Available,
    /// The application is announced and accepts pre-registrations.
    PreRegistration,
    /// The listing exists, but the application is not offered.
    Unavailable,
}

/// Summary information returned by search, list, and promotion operations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AppOverview {
    /// Application package identifier.
    pub app_id: AppId,
    /// Localized application title.
    pub title: String,
    /// Canonical Google Play details URL assembled by PlayHound.
    pub store_url: Url,
    /// Application icon URL, when present.
    pub icon_url: Option<Url>,
    /// Localized developer name, when present.
    pub developer: Option<String>,
    /// Numeric Google Play developer identifier, when present.
    ///
    /// Google omits it from all of these results, except from the featured
    /// result of the search page that serves as a fallback.
    pub developer_id: Option<String>,
    /// Numeric average score in the requested country, when present.
    pub score: Option<f64>,
    /// Localized score text, when present.
    pub score_text: Option<String>,
    /// Exact price and display metadata, when present.
    pub price: Option<Money>,
    /// Whether the application costs nothing at the moment, when determinable.
    ///
    /// This includes a paid application with a discount of 100 percent; see
    /// [`sale`](Self::sale).
    pub is_free: Option<bool>,
    /// Localized short summary, when present.
    ///
    /// Google omits it from all of these results, except from the featured
    /// result of the search page that serves as a fallback.
    pub summary: Option<String>,
    /// Plain-text full description, when present.
    ///
    /// Application details hold Google's translation when the developer has no
    /// text in the requested language. Search, list, and promotion results hold
    /// the text of the developer, which may be in another language; only the
    /// featured result of the fallback search page is like the details.
    pub description: Option<String>,
    /// Description markup returned by Google Play, when present.
    pub description_html: Option<String>,
    /// Localized genre name, when present.
    pub genre: Option<String>,
    /// Localized install-count text, when present.
    pub installs_text: Option<String>,
    /// Localized content-rating label, when present.
    pub content_rating: Option<String>,
    /// Header artwork URL, when present.
    pub header_image_url: Option<Url>,
    /// Screenshot URLs in listing order, for all device types together. In the
    /// results of some promotions, Google repeats a few of them at the end.
    #[serde(default)]
    pub screenshot_urls: Vec<Url>,
    /// Promotional video URL, when present.
    pub video_url: Option<Url>,
    /// Running price reduction, when there is one.
    pub sale: Option<Sale>,
    /// Localized price range of in-app products, for example
    /// `$0.99 - $99.99 per item`, when Google shows one.
    pub in_app_price_range: Option<String>,
    /// Whether Google Play Pass includes the application in the requested
    /// country.
    pub in_play_pass: Option<bool>,
}

/// A running reduction of the price of an application.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Sale {
    /// Price before the reduction.
    pub original_price: Money,
    /// Reduction in percent as Google shows it. Google leaves it out for some
    /// sales; the two prices tell it then.
    pub discount_percent: Option<u8>,
    /// End of the sale.
    pub ends: Option<Timestamp>,
}

/// Origin of a description that Google translated by machine.
///
/// Google detects the original language itself and can be wrong: the original
/// may already be in the requested language and equal the translation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DescriptionTranslation {
    /// Name of the language that Google reports for the original text, written
    /// in the requested language, for example `German (Germany)`.
    pub source_language: Option<String>,
    /// Name of the language of the translation, in the same form.
    pub target_language: Option<String>,
    /// Plain-text description by the developer.
    pub original_description: Option<String>,
    /// Description markup by the developer.
    pub original_description_html: Option<String>,
}

/// Complete application metadata.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AppDetails {
    #[serde(flatten)]
    /// Fields shared with search and collection results.
    pub overview: AppOverview,
    /// Set when `overview.description` is a machine translation by Google, with
    /// the text the developer wrote.
    ///
    /// Google may translate `overview.summary` in the same way, without a mark.
    pub description_translation: Option<DescriptionTranslation>,
    /// Lower bound of the install count.
    pub min_installs: Option<u64>,
    /// Upper estimate of the install count.
    pub max_installs: Option<u64>,
    /// Total rating count over all countries.
    pub ratings: Option<u64>,
    /// Written-review count in the requested country.
    pub reviews: Option<u64>,
    /// Rating distribution by star value in the requested country.
    ///
    /// Google scales the national distribution to the global rating count.
    pub histogram: Option<RatingHistogram>,
    /// Whether the application can be installed in the requested country.
    ///
    /// This is `Some(false)` for an application in pre-registration, and `None`
    /// when [`availability`](Self::availability) is `None`.
    pub available: Option<bool>,
    /// Installation status in the requested country.
    ///
    /// This is `None` when Google sends no status or one that this version does
    /// not know.
    pub availability: Option<Availability>,
    /// Whether the listing declares in-app purchases.
    pub offers_in_app_purchases: Option<bool>,
    /// Whether the listing declares that the application shows ads.
    pub contains_ads: Option<bool>,
    /// Required Android version text.
    pub android_version: Option<String>,
    /// Google Play page of the developer.
    pub developer_url: Option<Url>,
    /// Developer contact email.
    pub developer_email: Option<String>,
    /// Developer website URL.
    pub developer_website: Option<Url>,
    /// Developer postal address.
    pub developer_address: Option<String>,
    /// Privacy-policy URL.
    pub privacy_policy: Option<Url>,
    /// Google Play genre identifier.
    pub genre_id: Option<String>,
    /// Localized original release date.
    pub released: Option<String>,
    /// Last-update instant.
    pub updated: Option<Timestamp>,
    /// Current version text.
    pub version: Option<String>,
    /// Localized release notes.
    pub recent_changes: Option<String>,
    /// Additional listing comments, when supplied.
    pub comments: Vec<String>,
    /// Data-safety declaration, when the developer made one. Never set when
    /// [`from_web_page`](Self::from_web_page) is `true`.
    pub data_safety: Option<DataSafety>,
    /// Permissions in the groups that Google Play shows. Empty when the
    /// application needs none, and for the few that Google sends no list for.
    #[serde(default)]
    pub permissions: Vec<PermissionGroup>,
    /// Certificates that sign the installed application. The list is never
    /// empty, and it holds every signer that Google sent, without its issuers.
    ///
    /// `None` means unknown, not unsigned. It is always `None` when
    /// [`from_web_page`](Self::from_web_page) is `true`. Otherwise Google sent
    /// no certificates, or at least one that PlayHound cannot read. That almost
    /// certainly means that Google changed the format: on 26 December 2026 all
    /// of 29,186 checked applications had fingerprints, including those that
    /// cannot be installed.
    ///
    /// With more than one certificate, it is not known whether a package has all
    /// of them or only one. A list in JSON stored by version 0.3.0 can lack
    /// certificates that were unreadable.
    #[serde(default, deserialize_with = "signing::nonempty")]
    pub signing_certificates: Option<Vec<SigningCertificate>>,
    /// API level that the application targets, for example `36`. `None` when
    /// Google sends no data about the version, as for many applications in
    /// pre-registration.
    #[serde(default)]
    pub target_sdk: Option<u32>,
    /// Lowest API level that the application runs on. `None` when it varies
    /// with the device or when Google sends no data about the version.
    /// [`android_version`](Self::android_version) is the same limit as text.
    #[serde(default)]
    pub min_sdk: Option<u32>,
    /// Countries where the developer offers the application, whatever country
    /// the request is for. Always empty when
    /// [`from_web_page`](Self::from_web_page) is `true`.
    #[serde(default)]
    pub countries: Vec<Country>,
    /// Support for watches, when there is any. Never set when
    /// [`from_web_page`](Self::from_web_page) is `true`.
    #[serde(default)]
    pub wear_os: Option<WearOsSupport>,
    /// Version for computers that Google Play offers in the requested country.
    /// `None` when there is none, or when it is not offered there.
    #[serde(default)]
    pub pc_version: Option<PcVersion>,
    /// Position in a chart of the requested country, for the applications where
    /// Google Play shows one.
    #[serde(default)]
    pub chart_rank: Option<ChartRank>,
    /// Tags in listing order. Google Play gives them to games only, and not to
    /// all of them.
    #[serde(default)]
    pub tags: Vec<Tag>,
    /// Localized reasons for the content rating, for example
    /// `Violence, Blood`.
    #[serde(default)]
    pub content_descriptors: Option<String>,
    /// Localized interactive elements, for example
    /// `Users Interact, In-App Purchases`.
    #[serde(default)]
    pub interactive_elements: Option<String>,
    /// Ages and teacher approval, when children are an audience of the
    /// application.
    #[serde(default)]
    pub children: Option<ChildrenAudience>,
    /// Whether the listing has the badge for applications of a government.
    #[serde(default)]
    pub is_government: Option<bool>,
    /// Developer contact phone number.
    #[serde(default)]
    pub developer_phone: Option<String>,
    /// Legal identity of the developer. Its address is the same as
    /// [`developer_address`](Self::developer_address) unless Google sends
    /// another contact address.
    #[serde(default)]
    pub developer_legal: Option<DeveloperLegalInfo>,
    /// Whether the details come from the page of the website.
    ///
    /// PlayHound reads that page when Google refuses the details call. The page
    /// lacks some of the data; the documentation of these fields says so. JSON
    /// from PlayHound 0.2.0 has neither these fields nor this mark.
    #[serde(default)]
    pub from_web_page: bool,
}

/// Developer response to a user review.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DeveloperReply {
    /// Reply text.
    pub text: String,
    /// Reply instant.
    pub date: Option<Timestamp>,
    /// Name of the developer who replied, when present.
    pub author_name: Option<String>,
}

/// A normalized Google Play review.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Review {
    /// Stable review identifier supplied by Google Play.
    pub id: String,
    /// Display name of the reviewer.
    pub user_name: String,
    /// Reviewer avatar URL.
    pub user_image_url: Option<Url>,
    /// Instant of the last edit, or of the creation of an unedited review.
    pub date: Option<Timestamp>,
    /// Star score from one through five.
    pub score: u8,
    /// Review title. Google keeps one for few reviews.
    pub title: Option<String>,
    /// Review body.
    pub text: Option<String>,
    /// Developer response, when present.
    pub developer_reply: Option<DeveloperReply>,
    /// Application version associated with the review.
    pub app_version: Option<String>,
    /// Helpful-vote count.
    pub thumbs_up: Option<u64>,
    /// Kind of device the reviewer used.
    ///
    /// This is `None` when Google sends no device or one that this version does
    /// not know.
    pub device_type: Option<DeviceType>,
    /// Whether Google marks the review as edited after its creation.
    ///
    /// The mark is not complete: a review without it can have earlier versions
    /// too. [`Client::review_history`](crate::Client::review_history) finds
    /// them.
    #[serde(default)]
    pub edited: bool,
    /// Answers to the questions that Google asks next to a review. Empty when
    /// the reviewer answered none.
    #[serde(default)]
    pub answers: Vec<ReviewAnswer>,
}

/// Opaque continuation token.
#[derive(Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PageToken(String);

impl PageToken {
    /// Creates a nonempty token.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty token.
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        if value.is_empty() {
            return Err(Error::invalid("page_token", "must not be empty"));
        }
        Ok(Self(value))
    }
    /// Exposes the token for a subsequent request.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PageToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PageToken(len={})", self.0.len())
    }
}

/// One page of results and its continuation token.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Page<T> {
    /// Results in this page.
    pub items: Vec<T>,
    /// Opaque token for the next page, if one exists.
    pub next_page_token: Option<PageToken>,
}

/// Group of applications that Google Play shows with an application.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AppCluster {
    /// Applications or games that Google considers similar.
    #[default]
    Similar,
    /// Other applications of the same developer.
    SameDeveloper,
}

/// Public profile of a developer who has a branded page on Google Play.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Developer {
    /// Numeric Google Play developer identifier.
    pub developer_id: String,
    /// Developer name.
    pub name: String,
    /// Google Play page of the developer, assembled by PlayHound.
    pub store_url: Url,
    /// Developer website URL, when present.
    pub website: Option<Url>,
    /// Plain-text description by the developer, when present. Google does not
    /// translate it.
    pub description: Option<String>,
    /// Developer icon URL, when present.
    pub icon_url: Option<Url>,
    /// Header artwork URL, when present.
    pub header_image_url: Option<Url>,
}

/// Kind of Android device.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DeviceType {
    /// Phone.
    Phone,
    /// Tablet.
    Tablet,
    /// Watch with Wear OS.
    Watch,
    /// Chromebook.
    Chromebook,
    /// Television with Android TV or Google TV.
    Tv,
    /// Car with Android Automotive.
    Car,
    /// Windows computer with Google Play Games on PC.
    Pc,
    /// Headset or glasses with Android XR.
    Xr,
}

/// Review filter by the general opinion of the reviewer.
///
/// Google leaves many reviews out of both groups, mostly short ones. Use
/// [`ReviewQuery::score`](crate::ReviewQuery::score) to get every review with a
/// given score.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ReviewSentiment {
    /// A selection of reviews with four or five stars.
    Positive,
    /// A selection of reviews with one to three stars.
    Critical,
}

/// Answer of a reviewer to one question of Google about the application.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ReviewAnswer {
    /// Google's key of the question, for example `vaf_app_quality_performance`.
    ///
    /// Google does not send the text of the question.
    pub question: String,
    /// The answer. This is `None` when Google sends the question alone or an
    /// answer that this version does not know.
    pub answer: Option<AnswerValue>,
}

/// Value of a [`ReviewAnswer`].
///
/// Google sends numbers without labels. The meaning of the first three values
/// follows from how they go together with the review scores.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AnswerValue {
    /// Yes.
    Yes,
    /// No.
    No,
    /// Not sure.
    NotSure,
    /// A rating from one, the worst, through five.
    Rating(u8),
}

/// The state of a review after its creation or after one of its edits.
///
/// Google sends no developer replies and no helpful votes with a version.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ReviewVersion {
    /// Instant of the creation or edit.
    ///
    /// Google sends about half of the histories without dates. Then only the
    /// current version has one, and not even that one when Google does not
    /// return the review itself.
    pub date: Option<Timestamp>,
    /// Star score from one through five.
    pub score: u8,
    /// Review title. Google keeps one for few reviews.
    pub title: Option<String>,
    /// Review body. This is `None` for a version that has only a score.
    pub text: Option<String>,
    /// Application version associated with this version of the review.
    pub app_version: Option<String>,
    /// Kind of device the reviewer used, as in [`Review::device_type`].
    pub device_type: Option<DeviceType>,
    /// Answers to Google's questions, as in [`Review::answers`].
    #[serde(default)]
    pub answers: Vec<ReviewAnswer>,
}

impl From<Review> for ReviewVersion {
    fn from(review: Review) -> Self {
        Self {
            date: review.date,
            score: review.score,
            title: review.title,
            text: review.text,
            app_version: review.app_version,
            device_type: review.device_type,
            answers: review.answers,
        }
    }
}

/// One file of the sitemaps that Google Play publishes for crawlers.
///
/// The value is the address of the file. Only a file in the sitemap directory
/// of Google Play is valid, so a changed index or a stored value cannot send
/// the client anywhere else.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct SitemapFile(String);

impl SitemapFile {
    /// Validates the address of a sitemap file, as `Client::sitemap_index` returns it.
    ///
    /// # Errors
    ///
    /// Returns an error unless the address is
    /// `https://play.google.com/sitemaps/<name>.xml.gz`.
    pub fn new(url: impl Into<String>) -> Result<Self> {
        let url = url.into();
        if sitemap_path(&url, ".xml.gz").is_none() {
            return Err(Error::invalid(
                "sitemap file",
                "must be https://play.google.com/sitemaps/<name>.xml.gz",
            ));
        }
        Ok(Self(url))
    }

    /// Returns the address of the file.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn path(&self) -> &str {
        &self.0[STORE_ORIGIN.len()..]
    }
}

impl fmt::Display for SitemapFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for SitemapFile {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

impl<'de> Deserialize<'de> for SitemapFile {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::new(String::deserialize(deserializer)?).map_err(de::Error::custom)
    }
}

const STORE_ORIGIN: &str = "https://play.google.com";

/// Returns the path of a file in the sitemap directory, or `None` for any other address.
pub(crate) fn sitemap_path<'a>(url: &'a str, extension: &str) -> Option<&'a str> {
    let path = url.strip_prefix(STORE_ORIGIN)?;
    let name = path.strip_prefix("/sitemaps/")?.strip_suffix(extension)?;
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    (!name.is_empty() && name.chars().all(plain)).then_some(path)
}

/// Kind of a store page in a sitemap.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SitemapKind {
    /// An application.
    Application,
    /// A game in the store section for Windows computers.
    PcGame,
    /// A book.
    Book,
    /// An audiobook.
    Audiobook,
    /// A series of books or audiobooks.
    Series,
    /// A list of books, such as the volumes of a series.
    BookList,
    /// A person, such as the author of a book.
    Author,
    /// An editorial story about applications.
    Editorial,
    /// An event or offer of an application.
    Event,
    /// A page of a kind that this version does not know.
    Other,
}

/// A store page listed in a sitemap file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SitemapEntry {
    /// Address of the page.
    pub url: Url,
    /// Kind of the page, read from its address.
    pub kind: SitemapKind,
    /// Application ID, for the kinds `Application` and `PcGame`. `None` for
    /// every other kind, and for an address without a valid ID.
    pub app_id: Option<AppId>,
}

/// A category in the menu of the store.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CategoryInfo {
    /// Category identifier. A category that this version does not know is
    /// [`Category::Custom`].
    pub category: Category,
    /// Localized name.
    pub name: String,
    /// [`Category::Game`] for a category of games and [`Category::Family`] for
    /// a theme of the kids category. `None` for these two and for every other
    /// category of applications.
    pub parent: Option<Category>,
}

/// A row of applications on a store page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct HomeRow {
    /// Localized title.
    pub title: String,
    /// Applications in store order, at most 50. Empty when Google sends the row
    /// without any.
    #[serde(default)]
    pub apps: Vec<AppOverview>,
    /// Store page with the full list. `None` when the row has no such page.
    pub more_url: Option<Url>,
}

string_enum!(
    ///
    /// A promotion is a list of applications that Google puts together for the
    /// storefront. The top charts are a [`Collection`].
    ///
    /// Google does not document the identifiers and can drop or rename them at
    /// any time; such a promotion is then an empty list. More of them appear in
    /// links of the form `https://play.google.com/store/apps/collection/<ID>`
    /// on the website and work as a custom value.
    Promotion {
        PreRegistrationGames => "promotion_3000000d51_pre_registration_games",
        EarlyAccessGames => "promotion_30029b2_earlyaccessgames",
        TabletApps => "promotion_beto_tablet_featured_apps",
        ChromebookApps => "promotion_apps_all_chrome_catchall_cluster_09022022",
        WatchApps => "promotion_300309f_wearos_essentials",
        WatchFaces => "promotion_apps_home_wear_category_page_new_and_trending_watch_faces",
        CarStreaming => "promotion_android_auto_embedded_streaming",
        TvGames => "promotion_300177e_ATV_smerch_games",
        PcGames => "promotion_battlestar_featured_games",
    }
);

/// Kind of an [`AppEvent`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AppEventKind {
    /// Something that happens in the application for a limited time.
    Event,
    /// A price reduction or another offer.
    Offer,
    /// New content or functions in the application.
    MajorUpdate,
}

/// An event, offer, or major update that a developer announces on the page of
/// an application.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AppEvent {
    /// Google Play event identifier.
    pub id: String,
    /// Google Play page of the event.
    pub url: Url,
    /// Kind of the event. This is `None` for a kind that this version does not
    /// know.
    pub kind: Option<AppEventKind>,
    /// Localized name of the kind, for example `Major update`, when present.
    pub kind_text: Option<String>,
    /// Localized title.
    pub title: String,
    /// Localized description, when present.
    pub description: Option<String>,
    /// Start, when present. It can be in the future.
    pub start: Option<Timestamp>,
    /// End, when present.
    pub end: Option<Timestamp>,
    /// Image URL, when present.
    pub image_url: Option<Url>,
}

/// A story by the Google Play editors that features an application.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EditorialStory {
    /// Google Play story identifier.
    pub id: String,
    /// Google Play page of the story.
    pub url: Url,
    /// Localized title.
    pub title: String,
    /// Localized subtitle, when present.
    pub subtitle: Option<String>,
    /// Localized name of the section, for example `From the editors`, when
    /// present.
    pub label: Option<String>,
    /// Image URL, when present.
    pub image_url: Option<Url>,
}

#[cfg(test)]
#[path = "../tests/unit/model.rs"]
mod tests;
