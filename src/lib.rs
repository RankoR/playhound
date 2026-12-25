#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

mod client;
mod config;
mod error;
mod model;
mod operation;
mod parser;
mod protocol;
mod request;
mod transport;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_support;

#[cfg(feature = "blocking")]
pub mod blocking;

pub use client::{Client, ClientBuilder};
pub use config::{Proxy, RetryPolicy};
pub use error::{Error, ErrorKind, Result};
pub use model::{
    AgeRange, AnswerValue, AppCluster, AppDetails, AppEvent, AppEventKind, AppId, AppOverview,
    Availability, Category, CategoryInfo, ChartRank, ChildrenAudience, Collection, Country,
    DataCategory, DataPurpose, DataSafety, DataType, DeclaredData, DescriptionTranslation,
    Developer, DeveloperLegalInfo, DeveloperReply, DeviceDetails, DeviceIntegration, DeviceType,
    EditorialStory, HomeRow, IntegrationKind, Language, Locale, Money, Page, PageToken, PcVersion,
    PermissionGroup, PriceFilter, Promotion, RatingHistogram, Review, ReviewAnswer,
    ReviewSentiment, ReviewSort, ReviewVersion, Sale, SigningCertificate, SitemapEntry,
    SitemapFile, SitemapKind, SystemRequirement, Tag, TeacherNote, WearOsSupport,
};
pub use request::{
    AppRequest, AppsRequest, DeveloperAppsQuery, DeveloperRequest, HomeQuery, ListQuery,
    PromotionQuery, ReviewQuery, SearchQuery, SimilarQuery, SuggestionQuery,
};
