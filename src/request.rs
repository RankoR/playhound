use crate::{
    AgeRange, AppCluster, AppId, Category, Collection, DeviceType, Locale, PageToken, PriceFilter,
    Promotion, ReviewSentiment, ReviewSort,
};

/// Request for the details, device details, events, or stories of one
/// application.
#[must_use = "a request has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct AppRequest {
    pub(crate) app_id: String,
    pub(crate) locale: Option<Locale>,
}
impl AppRequest {
    /// Creates a request. Validation occurs before transmission.
    pub fn new(app_id: impl Into<String>) -> Self {
        Self {
            app_id: app_id.into(),
            locale: None,
        }
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }
}
impl From<&str> for AppRequest {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}
impl From<String> for AppRequest {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

/// Request for the details of several applications.
#[must_use = "a request has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct AppsRequest {
    pub(crate) app_ids: Vec<String>,
    pub(crate) locale: Option<Locale>,
}
impl AppsRequest {
    /// Creates a request. Validation occurs before transmission.
    pub fn new<I>(app_ids: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        Self {
            app_ids: app_ids.into_iter().map(Into::into).collect(),
            locale: None,
        }
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }
}

/// Google Play search request.
#[must_use = "a query has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct SearchQuery {
    pub(crate) term: String,
    pub(crate) limit: usize,
    pub(crate) price: PriceFilter,
    pub(crate) locale: Option<Locale>,
}
impl SearchQuery {
    /// Creates a search with a default limit of 20.
    pub fn new(term: impl Into<String>) -> Self {
        Self {
            term: term.into(),
            limit: 20,
            price: PriceFilter::All,
            locale: None,
        }
    }
    /// Sets the maximum number of results, following continuation pages as needed.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
    /// Restricts results by price.
    pub fn price(mut self, price: PriceFilter) -> Self {
        self.price = price;
        self
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }
}
impl From<&str> for SearchQuery {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}
impl From<String> for SearchQuery {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

/// Google Play collection request.
#[must_use = "a query has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct ListQuery {
    pub(crate) collection: Collection,
    pub(crate) category: Category,
    pub(crate) age: Option<AgeRange>,
    pub(crate) limit: usize,
    pub(crate) locale: Option<Locale>,
}
impl ListQuery {
    /// Creates a list request with a default limit of 50.
    pub fn new(collection: Collection, category: Category) -> Self {
        Self {
            collection,
            category,
            age: None,
            limit: 50,
            locale: None,
        }
    }
    /// Restricts the chart to applications for children of an age range.
    pub fn age(mut self, age: AgeRange) -> Self {
        self.age = Some(age);
        self
    }
    /// Sets the maximum number of results requested.
    ///
    /// Google Play charts hold at most 200 applications, and many are shorter,
    /// so a larger limit has no effect.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }
}
impl Default for ListQuery {
    fn default() -> Self {
        Self::new(Collection::TopFree, Category::Application)
    }
}

/// Review page request.
#[must_use = "a query has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct ReviewQuery {
    pub(crate) app_id: String,
    pub(crate) sort: ReviewSort,
    pub(crate) page_size: usize,
    pub(crate) page_token: Option<PageToken>,
    pub(crate) score: Option<u8>,
    pub(crate) sentiment: Option<ReviewSentiment>,
    pub(crate) device_type: Option<DeviceType>,
    pub(crate) keyword: Option<String>,
    pub(crate) device_codename: Option<String>,
    pub(crate) app_version_code: Option<u32>,
    pub(crate) locale: Option<Locale>,
}
impl ReviewQuery {
    /// Creates a request with newest-first sorting and a page size of 100.
    pub fn new(app_id: impl Into<String>) -> Self {
        Self {
            app_id: app_id.into(),
            sort: ReviewSort::Newest,
            page_size: 100,
            page_token: None,
            score: None,
            sentiment: None,
            device_type: None,
            keyword: None,
            device_codename: None,
            app_version_code: None,
            locale: None,
        }
    }
    /// Sets the review order.
    pub fn sort(mut self, sort: ReviewSort) -> Self {
        self.sort = sort;
        self
    }
    /// Sets the number of reviews requested for this page, from 1 through 4500.
    pub fn page_size(mut self, page_size: usize) -> Self {
        self.page_size = page_size;
        self
    }
    /// Continues from an opaque token returned by an earlier page.
    ///
    /// Keep the sort order and all filters of the earlier page. Google Play
    /// rejects a token that was issued for another order. The token does not
    /// hold the filters: without them the next page is not filtered.
    pub fn page_token(mut self, page_token: PageToken) -> Self {
        self.page_token = Some(page_token);
        self
    }
    /// Keeps reviews with this number of stars, from 1 through 5.
    ///
    /// It cannot be combined with [`sentiment`](Self::sentiment).
    pub fn score(mut self, score: u8) -> Self {
        self.score = Some(score);
        self
    }
    /// Keeps Google's selection of positive or critical reviews.
    ///
    /// It cannot be combined with [`score`](Self::score).
    pub fn sentiment(mut self, sentiment: ReviewSentiment) -> Self {
        self.sentiment = Some(sentiment);
        self
    }
    /// Keeps reviews written on one kind of device.
    ///
    /// It cannot be combined with [`device_codename`](Self::device_codename).
    pub fn device_type(mut self, device_type: DeviceType) -> Self {
        self.device_type = Some(device_type);
        self
    }
    /// Keeps reviews that contain a word or phrase, in any inflected form.
    ///
    /// Google searches reviews only for the country `us`, so another country is
    /// invalid input. The language of the locale still selects the reviews: use
    /// `de` with `us` for German ones.
    ///
    /// A page can hold fewer reviews than requested, and Google changes the
    /// text slightly, for example it can drop emoji. A score or sentiment next
    /// to a keyword can match an earlier version of an edited review, so check
    /// [`Review::score`](crate::Review::score). The keyword cannot be combined
    /// with [`ReviewSort::Rating`] or with
    /// [`app_version_code`](Self::app_version_code).
    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keyword = Some(keyword.into());
        self
    }
    /// Keeps reviews written on one device model.
    ///
    /// The value is the case-sensitive codename that Android reports as
    /// `Build.DEVICE`, for example `oriole`, and not the name on the box. An
    /// unknown codename gives an empty page. It cannot be combined with
    /// [`device_type`](Self::device_type).
    pub fn device_codename(mut self, codename: impl Into<String>) -> Self {
        self.device_codename = Some(codename.into());
        self
    }
    /// Keeps reviews written for one build of the application.
    ///
    /// The value is the Android `versionCode`. [`Review::app_version`] holds the
    /// version name instead. It cannot be combined with
    /// [`keyword`](Self::keyword).
    ///
    /// [`Review::app_version`]: crate::Review::app_version
    pub fn app_version_code(mut self, version_code: u32) -> Self {
        self.app_version_code = Some(version_code);
        self
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }
}

/// Search-suggestion request.
#[must_use = "a query has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct SuggestionQuery {
    pub(crate) term: String,
    pub(crate) locale: Option<Locale>,
}
impl SuggestionQuery {
    /// Creates a suggestion request for the supplied partial search term.
    pub fn new(term: impl Into<String>) -> Self {
        Self {
            term: term.into(),
            locale: None,
        }
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }
}
impl From<&str> for SuggestionQuery {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}
impl From<String> for SuggestionQuery {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

/// Request for the applications that Google Play shows with an application.
#[must_use = "a query has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct SimilarQuery {
    pub(crate) app_id: String,
    pub(crate) cluster: AppCluster,
    pub(crate) limit: usize,
    pub(crate) locale: Option<Locale>,
}
impl SimilarQuery {
    /// Creates a request for similar applications with a default limit of 20.
    pub fn new(app_id: impl Into<String>) -> Self {
        Self {
            app_id: app_id.into(),
            cluster: AppCluster::Similar,
            limit: 20,
            locale: None,
        }
    }
    /// Selects the group of applications to return.
    pub fn cluster(mut self, cluster: AppCluster) -> Self {
        self.cluster = cluster;
        self
    }
    /// Sets the maximum number of results, following continuation pages as needed.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }
}
impl From<&str> for SimilarQuery {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}
impl From<String> for SimilarQuery {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

/// Request for the profile of a developer.
#[must_use = "a request has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct DeveloperRequest {
    pub(crate) developer_id: String,
    pub(crate) locale: Option<Locale>,
}
impl DeveloperRequest {
    /// Creates a request from the numeric developer ID, not the name.
    /// Validation occurs before transmission.
    pub fn new(developer_id: impl Into<String>) -> Self {
        Self {
            developer_id: developer_id.into(),
            locale: None,
        }
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }
}
impl From<&str> for DeveloperRequest {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}
impl From<String> for DeveloperRequest {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

/// Request for the applications of a developer.
#[must_use = "a query has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct DeveloperAppsQuery {
    pub(crate) developer_id: String,
    pub(crate) limit: usize,
    pub(crate) locale: Option<Locale>,
}
impl DeveloperAppsQuery {
    /// Creates a request from the numeric developer ID, not the name, with a
    /// default limit of 20. Validation occurs before transmission.
    pub fn new(developer_id: impl Into<String>) -> Self {
        Self {
            developer_id: developer_id.into(),
            limit: 20,
            locale: None,
        }
    }
    /// Sets the maximum number of results, following continuation pages as needed.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }
}
impl From<&str> for DeveloperAppsQuery {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}
impl From<String> for DeveloperAppsQuery {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

pub(crate) fn validate_app_id(value: &str) -> crate::Result<AppId> {
    AppId::new(value)
}
/// Google answers a name with an empty list, so a wrong kind of ID must not be sent.
pub(crate) fn validate_developer_id(value: &str) -> crate::Result<()> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        Err(crate::Error::invalid(
            "developer_id",
            "must be the numeric developer ID",
        ))
    } else {
        Ok(())
    }
}
pub(crate) fn validate_nonempty(field: &'static str, value: &str) -> crate::Result<()> {
    if value.trim().is_empty() {
        Err(crate::Error::invalid(field, "must not be empty"))
    } else {
        Ok(())
    }
}
pub(crate) fn validate_limit(field: &'static str, value: usize) -> crate::Result<()> {
    if value == 0 || value > i32::MAX as usize {
        Err(crate::Error::invalid(
            field,
            "must be nonzero and fit in a signed 32-bit wire value",
        ))
    } else {
        Ok(())
    }
}

/// Largest review page the storefront accepts; one more is rejected.
const MAX_REVIEW_PAGE_SIZE: usize = 4500;

fn validate_review_page_size(value: usize) -> crate::Result<()> {
    if (1..=MAX_REVIEW_PAGE_SIZE).contains(&value) {
        Ok(())
    } else {
        Err(crate::Error::invalid(
            "review page size",
            format!("must be between 1 and {MAX_REVIEW_PAGE_SIZE}"),
        ))
    }
}

pub(crate) fn validate_review_query(query: &ReviewQuery, locale: &Locale) -> crate::Result<AppId> {
    let app_id = validate_app_id(&query.app_id)?;
    validate_review_page_size(query.page_size)?;
    if query.score.is_some_and(|score| !(1..=5).contains(&score)) {
        return Err(crate::Error::invalid(
            "review score",
            "must be between 1 and 5",
        ));
    }
    if let Some(keyword) = &query.keyword {
        validate_nonempty("review keyword", keyword)?;
        // For any other country Google sends an empty list, which would look
        // like a search without matches.
        if locale.country.as_str() != "us" {
            return Err(crate::Error::invalid(
                "review keyword",
                "works only with the country us; the language selects the reviews",
            ));
        }
    }
    if let Some(codename) = &query.device_codename {
        validate_nonempty("device codename", codename)?;
    }
    if query
        .app_version_code
        .is_some_and(|code| code == 0 || i32::try_from(code).is_err())
    {
        return Err(crate::Error::invalid(
            "app version code",
            "must be nonzero and fit in a signed 32-bit wire value",
        ));
    }
    validate_review_filter_pairs(query)?;
    Ok(app_id)
}

/// Rejects the pairs that Google does not combine. It refuses the first one. In
/// the others it silently ignores one filter, so the answer would hold reviews
/// that the caller excluded.
fn validate_review_filter_pairs(query: &ReviewQuery) -> crate::Result<()> {
    let keyword = query.keyword.is_some();
    let conflict = if keyword && query.sort == ReviewSort::Rating {
        "a keyword cannot be combined with the rating order"
    } else if keyword && query.app_version_code.is_some() {
        "a keyword cannot be combined with an app version code"
    } else if query.score.is_some() && query.sentiment.is_some() {
        "a score cannot be combined with a sentiment"
    } else if query.device_codename.is_some() && query.device_type.is_some() {
        "a device codename cannot be combined with a device type"
    } else {
        return Ok(());
    };
    Err(crate::Error::invalid("review filters", conflict))
}

/// Request for the rows of a store page: the home page of applications or
/// games, or the page of a category.
#[must_use = "a query has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct HomeQuery {
    pub(crate) category: Category,
    pub(crate) age: Option<AgeRange>,
    pub(crate) device: DeviceType,
    pub(crate) limit: usize,
    pub(crate) locale: Option<Locale>,
}
impl HomeQuery {
    /// Creates a request for the phone page of a category, with a limit of 20 rows.
    ///
    /// [`Category::Application`] and [`Category::Game`] are the two home pages.
    pub fn new(category: Category) -> Self {
        Self {
            category,
            age: None,
            device: DeviceType::Phone,
            limit: 20,
            locale: None,
        }
    }
    /// Restricts the kids page to an age range.
    ///
    /// Google ignores the range everywhere else, so it is valid only with
    /// [`Category::Family`] on the phone page.
    pub fn age(mut self, age: AgeRange) -> Self {
        self.age = Some(age);
        self
    }
    /// Selects the store page for another device type.
    ///
    /// Only the two home pages exist for other devices, and
    /// [`DeviceType::Pc`] has only [`Category::Game`].
    pub fn device(mut self, device: DeviceType) -> Self {
        self.device = device;
        self
    }
    /// Sets the maximum number of rows, following continuation pages as needed.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }

    pub(crate) fn validate(&self) -> crate::Result<()> {
        validate_limit("row limit", self.limit)?;
        let category = self.category.as_str();
        if self.age.is_some()
            && (self.device != DeviceType::Phone || category != Category::Family.as_str())
        {
            return Err(crate::Error::invalid(
                "age range",
                "works only with the FAMILY category on the phone page",
            ));
        }
        let supported = match self.device {
            DeviceType::Phone => true,
            DeviceType::Pc => category == Category::Game.as_str(),
            _ => [Category::Application, Category::Game]
                .iter()
                .any(|home| home.as_str() == category),
        };
        if supported {
            Ok(())
        } else {
            Err(crate::Error::invalid(
                "category",
                "this device type has only the home pages APPLICATION and GAME, and a PC only GAME",
            ))
        }
    }
}
impl Default for HomeQuery {
    fn default() -> Self {
        Self::new(Category::Application)
    }
}

/// Request for the applications of a promotion.
#[must_use = "a query has no effect until passed to a client"]
#[derive(Clone, Debug)]
pub struct PromotionQuery {
    pub(crate) promotion: Promotion,
    pub(crate) limit: usize,
    pub(crate) locale: Option<Locale>,
}
impl PromotionQuery {
    /// Creates a request with a default limit of 50.
    pub fn new(promotion: Promotion) -> Self {
        Self {
            promotion,
            limit: 50,
            locale: None,
        }
    }
    /// Sets the maximum number of results, following continuation pages as needed.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
    /// Overrides the client locale.
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }
}
impl From<Promotion> for PromotionQuery {
    fn from(value: Promotion) -> Self {
        Self::new(value)
    }
}

#[cfg(test)]
#[path = "../tests/unit/request.rs"]
mod tests;
