use std::{
    num::NonZeroU32,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use crate::{
    AppDetails, AppEvent, AppOverview, AppRequest, AppsRequest, CategoryInfo, Developer,
    DeveloperAppsQuery, DeveloperRequest, DeviceDetails, EditorialStory, Error, HomeQuery, HomeRow,
    ListQuery, Locale, Page, PromotionQuery, Proxy, Result, RetryPolicy, Review, ReviewQuery,
    ReviewVersion, SearchQuery, SimilarQuery, SitemapEntry, SitemapFile, SuggestionQuery,
    config::ClientConfig,
    operation::{
        AppsOperation, ClusterOperation, ClusterSource, EventsOperation, HomeOperation, Operation,
        PromotionOperation, ReviewHistoryOperation, SearchOperation, SitemapIndexOperation,
    },
    protocol,
    request::{
        validate_app_id, validate_developer_id, validate_limit, validate_nonempty,
        validate_review_query,
    },
    transport::{DynAsyncTransport, HttpRequest, ReqwestTransport, classify},
};

/// Builder for the asynchronous [`Client`].
#[must_use = "a client builder does nothing until build is called"]
#[derive(Clone, Debug, Default)]
pub struct ClientBuilder {
    config: ClientConfig,
}

impl ClientBuilder {
    /// Sets the default response locale.
    pub fn default_locale(mut self, locale: Locale) -> Self {
        self.config.locale = locale;
        self
    }

    /// Adds or replaces an explicit proxy for its scope.
    pub fn proxy(mut self, proxy: Proxy) -> Self {
        self.config
            .proxies
            .retain(|existing| existing.scope != proxy.scope);
        self.config.proxies.push(proxy);
        self
    }

    /// Enables or disables environment/system proxy discovery.
    pub fn use_system_proxy(mut self, enabled: bool) -> Self {
        self.config.use_system_proxy = enabled;
        self
    }

    /// Sets the complete request timeout.
    pub fn request_timeout(mut self, timeout: Duration) -> Self {
        self.config.request_timeout = timeout;
        self
    }

    /// Sets the connection timeout.
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.config.connect_timeout = timeout;
        self
    }

    /// Sets the maximum accepted response size. It bounds the compressed response
    /// as well as the unpacked one.
    pub fn max_response_bytes(mut self, bytes: usize) -> Self {
        self.config.max_response_bytes = bytes;
        self
    }

    /// Limits requests per second with a burst capacity of one.
    ///
    /// This and [`request_interval`](Self::request_interval) are the same setting.
    pub fn requests_per_second(mut self, rate: NonZeroU32) -> Self {
        self.config.set_requests_per_second(rate);
        self
    }

    /// Sets the shortest time between the starts of two requests, for a rate below
    /// one request per second. It also applies to retries and to the pages of one
    /// operation.
    ///
    /// The interval must be longer than zero and at most 365 days. Otherwise
    /// [`build`](Self::build) returns an error.
    pub fn request_interval(mut self, interval: Duration) -> Self {
        self.config.request_interval = Some(interval);
        self
    }

    /// Sets the retry policy. Retries are disabled by default.
    pub fn retry_policy(mut self, policy: RetryPolicy) -> Self {
        self.config.retry_policy = policy;
        self
    }

    /// Chooses what happens when Google refuses the call of `app`, `apps`, or
    /// `search`, or when its answer cannot be read. Enabled by default.
    ///
    /// When enabled, the page of the website is requested instead, and the error
    /// of the call is only logged. When disabled, there is no second request and
    /// that error is returned: [`Error::RpcStatus`], [`Error::HttpStatus`],
    /// [`Error::UnexpectedResponse`], or [`Error::Parse`]. A missing application
    /// is [`Error::AppNotFound`] in both cases.
    ///
    /// The page has no signing certificates and lacks other details, so disable
    /// this when you need them.
    pub fn web_page_fallback(mut self, enabled: bool) -> Self {
        self.config.web_page_fallback = enabled;
        self
    }

    /// Disables server-certificate verification.
    ///
    /// This is dangerous and should only be used for controlled troubleshooting.
    pub fn danger_accept_invalid_certs(mut self, enabled: bool) -> Self {
        self.config.accept_invalid_certs = enabled;
        self
    }

    /// Creates the client and validates all configuration.
    ///
    /// # Errors
    ///
    /// Returns an error when a timeout, response limit, retry policy, proxy, or
    /// HTTP transport configuration is invalid.
    pub fn build(self) -> Result<Client> {
        validate_config(&self.config)?;
        let transport = Arc::new(ReqwestTransport::new(&self.config)?);
        Ok(Client::from_parts(self.config, transport))
    }
}

fn validate_config(config: &ClientConfig) -> Result<()> {
    config.validate_request_interval()?;
    if config.request_timeout.is_zero() {
        return Err(Error::Configuration {
            message: "request timeout must be nonzero".into(),
        });
    }
    if config.connect_timeout.is_zero() {
        return Err(Error::Configuration {
            message: "connect timeout must be nonzero".into(),
        });
    }
    if config.max_response_bytes == 0 {
        return Err(Error::Configuration {
            message: "maximum response size must be nonzero".into(),
        });
    }
    if config.retry_policy.max_delay < config.retry_policy.base_delay {
        return Err(Error::Configuration {
            message: "retry maximum delay must not be shorter than base delay".into(),
        });
    }
    Ok(())
}

/// Keeps an interval between the starts of requests.
struct Throttle {
    interval: Duration,
    /// Earliest start of the next request. `None` before the first one.
    next: Mutex<Option<Instant>>,
}

impl Throttle {
    fn new(interval: Duration) -> Self {
        Self {
            interval,
            next: Mutex::new(None),
        }
    }

    /// Waits for the turn of one request.
    ///
    /// A request takes its turn only when it starts. So a cancelled one costs
    /// nothing, and requests that wake up late still keep the interval.
    async fn wait(&self) {
        while let Some(delay) = self.take_turn(Instant::now()) {
            futures_timer::Delay::new(delay).await;
        }
    }

    /// Reserves the interval after `now` for a request that starts now, or
    /// returns the time until the next turn.
    fn take_turn(&self, now: Instant) -> Option<Duration> {
        let mut next = self.next.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(next) = *next
            && next > now
        {
            return Some(next - now);
        }
        *next = Some(now + self.interval);
        None
    }
}

/// Async Google Play scraper client.
#[derive(Clone)]
pub struct Client {
    config: Arc<ClientConfig>,
    transport: DynAsyncTransport,
    /// Clones share it.
    throttle: Option<Arc<Throttle>>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl Client {
    /// Creates a client builder.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// Creates a client with safe defaults.
    ///
    /// # Errors
    ///
    /// Returns an error if the default HTTP transport cannot be constructed.
    pub fn new() -> Result<Self> {
        Self::builder().build()
    }

    fn from_parts(config: ClientConfig, transport: DynAsyncTransport) -> Self {
        let throttle = config
            .request_interval
            .map(|interval| Arc::new(Throttle::new(interval)));
        Self {
            config: Arc::new(config),
            transport,
            throttle,
        }
    }

    /// Applications in one details request of [`apps`](Self::apps).
    #[cfg(feature = "unstable-live-check")]
    #[doc(hidden)]
    pub const APPS_PER_REQUEST: usize = crate::operation::APPS_PER_REQUEST;

    /// Creates a client that gets its answers from a function and never contacts
    /// Google, for offline tests of the live check.
    ///
    /// The function gets the path, the query, and the first value of the form. It
    /// returns the status and the body, or `None` for an answer that never comes.
    #[cfg(feature = "unstable-live-check")]
    #[doc(hidden)]
    pub fn with_answers(
        answer: impl Fn(&str, &[(String, String)], Option<&str>) -> Option<Result<(u16, String)>>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        let transport = crate::transport::AnswerTransport(answer);
        Self::from_parts(ClientConfig::default(), Arc::new(transport))
    }

    #[cfg(test)]
    pub(crate) fn with_test_transport(transport: DynAsyncTransport) -> Self {
        Self::from_parts(ClientConfig::default(), transport)
    }

    #[cfg(test)]
    pub(crate) fn with_test_config(config: ClientConfig, transport: DynAsyncTransport) -> Self {
        Self::from_parts(config, transport)
    }

    /// Fetches complete application metadata.
    ///
    /// When Google refuses the details call or its answer cannot be read, the
    /// details page of the website is used instead, unless
    /// [`web_page_fallback`](ClientBuilder::web_page_fallback) is disabled.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a missing app, or
    /// an unrecognized upstream response.
    pub async fn app(&self, request: impl Into<AppRequest>) -> Result<AppDetails> {
        let request = request.into();
        let app_id = validate_app_id(&request.app_id)?;
        let locale = request.locale.unwrap_or_else(|| self.config.locale.clone());
        let mut apps = self
            .run(
                AppsOperation::new(vec![app_id], locale)
                    .web_page_fallback(self.config.web_page_fallback),
            )
            .await?;
        apps.pop()
            .ok_or_else(|| Error::unexpected("app", "operation returned no result"))?
    }

    /// Fetches the details of several applications, 50 per HTTP request.
    ///
    /// The result holds one entry for each requested ID, in the same order. An
    /// application that is missing or cannot be read has an error in its place
    /// and does not affect the others.
    ///
    /// When Google refuses a details call or its answer cannot be read, the
    /// details page of the website is used instead, one request for each such
    /// application. If [`web_page_fallback`](ClientBuilder::web_page_fallback) is
    /// disabled, the application gets the error of its call.
    ///
    /// A connection failure, a rate limit, a block, or three requests in a row with
    /// an HTTP error status end the operation: finished results stay, and every
    /// application without an answer gets that error. An answer above the
    /// response-size limit fails all applications of its request.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid application ID. All other failures are
    /// entries of the result.
    pub async fn apps(&self, request: AppsRequest) -> Result<Vec<Result<AppDetails>>> {
        let app_ids = request
            .app_ids
            .iter()
            .map(|app_id| validate_app_id(app_id))
            .collect::<Result<Vec<_>>>()?;
        let locale = request.locale.unwrap_or_else(|| self.config.locale.clone());
        self.run(
            AppsOperation::new(app_ids, locale).web_page_fallback(self.config.web_page_fallback),
        )
        .await
    }

    /// Searches applications and follows continuation pages up to the requested limit.
    ///
    /// Google Play returns at most about 250 results for a term. When it refuses
    /// the search call, the search page of the website is used instead, which
    /// may hold fewer results. If
    /// [`web_page_fallback`](ClientBuilder::web_page_fallback) is disabled, the
    /// error of the call is returned.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a rejected call, or
    /// an unrecognized upstream response. If fetching or parsing a continuation page fails, the
    /// error is returned rather than partial results from earlier pages.
    pub async fn search(&self, request: impl Into<SearchQuery>) -> Result<Vec<AppOverview>> {
        let request = request.into();
        validate_nonempty("search term", &request.term)?;
        validate_limit("search limit", request.limit)?;
        let locale = request
            .locale
            .clone()
            .unwrap_or_else(|| self.config.locale.clone());
        self.run(
            SearchOperation::new(request, locale).web_page_fallback(self.config.web_page_fallback),
        )
        .await
    }

    /// Fetches a Google Play application collection.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a rejected call, or
    /// an unrecognized upstream response.
    pub async fn list(&self, request: ListQuery) -> Result<Vec<AppOverview>> {
        validate_limit("list limit", request.limit)?;
        let locale = request.locale.as_ref().unwrap_or(&self.config.locale);
        let wire = protocol::list_request(&request, locale);
        protocol::parse_list(&self.execute(wire).await?)
    }

    /// Fetches one review page.
    ///
    /// Returns an empty page when the application has no matching reviews in the
    /// requested locale or does not exist (Google Play returns an empty list for
    /// both).
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a rejected call, or
    /// an unrecognized upstream response.
    pub async fn reviews(&self, request: ReviewQuery) -> Result<Page<Review>> {
        let locale = request.locale.as_ref().unwrap_or(&self.config.locale);
        let app_id = validate_review_query(&request, locale)?;
        let wire = protocol::review_request(&request, &app_id, locale);
        protocol::parse_reviews(&self.execute(wire).await?, request.keyword.is_some())
    }

    /// Fetches one review by its ID.
    ///
    /// The locale has no effect: the review is found in any language.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ReviewNotFound`] when the application has no such review,
    /// and an error for invalid input, transport failure, a rejected call, or an
    /// unrecognized upstream response.
    pub async fn review(
        &self,
        app_id: impl Into<String>,
        review_id: impl Into<String>,
    ) -> Result<Review> {
        let app_id = validate_app_id(&app_id.into())?;
        let review_id = review_id.into();
        validate_nonempty("review ID", &review_id)?;
        let wire = protocol::single_review_request(&app_id, &review_id, &self.config.locale);
        protocol::parse_review(&self.execute(wire).await?, &review_id)
    }

    /// Fetches every version of a review, newest first.
    ///
    /// The first entry is the current version. A review that was never edited
    /// has one entry. One entry does not prove that, because Google keeps no
    /// history for some reviews and does not mark every edited one.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ReviewNotFound`] when the application has no such review,
    /// and an error for invalid input, transport failure, a rejected call, or an
    /// unrecognized upstream response.
    pub async fn review_history(
        &self,
        app_id: impl Into<String>,
        review_id: impl Into<String>,
    ) -> Result<Vec<ReviewVersion>> {
        let app_id = validate_app_id(&app_id.into())?;
        let review_id = review_id.into();
        validate_nonempty("review ID", &review_id)?;
        let locale = self.config.locale.clone();
        self.run(ReviewHistoryOperation::new(app_id, review_id, locale))
            .await
    }

    /// Fetches Google Play search suggestions.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a rejected call, or
    /// an unrecognized upstream response.
    pub async fn suggestions(&self, request: impl Into<SuggestionQuery>) -> Result<Vec<String>> {
        let request = request.into();
        validate_nonempty("suggestion term", &request.term)?;
        let locale = request.locale.as_ref().unwrap_or(&self.config.locale);
        let wire = protocol::suggestion_request(&request, locale);
        protocol::parse_suggestions(&self.execute(wire).await?)
    }

    /// Lists the applications that Google Play shows with an application: similar
    /// ones, or others of the same developer.
    ///
    /// Continuation pages are followed up to the requested limit. The result
    /// depends on the country and is empty when Google shows no such group.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a missing app, a
    /// rejected call, or an unrecognized upstream response. If fetching or
    /// parsing a continuation page fails, the error is returned rather than
    /// partial results from earlier pages.
    pub async fn similar(&self, request: impl Into<SimilarQuery>) -> Result<Vec<AppOverview>> {
        let request = request.into();
        let app_id = validate_app_id(&request.app_id)?;
        validate_limit("similar limit", request.limit)?;
        let locale = request.locale.unwrap_or_else(|| self.config.locale.clone());
        let source = ClusterSource::App {
            app_id,
            cluster: request.cluster,
        };
        self.run(ClusterOperation::new(source, request.limit, locale))
            .await
    }

    /// Lists the applications of a developer by the numeric developer ID.
    ///
    /// Every developer has such an ID, with or without a branded page; it is in
    /// [`AppOverview::developer_id`] of application details. Continuation pages
    /// are followed up to the requested limit. Google lists at most about 150
    /// applications, and only those of the requested country.
    ///
    /// The result is empty for an unknown ID and for a developer without
    /// applications in the country. Google gives the same answer for both.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a rejected call, or
    /// an unrecognized upstream response. If fetching or parsing a continuation page fails, the
    /// error is returned rather than partial results from earlier pages.
    pub async fn developer_apps(
        &self,
        request: impl Into<DeveloperAppsQuery>,
    ) -> Result<Vec<AppOverview>> {
        let request = request.into();
        validate_developer_id(&request.developer_id)?;
        validate_limit("developer-apps limit", request.limit)?;
        let locale = request.locale.unwrap_or_else(|| self.config.locale.clone());
        let source = ClusterSource::Developer {
            developer_id: request.developer_id,
        };
        self.run(ClusterOperation::new(source, request.limit, locale))
            .await
    }

    /// Fetches the profile of a developer by the numeric developer ID.
    ///
    /// Returns `None` when there is no profile. Only developers with a branded
    /// page have one, and Google gives the same answer for an unknown ID.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a rejected call, or
    /// an unrecognized upstream response.
    pub async fn developer(
        &self,
        request: impl Into<DeveloperRequest>,
    ) -> Result<Option<Developer>> {
        let request = request.into();
        validate_developer_id(&request.developer_id)?;
        let locale = request.locale.as_ref().unwrap_or(&self.config.locale);
        let wire = protocol::developer_request(&request.developer_id, locale);
        protocol::parse_developer(&self.execute(wire).await?, &request.developer_id)
    }

    /// Lists the sitemap files that Google publishes for the whole catalogue.
    ///
    /// Google names the index files in `robots.txt`, so this takes one request
    /// for that file and one for each index. The result has about 90,000 files
    /// in no useful order. File names change with every build of the catalogue,
    /// so read the index again before each run.
    ///
    /// # Errors
    ///
    /// Returns an error for a transport failure or an unrecognized upstream
    /// response. An index that fails makes the whole call fail, because the
    /// list would be incomplete.
    pub async fn sitemap_index(&self) -> Result<Vec<SitemapFile>> {
        self.run(SitemapIndexOperation::new()).await
    }

    /// Reads the store pages that one sitemap file lists.
    ///
    /// A file has about 400 pages, and about 50 of them are applications. It is
    /// a download of about 250 KB that unpacks to about 8 MB, so
    /// `max_response_bytes` must allow that size.
    ///
    /// # Errors
    ///
    /// Returns an error for a transport failure or an unrecognized upstream
    /// response. Google removes the files of an older build, which gives an
    /// HTTP status error.
    pub async fn sitemap(&self, file: &SitemapFile) -> Result<Vec<SitemapEntry>> {
        protocol::parse_sitemap(&self.execute(protocol::sitemap_request(file.path())).await?)
    }

    /// Lists the categories in the menu of the store, with localized names.
    ///
    /// The names use the default locale of the client. The list depends on the
    /// country, and it leaves out [`Category::Application`](crate::Category),
    /// which stands for all applications.
    ///
    /// # Errors
    ///
    /// Returns an error for a transport failure, a rejected call, or an
    /// unrecognized upstream response.
    pub async fn categories(&self) -> Result<Vec<CategoryInfo>> {
        let wire = protocol::categories_request(&self.config.locale);
        protocol::parse_categories(&self.execute(wire).await?)
    }

    /// Reads the rows of a store page: the home page of applications or games,
    /// or the page of a category.
    ///
    /// Google composes these pages anew for each visit. The rows, their order,
    /// and their applications change between two calls, depend on the country,
    /// and may depend on the region of the caller. Do not use them as a
    /// ranking; [`list`](Self::list) reads the charts.
    ///
    /// The result is empty for a category whose page has no rows, such as a
    /// `FAMILY_*` theme. A row in an unknown format is skipped;
    /// the call fails when no row can be read.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a rejected call,
    /// or an unrecognized upstream response, also when it happens on a later
    /// page of rows. Google rejects an unknown category with RPC status 13.
    pub async fn home(&self, request: HomeQuery) -> Result<Vec<HomeRow>> {
        request.validate()?;
        let locale = request
            .locale
            .clone()
            .unwrap_or_else(|| self.config.locale.clone());
        self.run(HomeOperation::new(request, locale)).await
    }

    /// Fetches the applications of a promotion and follows continuation pages up
    /// to the requested limit.
    ///
    /// The list is empty when Google does not know the promotion, has nothing in
    /// it for the requested country, or fills it with something other than
    /// applications.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a rejected call, or
    /// an unrecognized upstream response. If fetching or parsing a continuation
    /// page fails, the error is returned rather than partial results from
    /// earlier pages.
    pub async fn promotion(&self, request: impl Into<PromotionQuery>) -> Result<Vec<AppOverview>> {
        let request = request.into();
        validate_limit("promotion limit", request.limit)?;
        let locale = request
            .locale
            .clone()
            .unwrap_or_else(|| self.config.locale.clone());
        self.run(PromotionOperation::new(request, locale)).await
    }

    /// Fetches the events, offers, and major updates that the page of an
    /// application announces, in the order of Google Play.
    ///
    /// The list and the details take one request each. Google Play sometimes
    /// answers with an empty list by mistake, so an empty list is requested once
    /// more. It stays empty when the application announces nothing in the
    /// requested country or does not exist.
    ///
    /// An event that cannot be read is left out with a warning, unless none can
    /// be read.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a rejected call, or
    /// an unrecognized upstream response.
    pub async fn events(&self, request: impl Into<AppRequest>) -> Result<Vec<AppEvent>> {
        let request = request.into();
        let app_id = validate_app_id(&request.app_id)?;
        let locale = request.locale.unwrap_or_else(|| self.config.locale.clone());
        self.run(EventsOperation::new(app_id, locale)).await
    }

    /// Fetches the rating, the screenshots, and the integrations of an
    /// application for each type of device.
    ///
    /// The result has one entry for every [`DeviceType`](crate::DeviceType),
    /// also for those that the application does not run on. All of them take one
    /// request. If Google rejects a part of it, the whole call fails.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, an unknown application, transport
    /// failure, a rejected call, or an unrecognized upstream response.
    pub async fn device_details(
        &self,
        request: impl Into<AppRequest>,
    ) -> Result<Vec<DeviceDetails>> {
        let request = request.into();
        let app_id = validate_app_id(&request.app_id)?;
        let locale = request.locale.as_ref().unwrap_or(&self.config.locale);
        let wire = protocol::device_details_request(&app_id, locale);
        protocol::parse_device_details(&self.execute(wire).await?, &app_id)
    }

    /// Fetches the stories by the Google Play editors that feature an application.
    ///
    /// Google Play changes the order of the stories from call to call.
    ///
    /// The list is empty when no story features the application in the requested
    /// country or when it does not exist (Google Play returns an empty list for
    /// both). A story that cannot be read is left out with a warning, unless none
    /// can be read.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, transport failure, a rejected call, or
    /// an unrecognized upstream response.
    pub async fn stories(&self, request: impl Into<AppRequest>) -> Result<Vec<EditorialStory>> {
        let request = request.into();
        let app_id = validate_app_id(&request.app_id)?;
        let locale = request.locale.as_ref().unwrap_or(&self.config.locale);
        let wire = protocol::stories_request(&app_id, locale);
        protocol::parse_stories(&self.execute(wire).await?)
    }

    /// Reads the details page of the website, which [`app`](Self::app) uses only
    /// when Google refuses the details call.
    #[cfg(feature = "unstable-live-check")]
    #[doc(hidden)]
    pub async fn app_from_page(&self, request: impl Into<AppRequest>) -> Result<AppDetails> {
        let request = request.into();
        let app_id = validate_app_id(&request.app_id)?;
        let locale = request.locale.unwrap_or_else(|| self.config.locale.clone());
        let mut apps = self.run(AppsOperation::from_page(app_id, locale)).await?;
        apps.pop()
            .ok_or_else(|| Error::unexpected("app", "operation returned no result"))?
    }

    /// Reads the search page of the website, which [`search`](Self::search) uses
    /// only when Google refuses the search call.
    #[cfg(feature = "unstable-live-check")]
    #[doc(hidden)]
    pub async fn search_from_page(
        &self,
        request: impl Into<SearchQuery>,
    ) -> Result<Vec<AppOverview>> {
        let request = request.into();
        validate_nonempty("search term", &request.term)?;
        validate_limit("search limit", request.limit)?;
        let locale = request
            .locale
            .clone()
            .unwrap_or_else(|| self.config.locale.clone());
        self.run(SearchOperation::from_page(request, locale)).await
    }

    async fn run<O: Operation>(&self, mut operation: O) -> Result<O::Output> {
        while let Some(request) = operation.next_request() {
            let outcome = self.execute(request).await;
            operation.accept(outcome)?;
        }
        Ok(operation.finish())
    }

    async fn execute(&self, request: HttpRequest) -> Result<String> {
        let policy = &self.config.retry_policy;
        let mut retry = 0;
        loop {
            if let Some(throttle) = &self.throttle {
                throttle.wait().await;
            }
            let outcome = self
                .transport
                .execute(request.clone())
                .await
                .and_then(classify);
            match outcome {
                Ok(body) => return Ok(body),
                Err(error) if retry < policy.max_retries && retryable(&error) => {
                    let delay = retry_delay(policy, retry, &error);
                    tracing::warn!(attempt = retry + 1, delay_ms = delay.as_millis(), error_kind = ?error.kind(), "retrying request");
                    tokio_sleep(delay).await;
                    retry += 1;
                }
                Err(error) => return Err(error),
            }
        }
    }
}

fn retryable(error: &Error) -> bool {
    matches!(
        error,
        Error::RateLimited { .. } | Error::Transport { .. } | Error::HttpStatus { status: 503 }
    )
}

fn retry_delay(policy: &RetryPolicy, retry: u32, error: &Error) -> Duration {
    if policy.honor_retry_after
        && let Error::RateLimited {
            retry_after: Some(delay),
        } = error
    {
        return (*delay).min(policy.max_delay);
    }
    let exponent = retry.min(20);
    let base = policy
        .base_delay
        .saturating_mul(1_u32 << exponent)
        .min(policy.max_delay);
    let spread = policy.jitter_ratio;
    base.mul_f64((1.0 - spread) + fastrand::f64() * spread * 2.0)
        .min(policy.max_delay)
}

async fn tokio_sleep(delay: Duration) {
    #[cfg(feature = "cli")]
    {
        tokio::time::sleep(delay).await;
    }
    #[cfg(not(feature = "cli"))]
    {
        futures_timer::Delay::new(delay).await;
    }
}

#[cfg(test)]
#[path = "../tests/unit/client.rs"]
mod tests;
