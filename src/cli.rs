use std::{num::NonZeroU32, process::ExitCode, time::Duration};

use clap::{Args, Parser, Subcommand};
use playhound::{
    AgeRange, AppCluster, AppsRequest, Availability, Category, Client, Collection,
    DeveloperAppsQuery, DeviceType, Error, ErrorKind, HomeQuery, HomeRow, ListQuery, Locale,
    PriceFilter, Promotion, PromotionQuery, Proxy, RetryPolicy, ReviewQuery, ReviewSentiment,
    ReviewSort, SearchQuery, SimilarQuery, SitemapEntry, SitemapFile,
};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Debug, Parser)]
#[command(
    name = "playhound",
    version,
    about = "Inspect public Google Play metadata"
)]
struct Cli {
    #[command(flatten)]
    global: Global,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Args)]
struct Global {
    #[arg(long, env = "PLAYHOUND_LANG", default_value = "en", global = true)]
    lang: String,
    #[arg(long, env = "PLAYHOUND_COUNTRY", default_value = "us", global = true)]
    country: String,
    #[arg(long, env = "PLAYHOUND_PROXY", global = true)]
    proxy: Option<String>,
    #[arg(long, env = "PLAYHOUND_HTTP_PROXY", global = true)]
    http_proxy: Option<String>,
    #[arg(long, env = "PLAYHOUND_HTTPS_PROXY", global = true)]
    https_proxy: Option<String>,
    #[arg(long, env = "PLAYHOUND_NO_SYSTEM_PROXY", global = true)]
    no_system_proxy: bool,
    #[arg(long, env = "PLAYHOUND_REQUESTS_PER_SECOND", global = true)]
    requests_per_second: Option<NonZeroU32>,
    #[arg(long, env = "PLAYHOUND_TIMEOUT", default_value_t = 30, global = true)]
    timeout: u64,
    #[arg(
        long,
        env = "PLAYHOUND_CONNECT_TIMEOUT",
        default_value_t = 10,
        global = true
    )]
    connect_timeout: u64,
    #[arg(
        long,
        env = "PLAYHOUND_MAX_RESPONSE_BYTES",
        default_value_t = 33_554_432,
        global = true
    )]
    max_response_bytes: usize,
    #[arg(long, env = "PLAYHOUND_RETRIES", default_value_t = 0, global = true)]
    retries: u32,
    #[arg(long, env = "PLAYHOUND_INSECURE", global = true)]
    insecure: bool,
    #[arg(long, global = true)]
    json: bool,
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    verbose: u8,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Fetch complete metadata for an application.
    App { app_id: String },
    /// Fetch complete metadata for several applications in few requests.
    Apps {
        #[arg(required = true)]
        app_ids: Vec<String>,
    },
    /// Search Google Play applications.
    Search {
        query: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long, default_value = "all", value_parser = parse_price)]
        price: PriceFilter,
    },
    /// Fetch an application collection.
    List {
        #[arg(long, default_value = "topselling_free")]
        collection: Collection,
        #[arg(long, default_value = "APPLICATION")]
        category: Category,
        /// Only applications for children of this age range.
        #[arg(long, value_parser = parse_age)]
        age: Option<AgeRange>,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Fetch one or more review pages.
    Reviews {
        app_id: String,
        #[arg(long, default_value = "newest", value_parser = parse_review_sort)]
        sort: ReviewSort,
        /// Reviews per page, from 1 through 4500.
        #[arg(long, default_value_t = 100)]
        page_size: usize,
        #[arg(long)]
        page_token: Option<String>,
        #[arg(long, default_value_t = 1)]
        pages: usize,
        #[command(flatten)]
        filters: ReviewFilters,
    },
    /// List similar applications, or others of the same developer.
    Similar {
        app_id: String,
        #[arg(long, default_value = "similar", value_parser = parse_cluster)]
        cluster: AppCluster,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Fetch the profile of a developer who has a branded page.
    Developer {
        /// Numeric developer ID, as in the details of an application.
        developer_id: String,
    },
    /// List the applications of a developer.
    DeveloperApps {
        /// Numeric developer ID, as in the details of an application.
        developer_id: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Fetch one review by its ID.
    Review { app_id: String, review_id: String },
    /// Fetch every version of an edited review, newest first.
    ReviewHistory { app_id: String, review_id: String },
    /// Fetch search suggestions.
    Suggest { query: String },
    /// List the sitemap files of the whole catalogue.
    SitemapIndex,
    /// List the store pages of one sitemap file.
    Sitemap {
        /// Address of the file, as printed by `sitemap-index`.
        file: SitemapFile,
    },
    /// List the store categories with their localized names.
    Categories,
    /// Fetch the rows of the store home or of a category page.
    Home {
        #[arg(long, default_value = "APPLICATION")]
        category: Category,
        /// Only for the FAMILY category: applications for children of this age range.
        #[arg(long, value_parser = parse_age)]
        age: Option<AgeRange>,
        /// Store page for this device type.
        #[arg(long, default_value = "phone", value_parser = parse_device_type)]
        device: DeviceType,
        /// Maximum number of rows.
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Fetch a promotion, such as the games in pre-registration.
    Promotion {
        /// A name such as pre-registration-games, or an identifier of Google Play.
        #[arg(value_parser = parse_promotion)]
        promotion: Promotion,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// List the events, offers, and major updates of an application.
    Events { app_id: String },
    /// List the editorial stories that feature an application.
    Stories { app_id: String },
    /// Fetch the rating, screenshots, and integrations for each type of device.
    Devices { app_id: String },
    /// Exercise every supported operation and report a summary.
    CheckAll {
        #[arg(long)]
        app_id: String,
        #[arg(long)]
        query: String,
        #[arg(long, default_value_t = 5)]
        limit: usize,
    },
}

#[derive(Debug, Args)]
struct ReviewFilters {
    /// Only reviews with this number of stars, from 1 through 5.
    #[arg(long)]
    score: Option<u8>,
    /// Only Google's selection of positive or critical reviews.
    #[arg(long, value_parser = parse_sentiment)]
    sentiment: Option<ReviewSentiment>,
    /// Only reviews written on this kind of device.
    #[arg(long, value_parser = parse_device_type)]
    device_type: Option<DeviceType>,
    /// Only reviews that contain this word or phrase. Works only with `--country us`.
    #[arg(long)]
    keyword: Option<String>,
    /// Only reviews written on the device model with this Android codename.
    #[arg(long)]
    device_codename: Option<String>,
    /// Only reviews written for the build with this Android version code.
    #[arg(long)]
    app_version_code: Option<u32>,
}

impl ReviewFilters {
    fn apply(&self, mut query: ReviewQuery) -> ReviewQuery {
        if let Some(score) = self.score {
            query = query.score(score);
        }
        if let Some(sentiment) = self.sentiment {
            query = query.sentiment(sentiment);
        }
        if let Some(device_type) = self.device_type {
            query = query.device_type(device_type);
        }
        if let Some(keyword) = &self.keyword {
            query = query.keyword(keyword);
        }
        if let Some(codename) = &self.device_codename {
            query = query.device_codename(codename);
        }
        if let Some(version_code) = self.app_version_code {
            query = query.app_version_code(version_code);
        }
        query
    }
}

pub(crate) async fn main_entry() -> ExitCode {
    let cli = Cli::parse();
    init_tracing(cli.global.verbose);
    match build_client(&cli.global) {
        Ok(client) => match execute(&client, &cli.command, cli.global.json).await {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                print_error(&error, cli.global.json);
                exit_code(&error)
            }
        },
        Err(error) => {
            print_error(&error, cli.global.json);
            exit_code(&error)
        }
    }
}

fn build_client(global: &Global) -> playhound::Result<Client> {
    let locale = Locale::new(&global.lang, &global.country)?;
    let mut builder = Client::builder()
        .default_locale(locale)
        .use_system_proxy(!global.no_system_proxy)
        .request_timeout(Duration::from_secs(global.timeout))
        .connect_timeout(Duration::from_secs(global.connect_timeout))
        .max_response_bytes(global.max_response_bytes)
        .retry_policy(RetryPolicy::exponential(global.retries))
        .danger_accept_invalid_certs(global.insecure);
    if let Some(rate) = global.requests_per_second {
        builder = builder.requests_per_second(rate);
    }
    if let Some(proxy) = &global.proxy {
        builder = builder.proxy(Proxy::all(proxy)?);
    }
    if let Some(proxy) = &global.http_proxy {
        builder = builder.proxy(Proxy::http(proxy)?);
    }
    if let Some(proxy) = &global.https_proxy {
        builder = builder.proxy(Proxy::https(proxy)?);
    }
    builder.build()
}

#[allow(clippy::too_many_lines, reason = "one arm for each command")]
async fn execute(client: &Client, command: &Command, json_output: bool) -> playhound::Result<()> {
    match command {
        Command::App { app_id } => {
            output(&client.app(app_id.as_str()).await?, json_output, app_human)
        }
        Command::Apps { app_ids } => {
            let results = client.apps(AppsRequest::new(app_ids)).await?;
            let lookups = app_ids
                .iter()
                .zip(&results)
                .map(|(app_id, result)| AppLookup::new(app_id, result))
                .collect::<Vec<_>>();
            output_slice(&lookups, json_output, lookups_human)?;
            first_failure(results)
        }
        Command::Search {
            query,
            limit,
            price,
        } => output_slice(
            &client
                .search(SearchQuery::new(query).limit(*limit).price(*price))
                .await?,
            json_output,
            apps_human,
        ),
        Command::List {
            collection,
            category,
            age,
            limit,
        } => {
            let mut request = ListQuery::new(collection.clone(), category.clone()).limit(*limit);
            if let Some(age) = age {
                request = request.age(*age);
            }
            output_slice(&client.list(request).await?, json_output, apps_human)
        }
        Command::Reviews {
            app_id,
            sort,
            page_size,
            page_token,
            pages,
            filters,
        } => {
            if *pages == 0 {
                return Err(Error::InvalidInput {
                    field: "pages",
                    message: "must be nonzero".into(),
                });
            }
            let mut token = page_token
                .as_ref()
                .map(playhound::PageToken::new)
                .transpose()?;
            let mut all = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for _ in 0..*pages {
                let mut request =
                    filters.apply(ReviewQuery::new(app_id).sort(*sort).page_size(*page_size));
                if let Some(value) = token.take() {
                    request = request.page_token(value);
                }
                let page = client.reviews(request).await?;
                all.extend(page.items);
                let Some(next) = page.next_page_token else {
                    break;
                };
                if !seen.insert(next.expose().to_owned()) {
                    break;
                }
                token = Some(next);
            }
            output_slice(&all, json_output, reviews_human)
        }
        Command::Similar {
            app_id,
            cluster,
            limit,
        } => output_slice(
            &client
                .similar(SimilarQuery::new(app_id).cluster(*cluster).limit(*limit))
                .await?,
            json_output,
            apps_human,
        ),
        Command::Developer { developer_id } => output(
            &client.developer(developer_id.as_str()).await?,
            json_output,
            |developer| developer_human(developer.as_ref()),
        ),
        Command::DeveloperApps {
            developer_id,
            limit,
        } => output_slice(
            &client
                .developer_apps(DeveloperAppsQuery::new(developer_id).limit(*limit))
                .await?,
            json_output,
            apps_human,
        ),
        Command::Review { app_id, review_id } => output(
            &client.review(app_id, review_id).await?,
            json_output,
            |review| reviews_human(std::slice::from_ref(review)),
        ),
        Command::ReviewHistory { app_id, review_id } => output_slice(
            &client.review_history(app_id, review_id).await?,
            json_output,
            versions_human,
        ),
        Command::Suggest { query } => output_slice(
            &client.suggestions(query.as_str()).await?,
            json_output,
            suggestions_human,
        ),
        Command::SitemapIndex => output_slice(
            &client.sitemap_index().await?,
            json_output,
            sitemap_files_human,
        ),
        Command::Sitemap { file } => output_slice(
            &client.sitemap(file).await?,
            json_output,
            sitemap_entries_human,
        ),
        Command::Categories => {
            output_slice(&client.categories().await?, json_output, categories_human)
        }
        Command::Home {
            category,
            age,
            device,
            limit,
        } => {
            let mut request = HomeQuery::new(category.clone())
                .device(*device)
                .limit(*limit);
            if let Some(age) = age {
                request = request.age(*age);
            }
            output_slice(&client.home(request).await?, json_output, home_human)
        }
        Command::Promotion { promotion, limit } => output_slice(
            &client
                .promotion(PromotionQuery::new(promotion.clone()).limit(*limit))
                .await?,
            json_output,
            apps_human,
        ),
        Command::Events { app_id } => output_slice(
            &client.events(app_id.as_str()).await?,
            json_output,
            events_human,
        ),
        Command::Stories { app_id } => output_slice(
            &client.stories(app_id.as_str()).await?,
            json_output,
            stories_human,
        ),
        Command::Devices { app_id } => output_slice(
            &client.device_details(app_id.as_str()).await?,
            json_output,
            devices_human,
        ),
        Command::CheckAll {
            app_id,
            query,
            limit,
        } => check_all(client, app_id, query, *limit, json_output).await,
    }
}

async fn check_all(
    client: &Client,
    app_id: &str,
    query: &str,
    limit: usize,
    json_output: bool,
) -> playhound::Result<()> {
    let mut report = serde_json::Map::new();
    let mut failed = false;
    macro_rules! check {
        ($name:literal, $future:expr) => {
            match $future.await {
                Ok(value) => { report.insert($name.into(), json!({"ok": true, "value": value})); }
                Err(error) => { failed = true; report.insert($name.into(), json!({"ok": false, "error": error.to_string(), "kind": format!("{:?}", error.kind())})); }
            }
        };
    }
    let app = client.app(app_id).await;
    let developer_id = checked_developer_id(&app);
    check!("app", std::future::ready(app));
    check!(
        "search",
        client.search(SearchQuery::new(query).limit(limit))
    );
    check!("list", client.list(ListQuery::default().limit(limit)));
    check!(
        "reviews",
        client.reviews(ReviewQuery::new(app_id).page_size(limit))
    );
    check!(
        "similar",
        client.similar(SimilarQuery::new(app_id).limit(limit))
    );
    check!("developer", async {
        client.developer(developer_id.clone()?).await
    });
    check!("developer-apps", async {
        let query = DeveloperAppsQuery::new(developer_id?).limit(limit);
        client.developer_apps(query).await
    });
    check!("suggestions", client.suggestions(query));
    if json_output {
        println!(
            "{}",
            serde_json::to_string_pretty(&Value::Object(report)).expect("JSON serialization")
        );
    } else {
        for (name, result) in &report {
            let status = if result["ok"].as_bool() == Some(true) {
                "OK"
            } else {
                "FAILED"
            };
            println!("{name:14} {status}");
            if status == "FAILED" {
                println!(
                    "               {}",
                    result["error"].as_str().unwrap_or("unknown error")
                );
            }
        }
    }
    if failed {
        Err(Error::UnexpectedResponse {
            operation: "check-all",
            message: "one or more checks failed".into(),
        })
    } else {
        Ok(())
    }
}

/// The developer checks take their ID from the application details. Without one
/// they fail: skipping them would hide that Google moved the ID.
fn checked_developer_id(
    app: &playhound::Result<playhound::AppDetails>,
) -> playhound::Result<String> {
    let app = app.as_ref().map_err(Clone::clone)?;
    let developer_id = app.overview.developer_id.clone();
    developer_id.ok_or_else(|| Error::UnexpectedResponse {
        operation: "app",
        message: "the details have no developer ID".into(),
    })
}

fn output<T: Serialize>(value: &T, json_output: bool, human: fn(&T)) -> playhound::Result<()> {
    if json_output {
        println!(
            "{}",
            serde_json::to_string_pretty(value).map_err(|error| Error::Parse {
                operation: "CLI JSON",
                message: error.to_string()
            })?
        );
    } else {
        human(value);
    }
    Ok(())
}

fn output_slice<T: Serialize>(
    value: &[T],
    json_output: bool,
    human: fn(&[T]),
) -> playhound::Result<()> {
    if json_output {
        println!(
            "{}",
            serde_json::to_string_pretty(value).map_err(|error| Error::Parse {
                operation: "CLI JSON",
                message: error.to_string()
            })?
        );
    } else {
        human(value);
    }
    Ok(())
}

fn app_human(app: &playhound::AppDetails) {
    println!("{} ({})", app.overview.title, app.overview.app_id);
    if let Some(developer) = &app.overview.developer {
        println!("Developer: {developer}");
    }
    if let Some(score) = app.overview.score {
        println!("Score:     {score:.2}");
    }
    if let Some(installs) = &app.overview.installs_text {
        println!("Installs:  {installs}");
    }
    match app.availability {
        Some(Availability::PreRegistration) => println!("Status:    pre-registration"),
        Some(Availability::Unavailable) => println!("Status:    not available in this country"),
        Some(Availability::Available) => {}
        _ => println!("Status:    unknown"),
    }
    if let Some(version) = &app.version {
        println!("Version:   {version}");
    }
}

/// One entry of the `apps` output, in the shape of a `check-all` entry.
#[derive(Serialize)]
struct AppLookup<'a> {
    app_id: &'a str,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<&'a playhound::AppDetails>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
}

impl<'a> AppLookup<'a> {
    fn new(app_id: &'a str, result: &'a playhound::Result<playhound::AppDetails>) -> Self {
        let error = result.as_ref().err();
        Self {
            app_id,
            ok: result.is_ok(),
            value: result.as_ref().ok(),
            error: error.map(ToString::to_string),
            kind: error.map(|error| format!("{:?}", error.kind())),
        }
    }
}

/// Returns the first error other than a missing application.
fn first_failure<T>(results: Vec<playhound::Result<T>>) -> playhound::Result<()> {
    results
        .into_iter()
        .filter_map(Result::err)
        .find(|error| error.kind() != ErrorKind::NotFound)
        .map_or(Ok(()), Err)
}

fn lookups_human(lookups: &[AppLookup<'_>]) {
    for lookup in lookups {
        match (lookup.value, &lookup.error) {
            (Some(app), _) => app_human(app),
            (None, error) => println!(
                "{}: {}",
                lookup.app_id,
                error.as_deref().unwrap_or("unknown error")
            ),
        }
    }
}

fn apps_human(apps: &[playhound::AppOverview]) {
    for (index, app) in apps.iter().enumerate() {
        println!("{:>3}. {} ({})", index + 1, app.title, app.app_id);
        if let Some(developer) = &app.developer {
            println!("     {developer}");
        }
    }
}

fn developer_human(developer: Option<&playhound::Developer>) {
    let Some(developer) = developer else {
        println!("No developer profile");
        return;
    };
    println!("{} ({})", developer.name, developer.developer_id);
    println!("Page:      {}", developer.store_url);
    if let Some(website) = &developer.website {
        println!("Website:   {website}");
    }
    if let Some(description) = &developer.description {
        println!("{description}");
    }
}

fn reviews_human(reviews: &[playhound::Review]) {
    for review in reviews {
        println!(
            "[{}/5] {}: {}{}",
            review.score,
            review.user_name,
            title_prefix(review.title.as_deref()),
            review.text.as_deref().unwrap_or("")
        );
    }
}

fn title_prefix(title: Option<&str>) -> String {
    title.map_or_else(String::new, |title| format!("{title} - "))
}

fn versions_human(versions: &[playhound::ReviewVersion]) {
    for version in versions {
        let date = version
            .date
            .map_or_else(|| "unknown date".to_owned(), |date| date.to_string());
        println!(
            "[{}/5] {date}: {}{}",
            version.score,
            title_prefix(version.title.as_deref()),
            version.text.as_deref().unwrap_or("")
        );
    }
}

fn events_human(events: &[playhound::AppEvent]) {
    for event in events {
        let kind = event.kind_text.as_deref().unwrap_or("Unknown");
        println!("[{kind}] {}", event.title);
        if let (Some(start), Some(end)) = (event.start, event.end) {
            println!("     {start} to {end}");
        }
    }
}

fn stories_human(stories: &[playhound::EditorialStory]) {
    for story in stories {
        println!("{}", story.title);
        if let Some(subtitle) = &story.subtitle {
            println!("     {subtitle}");
        }
        println!("     {}", story.url);
    }
}

fn suggestions_human(values: &[String]) {
    for value in values {
        println!("{value}");
    }
}

fn sitemap_files_human(files: &[SitemapFile]) {
    for file in files {
        println!("{file}");
    }
}

fn sitemap_entries_human(entries: &[SitemapEntry]) {
    for entry in entries {
        match &entry.app_id {
            Some(app_id) => println!("{:?}: {app_id}", entry.kind),
            None => println!("{:?}: {}", entry.kind, entry.url),
        }
    }
}

fn categories_human(categories: &[playhound::CategoryInfo]) {
    for info in categories {
        println!("{:<24} {}", info.category.as_str(), info.name);
    }
}

fn home_human(rows: &[HomeRow]) {
    for row in rows {
        println!("{}", row.title);
        apps_human(&row.apps);
    }
}

fn devices_human(devices: &[playhound::DeviceDetails]) {
    for details in devices {
        let device = format!("{:?}:", details.device);
        let score = details
            .score
            .map_or_else(|| "no rating".to_owned(), |score| format!("{score:.2}"));
        let screenshots = details.screenshot_urls.len();
        print!("{device:12} {score}, screenshots: {screenshots}");
        for integration in &details.integrations {
            print!(", {}", integration.name);
        }
        println!();
    }
}

fn print_error(error: &Error, json_output: bool) {
    if json_output {
        eprintln!(
            "{}",
            json!({"ok": false, "error": error.to_string(), "kind": format!("{:?}", error.kind())})
        );
    } else {
        eprintln!("error: {error}");
    }
}

fn exit_code(error: &Error) -> ExitCode {
    ExitCode::from(match error.kind() {
        ErrorKind::InvalidInput | ErrorKind::Configuration => 2,
        ErrorKind::NotFound => 3,
        ErrorKind::RateLimited => 4,
        ErrorKind::HttpStatus
        | ErrorKind::RpcStatus
        | ErrorKind::Transport
        | ErrorKind::ResponseTooLarge => 5,
        ErrorKind::UnexpectedResponse | ErrorKind::Parse => 6,
        _ => 1,
    })
}

fn init_tracing(verbosity: u8) {
    let fallback = match verbosity {
        0 => "warn",
        1 => "info",
        _ => "debug",
    };
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| fallback.into()),
        )
        .with_writer(std::io::stderr)
        .try_init();
}

fn parse_price(value: &str) -> Result<PriceFilter, String> {
    match value.to_ascii_lowercase().as_str() {
        "all" => Ok(PriceFilter::All),
        "free" => Ok(PriceFilter::Free),
        "paid" => Ok(PriceFilter::Paid),
        _ => Err("expected all, free, or paid".into()),
    }
}
fn parse_review_sort(value: &str) -> Result<ReviewSort, String> {
    match value.to_ascii_lowercase().as_str() {
        "newest" => Ok(ReviewSort::Newest),
        "rating" => Ok(ReviewSort::Rating),
        "helpfulness" => Ok(ReviewSort::Helpfulness),
        _ => Err("expected newest, rating, or helpfulness".into()),
    }
}
fn parse_cluster(value: &str) -> Result<AppCluster, String> {
    match value.to_ascii_lowercase().as_str() {
        "similar" => Ok(AppCluster::Similar),
        "same-developer" => Ok(AppCluster::SameDeveloper),
        _ => Err("expected similar or same-developer".into()),
    }
}
fn parse_age(value: &str) -> Result<AgeRange, String> {
    match value.to_ascii_lowercase().as_str() {
        "five-and-under" | "5" => Ok(AgeRange::FiveAndUnder),
        "six-to-eight" | "6-8" => Ok(AgeRange::SixToEight),
        "nine-and-up" | "9+" => Ok(AgeRange::NineAndUp),
        _ => Err("expected five-and-under, six-to-eight, or nine-and-up".into()),
    }
}
fn parse_sentiment(value: &str) -> Result<ReviewSentiment, String> {
    match value.to_ascii_lowercase().as_str() {
        "positive" => Ok(ReviewSentiment::Positive),
        "critical" => Ok(ReviewSentiment::Critical),
        _ => Err("expected positive or critical".into()),
    }
}
fn parse_device_type(value: &str) -> Result<DeviceType, String> {
    match value.to_ascii_lowercase().as_str() {
        "phone" => Ok(DeviceType::Phone),
        "tablet" => Ok(DeviceType::Tablet),
        "watch" => Ok(DeviceType::Watch),
        "chromebook" => Ok(DeviceType::Chromebook),
        "tv" => Ok(DeviceType::Tv),
        "car" => Ok(DeviceType::Car),
        "pc" => Ok(DeviceType::Pc),
        "xr" => Ok(DeviceType::Xr),
        _ => Err("expected phone, tablet, watch, chromebook, tv, car, pc, or xr".into()),
    }
}

fn parse_promotion(value: &str) -> Result<Promotion, Error> {
    match value {
        "pre-registration-games" => Ok(Promotion::PreRegistrationGames),
        "early-access-games" => Ok(Promotion::EarlyAccessGames),
        "tablet-apps" => Ok(Promotion::TabletApps),
        "chromebook-apps" => Ok(Promotion::ChromebookApps),
        "watch-apps" => Ok(Promotion::WatchApps),
        "watch-faces" => Ok(Promotion::WatchFaces),
        "car-streaming" => Ok(Promotion::CarStreaming),
        "tv-games" => Ok(Promotion::TvGames),
        "pc-games" => Ok(Promotion::PcGames),
        // The library accepts any identifier, but Google answers a mistyped name
        // with an empty list.
        id if id.starts_with("promotion_") => id.parse(),
        _ => Err(Error::InvalidInput {
            field: "promotion",
            message:
                "expected a name such as tv-games or an identifier that starts with promotion_"
                    .into(),
        }),
    }
}

#[cfg(test)]
#[path = "../tests/unit/cli.rs"]
mod tests;
