use serde::{Deserialize, Serialize};
use url::Url;

use super::{AgeRange, Category};

/// Position of an application in a chart of the requested country.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ChartRank {
    /// Position, starting at one.
    pub rank: u32,
    /// Localized name of the chart, for example `top free social`.
    pub chart: String,
}

/// Label that Google Play gives a game, for example `Match 3`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Tag {
    /// Identifier that does not depend on the locale, for example `/m/01z747`.
    pub id: Option<String>,
    /// Localized name.
    pub name: String,
    /// Category, when the tag stands for one.
    pub category: Option<Category>,
    /// Store page with other applications for the tag: a category or a search.
    pub store_url: Option<Url>,
}

/// What a listing says about children as an audience.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ChildrenAudience {
    /// Localized ages, for example `Ages up to 12`.
    pub ages: String,
    /// The same ages as typed ranges, which [`ListQuery`](crate::ListQuery)
    /// accepts.
    pub age_ranges: Vec<AgeRange>,
    /// Whether the listing has the badge for approval by teachers.
    pub teacher_approved: bool,
    /// Reasons for the approval. Always empty when
    /// [`from_web_page`](crate::AppDetails::from_web_page) is `true`.
    pub teacher_notes: Vec<TeacherNote>,
}

/// One heading of the reasons why teachers approved an application.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TeacherNote {
    /// Localized heading, for example `Creativity & imagination`.
    pub title: String,
    /// Localized reasons under the heading. Google may change their order
    /// between two requests.
    pub points: Vec<String>,
}
