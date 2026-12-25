use serde::{Deserialize, Serialize};
use url::Url;

/// Data-safety declaration of a developer.
///
/// Google shows it on the data-safety page of an application. It is a statement
/// by the developer, not a finding by Google.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DataSafety {
    /// Data that the application passes on to other companies.
    pub shared: Vec<DeclaredData>,
    /// Data that the application collects.
    pub collected: Vec<DeclaredData>,
    /// Whether data is encrypted in transit. `None` when the declaration does not
    /// say.
    pub encrypted_in_transit: Option<bool>,
    /// Whether users can ask for the deletion of their data. `None` when the
    /// declaration does not say, or when Google's answer leaves that open.
    pub deletion_on_request: Option<bool>,
    /// Pages where users can ask for the deletion of their account or data.
    pub deletion_urls: Vec<Url>,
    /// Whether the application had an independent security review.
    pub independent_security_review: bool,
}

/// One type of data in a [`DataSafety`] declaration.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DeclaredData {
    /// Category that Google puts the data type in.
    pub category: DataCategory,
    /// Type of data.
    pub data_type: DataType,
    /// Declared purposes.
    pub purposes: Vec<DataPurpose>,
    /// Whether users can choose not to provide the data. `None` for shared data,
    /// where developers do not declare it.
    pub optional: Option<bool>,
}

/// Defines an enum of numeric wire codes. A code that is not listed becomes
/// `Unknown`, and so does an unknown name in JSON.
macro_rules! code_enum {
    ($(#[$meta:meta])* $name:ident($code:ty) { $($(#[$doc:meta])+ $variant:ident = $value:pat),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        #[non_exhaustive]
        pub enum $name {
            $($(#[$doc])+ $variant,)+
            /// A value that this version does not know.
            #[serde(other)]
            Unknown,
        }

        impl $name {
            pub(crate) fn from_code(code: $code) -> Self {
                match code {
                    $($value => Self::$variant,)+
                    _ => Self::Unknown,
                }
            }
        }
    };
}

code_enum! {
    /// Category of declared data.
    DataCategory(u64) {
        /// Personal information.
        PersonalInfo = 1,
        /// Financial information.
        FinancialInfo = 2,
        /// Location.
        Location = 3,
        /// Messages.
        Messages = 4,
        /// Photos and videos.
        PhotosAndVideos = 5,
        /// Audio.
        Audio = 6,
        /// Files and documents.
        FilesAndDocs = 7,
        /// Health and fitness.
        HealthAndFitness = 8,
        /// Contacts.
        Contacts = 9,
        /// Calendar.
        Calendar = 10,
        /// Device or other identifiers.
        DeviceOrOtherIds = 12,
        /// Application information and performance.
        AppInfoAndPerformance = 13,
        /// Activity in applications.
        AppActivity = 14,
        /// Web browsing.
        WebBrowsing = 15,
    }
}

code_enum! {
    /// Type of declared data. The codes are pairs of category and type.
    DataType((u64, u64)) {
        /// Name of the user.
        Name = (1, 1),
        /// Email address.
        EmailAddress = (1, 2),
        /// Postal address.
        Address = (1, 3),
        /// Phone number.
        PhoneNumber = (1, 4),
        /// Race and ethnicity.
        RaceAndEthnicity = (1, 7),
        /// Political or religious beliefs.
        PoliticalOrReligiousBeliefs = (1, 9),
        /// Sexual orientation.
        SexualOrientation = (1, 10),
        /// Other personal information.
        OtherPersonalInfo = (1, 11),
        /// User identifiers.
        UserIds = (1, 12),
        /// Payment information of the user.
        PaymentInfo = (2, 1),
        /// Purchase history.
        PurchaseHistory = (2, 2),
        /// Credit score.
        CreditScore = (2, 4),
        /// Other financial information.
        OtherFinancialInfo = (2, 5),
        /// Approximate location.
        ApproximateLocation = (3, 1),
        /// Precise location.
        PreciseLocation = (3, 2),
        /// Emails.
        Emails = (4, 1),
        /// SMS or MMS messages.
        SmsOrMms = (4, 2),
        /// Other messages inside the application.
        OtherInAppMessages = (4, 3),
        /// Photos.
        Photos = (5, 1),
        /// Videos.
        Videos = (5, 2),
        /// Voice or sound recordings.
        VoiceOrSoundRecordings = (6, 1),
        /// Music files.
        MusicFiles = (6, 2),
        /// Other audio files.
        OtherAudioFiles = (6, 3),
        /// Files and documents.
        FilesAndDocs = (7, 1),
        /// Health information.
        HealthInfo = (8, 1),
        /// Fitness information.
        FitnessInfo = (8, 2),
        /// Contacts.
        Contacts = (9, 1),
        /// Calendar events.
        CalendarEvents = (10, 1),
        /// Device or other identifiers.
        DeviceOrOtherIds = (12, 3),
        /// Crash logs.
        CrashLogs = (13, 1),
        /// Diagnostics.
        Diagnostics = (13, 2),
        /// Other performance data.
        OtherPerformanceData = (13, 3),
        /// Other content that users create.
        OtherUserContent = (14, 4),
        /// Other actions in the application.
        OtherActions = (14, 5),
        /// Interactions with the application.
        AppInteractions = (14, 6),
        /// Search history inside the application.
        InAppSearchHistory = (14, 7),
        /// Installed applications.
        InstalledApps = (14, 8),
        /// Web browsing history.
        WebBrowsingHistory = (15, 1),
    }
}

code_enum! {
    /// Purpose of data collection or sharing.
    DataPurpose(u64) {
        /// Functions of the application.
        AppFunctionality = 1,
        /// Analytics.
        Analytics = 2,
        /// Messages from the developer.
        DeveloperCommunications = 3,
        /// Fraud prevention, security, and compliance.
        FraudPreventionSecurityAndCompliance = 4,
        /// Advertising or marketing.
        AdvertisingOrMarketing = 5,
        /// Personalization.
        Personalization = 6,
        /// Account management.
        AccountManagement = 7,
    }
}
