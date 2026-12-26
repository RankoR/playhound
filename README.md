# PlayHound

[![CI](https://github.com/RankoR/playhound/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/RankoR/playhound/actions/workflows/ci.yml)
[![Publish to crates.io](https://github.com/RankoR/playhound/actions/workflows/publish.yml/badge.svg)](https://github.com/RankoR/playhound/actions/workflows/publish.yml)
[![crates.io](https://img.shields.io/crates/v/playhound.svg?cacheSeconds=300)](https://crates.io/crates/playhound)

PlayHound is an unofficial, typed Google Play metadata scraper for Rust. It
provides:

- an async-first Rust library;
- an optional native blocking client;
- a command-line interface;
- application details, events, editorial stories, search, collections, similar
  applications, developers, promotions, reviews, and suggestions;
- HTTP, HTTPS, SOCKS5, and SOCKS5h proxy support;
- localized requests, throttling, bounded retries, and response-size limits;
- Serde-compatible public models and structured errors.

Google Play does not provide a supported public API for this storefront data.
Its HTML and internal RPC response formats can change without notice. Use
conservative request rates, cache responses where appropriate, and comply with
all applicable terms and laws.

## Contents

- [Capabilities](#capabilities)
- [Installation](#installation)
- [Feature flags](#feature-flags)
- [Quick start](#quick-start)
- [Async library API](#async-library-api)
- [Blocking library API](#blocking-library-api)
- [Client configuration](#client-configuration)
- [Localization](#localization)
- [Proxies](#proxies)
- [Retries and rate limiting](#retries-and-rate-limiting)
- [Result models](#result-models)
- [Errors](#errors)
- [CLI installation](#cli-installation)
- [CLI command reference](#cli-command-reference)
- [CLI configuration and environment variables](#cli-configuration-and-environment-variables)
- [Operational notes](#operational-notes)
- [Testing](#testing)
- [MSRV and platforms](#msrv-and-platforms)
- [License](#license)

## Capabilities

| Operation | Rust API | CLI | Result |
| --- | --- | --- | --- |
| Application details | `Client::app` | `playhound app` | `AppDetails` |
| Details of many applications | `Client::apps` | `playhound apps` | `Vec<Result<AppDetails>>` |
| Search | `Client::search` | `playhound search` | `Vec<AppOverview>` |
| Collections | `Client::list` | `playhound list` | `Vec<AppOverview>` |
| Similar applications | `Client::similar` | `playhound similar` | `Vec<AppOverview>` |
| Applications of a developer | `Client::developer_apps` | `playhound developer-apps` | `Vec<AppOverview>` |
| Developer profile | `Client::developer` | `playhound developer` | `Option<Developer>` |
| Promotions | `Client::promotion` | `playhound promotion` | `Vec<AppOverview>` |
| Events and offers | `Client::events` | `playhound events` | `Vec<AppEvent>` |
| Editorial stories | `Client::stories` | `playhound stories` | `Vec<EditorialStory>` |
| Rating and screenshots by device | `Client::device_details` | `playhound devices` | `Vec<DeviceDetails>` |
| Reviews | `Client::reviews` | `playhound reviews` | `Page<Review>` |
| One review | `Client::review` | `playhound review` | `Review` |
| Versions of a review | `Client::review_history` | `playhound review-history` | `Vec<ReviewVersion>` |
| Rows of the store home and category pages | `Client::home` | `playhound home` | `Vec<HomeRow>` |
| Suggestions | `Client::suggestions` | `playhound suggest` | `Vec<String>` |
| Sitemap files of the catalogue | `Client::sitemap_index` | `playhound sitemap-index` | `Vec<SitemapFile>` |
| Pages of one sitemap file | `Client::sitemap` | `playhound sitemap` | `Vec<SitemapEntry>` |
| Store categories | `Client::categories` | `playhound categories` | `Vec<CategoryInfo>` |

Application details include localized descriptions, exact price micros, rating
statistics, install ranges, developer contact information, media URLs, content
rating, release information, version information, and release notes when Google
supplies them.

Search supports free/paid filtering and follows continuation pages. Google Play
returns at most about 250 results for a term, so a requested limit is an upper
bound rather than a guaranteed result count.

Collections support the top-free, top-paid, top-grossing, new-free, new-paid,
and trending charts, all modeled categories, child age filters, and
forward-compatible custom collection and category values.

## Installation

### Async library only

The default feature builds the CLI. Disable it when PlayHound is used only as a
library:

```toml
[dependencies]
playhound = { version = "0.4", default-features = false }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

### Blocking library

```toml
[dependencies]
playhound = { version = "0.4", default-features = false, features = ["blocking"] }
```

### Library and CLI

```toml
[dependencies]
playhound = "0.4"
```

During local development, a path dependency can be used:

```toml
[dependencies]
playhound = { path = "../google-play-scraper", default-features = false }
```

## Feature flags

| Feature | Default | Purpose |
| --- | --- | --- |
| `cli` | Yes | Builds the `playhound` binary and its CLI/runtime dependencies. |
| `blocking` | No | Enables `playhound::blocking::Client` using Reqwest's native blocking client. |

The asynchronous `playhound::Client` is always available. Enabling
`blocking` adds the synchronous API; it does not replace the async client.

PlayHound enables none of Reqwest's decompression features, so it does not change
how other Reqwest clients in the same build treat compressed responses. It asks
for gzip and unpacks it itself.

## Quick start

```rust
use playhound::{Client, SearchQuery};

#[tokio::main]
async fn main() -> playhound::Result<()> {
    let client = Client::new()?;
    let apps = client
        .search(SearchQuery::new("example query").limit(10))
        .await?;

    for app in apps {
        println!("{} ({})", app.title, app.app_id);
    }

    Ok(())
}
```

All network operations return `playhound::Result<T>`. Inputs are validated
before transmission.

## Async library API

### Application details

`Client::app` accepts an application ID directly:

```rust
use playhound::Client;

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let app = client.app("com.example.app").await?;

println!("{}", app.overview.title);
println!("{:?}", app.version);
println!("{:?}", app.overview.description);
# Ok(())
# }
```

Use `AppRequest` to override the locale for one request:

```rust
use playhound::{AppRequest, Client, Locale};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let request = AppRequest::new("com.example.app")
    .locale(Locale::new("de", "de")?);
let app = client.app(request).await?;
# Ok(())
# }
```

Fetch many applications with `Client::apps`. One HTTP request carries 50 of
them, and every requested ID gets its own result in the same order:

```rust
use playhound::{AppsRequest, Client};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let ids = ["com.example.one", "com.example.two"];
for (id, app) in ids.iter().zip(client.apps(AppsRequest::new(ids)).await?) {
    match app {
        Ok(app) => println!("{id}: {}", app.overview.title),
        Err(error) => println!("{id}: {error}"),
    }
}
# Ok(())
# }
```

When Google refuses a details call or its answer cannot be read, PlayHound logs
a warning and reads the details page of the website instead, one page for each
such application. `.web_page_fallback(false)` on the client builder turns this
off; see [Website fallback](#website-fallback).

A connection failure, a rate limit, a block, or three requests in a row with an
HTTP error status end the operation. Finished results stay, and every application
without an answer gets that error. An answer above the response-size limit
fails all applications of its request.

### Search

```rust
use playhound::{Client, PriceFilter, SearchQuery};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let apps = client
    .search(
        SearchQuery::new("example query")
            .limit(20)
            .price(PriceFilter::Free),
    )
    .await?;
# Ok(())
# }
```

`PriceFilter` values are:

- `PriceFilter::All`;
- `PriceFilter::Free`;
- `PriceFilter::Paid`.

The default search limit is 20. Limits must be nonzero and fit in a signed
32-bit wire value. Google returns up to 50 results per request and at most about
250 for a term. If fetching or parsing a continuation page fails, the error is
returned rather than partial results from earlier pages.

When Google refuses the search call, PlayHound logs a warning and reads the
search page of the website instead, which may hold fewer results.
`.web_page_fallback(false)` on the client builder turns this off.

### Collections

```rust
use playhound::{AgeRange, Category, Client, Collection, ListQuery};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let apps = client
    .list(
        ListQuery::new(Collection::TopFree, Category::Education)
            .age(AgeRange::SixToEight)
            .limit(25),
    )
    .await?;
# Ok(())
# }
```

`ListQuery::default()` requests the top-free `APPLICATION` collection with
a limit of 50. A chart holds at most 200 applications, and many are shorter, so
a larger limit has no effect. An unknown collection or category usually returns
an empty list, not an error. Google ignores an unknown suffix after `_`:
`topselling_free_tablet` returns the ordinary `topselling_free` chart.

Supported collection values:

| Rust value | Wire/CLI value |
| --- | --- |
| `Collection::TopFree` | `topselling_free` |
| `Collection::TopPaid` | `topselling_paid` |
| `Collection::TopGrossing` | `topgrossing` |
| `Collection::TopNewFree` | `topselling_new_free` |
| `Collection::TopNewPaid` | `topselling_new_paid` |
| `Collection::Trending` | `movers_shakers` |

Google fills `topselling_new_paid` for few categories and leaves it empty for
the rest.

Supported age values, which restrict a chart to applications for children of
that age:

| Rust value | CLI values |
| --- | --- |
| `AgeRange::FiveAndUnder` | `five-and-under`, `5` |
| `AgeRange::SixToEight` | `six-to-eight`, `6-8` |
| `AgeRange::NineAndUp` | `nine-and-up`, `9+` |

The modeled category wire values are:

```text
GAME
FAMILY
APPLICATION
ANDROID_WEAR
ART_AND_DESIGN
AUTO_AND_VEHICLES
BEAUTY
BOOKS_AND_REFERENCE
BUSINESS
COMICS
COMMUNICATION
DATING
EDUCATION
ENTERTAINMENT
EVENTS
FINANCE
FOOD_AND_DRINK
HEALTH_AND_FITNESS
HOUSE_AND_HOME
LIBRARIES_AND_DEMO
LIFESTYLE
MAPS_AND_NAVIGATION
MEDICAL
MUSIC_AND_AUDIO
NEWS_AND_MAGAZINES
PARENTING
PERSONALIZATION
PHOTOGRAPHY
PRODUCTIVITY
SHOPPING
SOCIAL
SPORTS
TOOLS
TRAVEL_AND_LOCAL
VIDEO_PLAYERS
WATCH_FACE
WEATHER
GAME_ACTION
GAME_ADVENTURE
GAME_ARCADE
GAME_BOARD
GAME_CARD
GAME_CASINO
GAME_CASUAL
GAME_EDUCATIONAL
GAME_MUSIC
GAME_PUZZLE
GAME_RACING
GAME_ROLE_PLAYING
GAME_SIMULATION
GAME_SPORTS
GAME_STRATEGY
GAME_TRIVIA
GAME_WORD
FAMILY_ACTION
FAMILY_BRAINGAMES
FAMILY_CREATE
FAMILY_EDUCATION
FAMILY_MUSICVIDEO
FAMILY_PRETEND
ANDROID_AUTO_PROJECTED
```

`Collection` and `Category` are forward-compatible. Unknown printable
values can be parsed or created explicitly:

```rust
use playhound::{Category, Collection};

let collection: Collection = "future_collection".parse()?;
let category = Category::custom("FUTURE_CATEGORY")?;
# Ok::<(), playhound::Error>(())
```

### Similar applications

Google Play shows two groups of applications with an application: similar ones,
and others of the same developer.

```rust
use playhound::{AppCluster, Client, SimilarQuery};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let similar = client
    .similar(SimilarQuery::new("com.example.app").limit(100))
    .await?;
let siblings = client
    .similar(SimilarQuery::new("com.example.app").cluster(AppCluster::SameDeveloper))
    .await?;
# Ok(())
# }
```

The default limit is 20. Google returns up to 50 applications in the first
request, 100 in each further one, and usually fewer than 200 in all. The result
depends on the country and does not hold the application itself. It is empty when
Google shows no such group, for example for a new application or for the only
application of a developer. If fetching or parsing a continuation page fails, the
error is returned rather than partial results.

### Developers

`developer_apps` lists the applications of a developer, and `developer` reads
the public profile. Both take the numeric developer ID. Every developer has one,
with or without a branded page, and application details hold it:

```rust
use playhound::{Client, DeveloperAppsQuery};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let app = client.app("com.example.app").await?;
if let Some(id) = app.overview.developer_id {
    let apps = client
        .developer_apps(DeveloperAppsQuery::new(id.as_str()).limit(100))
        .await?;
    let profile = client.developer(id).await?;
    println!("{} applications, {profile:?}", apps.len());
}
# Ok(())
# }
```

The default limit is 20. Google lists at most about 150 applications of one
developer, and only those of the requested country. The list is empty for an
unknown ID and for a developer without applications in the country; Google gives
the same answer for both. If fetching or parsing a continuation page fails, the
error is returned rather than partial results.

Only a developer with a branded page has a profile. For any other developer, and
for an unknown ID, `developer` returns `None`.

A developer name is not an ID and fails validation. Search and collection
results hold only the name; get the ID from the details of one of the
applications, or list the others at once with `AppCluster::SameDeveloper`. With
nothing but the exact name, search for `pub:<name>`.

### Promotions

A promotion is a list of applications that Google puts together for the
storefront, for example the games in pre-registration. The top charts are
[collections](#collections).

```rust
use playhound::{Client, Promotion, PromotionQuery};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let apps = client
    .promotion(PromotionQuery::new(Promotion::PreRegistrationGames).limit(100))
    .await?;
# Ok(())
# }
```

| Rust value | CLI value | Content |
| --- | --- | --- |
| `Promotion::PreRegistrationGames` | `pre-registration-games` | Games in pre-registration |
| `Promotion::EarlyAccessGames` | `early-access-games` | Games in early access |
| `Promotion::TabletApps` | `tablet-apps` | Applications for tablets |
| `Promotion::ChromebookApps` | `chromebook-apps` | Applications for Chromebooks |
| `Promotion::WatchApps` | `watch-apps` | Applications for watches |
| `Promotion::WatchFaces` | `watch-faces` | Watch faces |
| `Promotion::CarStreaming` | `car-streaming` | Streaming applications for cars |
| `Promotion::TvGames` | `tv-games` | Games for TVs |
| `Promotion::PcGames` | `pc-games` | Games for PCs |

The default limit is 50. Most promotions hold between 20 and 110 applications,
and the content depends on the country. PlayHound removes duplicates and follows
continuation pages; a failed page is an error, not a partial result.

Google does not document the identifiers behind these values and can drop or
rename them at any time. An unknown identifier gives an empty list, not an
error, so treat an empty list as a sign that the identifier may be gone. The
website uses the same identifiers in links of the form
`https://play.google.com/store/apps/collection/<ID>`, and any of them can be
passed as a custom value:

```rust
let promotion: playhound::Promotion = "promotion_example".parse()?;
# Ok::<(), playhound::Error>(())
```

Promotions of books and films are always empty.

### Events and offers

Developers announce events, offers, and major updates on the page of an
application. `Client::events` reads them with one request for the list and one
for all details:

```rust
use playhound::{AppEventKind, Client};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
for event in client.events("com.example.app").await? {
    if event.kind == Some(AppEventKind::Offer) {
        println!("{} until {:?}", event.title, event.end);
    }
}
# Ok(())
# }
```

The list depends on the country. It is empty both when an application announces
nothing and when the application ID does not exist. Google sometimes answers
with an empty list by mistake, so PlayHound asks once more before it reports an
empty list. An event without readable details is left out; the call fails when
that leaves none. Pass an `AppRequest` to override the locale.

### Editorial stories

`Client::stories` lists the stories by the Google Play editors that feature an
application:

```rust
use playhound::Client;

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
for story in client.stories("com.example.app").await? {
    println!("{}: {}", story.title, story.url);
}
# Ok(())
# }
```

The list depends on the country, and it is empty for most applications and for
an application ID that does not exist. Google changes the order of the stories
from call to call. PlayHound does not read the text of a story.

### Device details

A listing shows other ratings and screenshots on a watch than on a phone.
`Client::device_details` reads them for all device types with one request:

```rust
use playhound::Client;

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
for details in client.device_details("com.example.app").await? {
    println!("{:?}: {:?}", details.device, details.score);
}
# Ok(())
# }
```

Each entry has the rating by users of the device type, the screenshots, and the
integrations that Google Play points out, such as Android Auto, Health Connect,
or widgets. Google leaves some integrations out of a part of its answers.

There is an entry for every `DeviceType`, also for those that the application
does not run on: `AppDetails::wear_os` and `AppDetails::pc_version` tell whether
there is a version for watches or computers. If Google rejects the part of the
request for one device type, the whole call fails.

The rating is `None` for a device type without ratings. Google sends the numbers
of phones, televisions, or cars instead, and PlayHound leaves them out. It cannot
do that for screenshots: without screenshots made for a device type, Google sends
those of a similar type and does not mark them.

### Reviews

```rust
use playhound::{Client, ReviewQuery, ReviewSort};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let page = client
    .reviews(
        ReviewQuery::new("com.example.app")
            .sort(ReviewSort::Newest)
            .page_size(50),
    )
    .await?;

for review in &page.items {
    println!("[{}/5] {}", review.score, review.user_name);
}
# Ok(())
# }
```

`ReviewSort` values are `Newest`, `Rating`, and `Helpfulness`. The
default is newest-first with a page size of 100; the largest accepted page size
is 4500. Google Play returns an empty review list both when an application has
no reviews in the requested locale and when the application ID does not exist,
so `reviews` returns an empty `Page` in both cases.

Filters narrow the list on Google's side:

```rust
use playhound::{Client, DeviceType, ReviewQuery};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let page = client
    .reviews(
        ReviewQuery::new("com.example.app")
            .score(1)
            .device_type(DeviceType::Tablet)
            .keyword("login"),
    )
    .await?;
# Ok(())
# }
```

| Filter | Keeps reviews |
| --- | --- |
| `score` | with this number of stars, 1 through 5 |
| `sentiment` | that Google selected as positive (4 or 5 stars) or critical (1 to 3 stars) |
| `device_type` | written on a phone, tablet, watch, Chromebook, TV, car, PC, or XR device |
| `keyword` | that contain a word or phrase, also in an inflected form |
| `device_codename` | written on one device model, by its Android codename (`Build.DEVICE`) |
| `app_version_code` | written for one build, by its Android version code |

Google leaves many reviews, mostly short ones, out of both `sentiment` groups.
Use `score` when you need every review.

Google searches for a `keyword` only when the country is `us` and answers with an
empty list for any other country, so PlayHound returns `InvalidInput` there. The
language still selects the reviews: `Locale::new("de", "us")` searches German
reviews. A keyword page can hold fewer reviews than requested, and Google changes
the text slightly, for example it can drop emoji. `score` and `sentiment` next to
`keyword` can match an earlier version of an edited review, so check
`Review::score` when it matters.

Google combines the filters, with four exceptions. It refuses `keyword` together
with `ReviewSort::Rating`. It ignores `app_version_code` next to `keyword`,
`score` next to `sentiment`, and `device_type` next to `device_codename`.
PlayHound returns `InvalidInput` for these four pairs, because the answer would
hold reviews that you excluded.

Review pagination tokens are opaque. Pass them back unchanged and keep the sort
order and the filters of the first request. A token does not hold the filters:
without them the next page is not filtered.

```rust
use playhound::{Client, ReviewQuery};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let first = client
    .reviews(ReviewQuery::new("com.example.app").page_size(50))
    .await?;

if let Some(token) = first.next_page_token {
    let second = client
        .reviews(
            ReviewQuery::new("com.example.app")
                .page_size(50)
                .page_token(token),
        )
        .await?;
    println!("second page: {} reviews", second.items.len());
}
# Ok(())
# }
```

Do not log or interpret `PageToken` values. Its `Debug` implementation
reveals only the token length; `expose()` is available when the raw value is
needed for persistence or a subsequent request.

#### One review and its earlier versions

`review` fetches one review by its ID, and `review_history` every version of it:

```rust
use playhound::Client;

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let review = client.review("com.example.app", "<REVIEW_ID>").await?;
println!("now {} stars", review.score);

let versions = client
    .review_history("com.example.app", &review.id)
    .await?;
if let Some(first) = versions.last() {
    println!("{} stars at first", first.score);
}
# Ok(())
# }
```

Versions are newest first, and the first entry is the current one. A review that
was never edited has one entry. One entry does not prove that, because Google
keeps no history for some reviews and does not mark every edited one. The review
is found whatever the language and country of the client are. A review that does
not exist, or that belongs to another application, is `Error::ReviewNotFound`.

### Search suggestions

```rust
use playhound::{Client, SuggestionQuery};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let suggestions = client
    .suggestions(SuggestionQuery::new("example"))
    .await?;
# Ok(())
# }
```

A string can be passed directly when no per-request locale is needed:

```rust
# async fn example() -> playhound::Result<()> {
let client = playhound::Client::new()?;
let suggestions = client.suggestions("example").await?;
# Ok(())
# }
```

### Sitemaps

Google publishes sitemaps of the whole store for crawlers. No other source
lists the complete catalogue, with new and unpopular applications too:

```rust
use playhound::Client;

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let files = client.sitemap_index().await?;

for file in files.iter().take(3) {
    for entry in client.sitemap(file).await? {
        if let Some(app_id) = entry.app_id {
            println!("{app_id}");
        }
    }
}
# Ok(())
# }
```

There are about 90,000 files. One has about 400 pages, of which about 50 are
applications and most are books. The order looks random, so there is no way to
look up one application. All files together are about 20 GB of downloads: decide
how many you need, and set a request rate with `requests_per_second`.

`SitemapKind` tells applications, games for Windows, books, audiobooks, series,
book lists, authors, editorial stories, and events apart; a page of an unknown
kind is `Other`. `app_id` is set for applications and for games for Windows. An
application in a sitemap can be missing or not offered in your country.

File names change with every build of the catalogue. Read the index again before
each run instead of keeping the list. `SitemapFile` accepts only files in the
sitemap directory of Google Play.

A file is about 250 KB and unpacks to about 8 MB. `max_response_bytes` limits
the unpacked size too.

### Categories

```rust
use playhound::{Category, Client};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;

for info in client.categories().await? {
    if info.parent == Some(Category::Game) {
        println!("{}: {}", info.category, info.name);
    }
}
# Ok(())
# }
```

This is the category menu of the store, with names in the default locale of the
client. `parent` is `Category::Game` for a category of games and
`Category::Family` for a theme of the kids category.

The menu depends on the country: some countries list the `FAMILY_*` themes and
others only the kids category. It never lists `APPLICATION`, which stands for
all applications. A category that PlayHound does not know is
`Category::Custom`. A listed category can have empty charts.

### Store home and category pages

```rust
use playhound::{Category, Client, DeviceType, HomeQuery};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
let rows = client
    .home(HomeQuery::new(Category::Game).device(DeviceType::Tv).limit(10))
    .await?;

for row in rows {
    println!("{}: {} applications", row.title, row.apps.len());
}
# Ok(())
# }
```

`Category::Application` and `Category::Game` are the two home pages of the
store. Any other category is the page of that category. `HomeQuery::default()`
is the home page of applications on a phone, with at most 20 rows.

**These rows are not stable.** Google composes the page anew for each visit: the
rows, their order, and their applications change between two calls. They depend
on the country and may depend on the region of the caller. Do not use them as a
ranking; use collections for that.

- `.device(...)` selects the page for another `DeviceType`: `Tablet`, `Watch`,
  `Chromebook`, `Tv`, `Car`, `Xr`, or `Pc`. Only the two home pages exist for
  these, and only `Category::Game` for `Pc`.
- `.age(...)` works only with `Category::Family` on a phone. Google ignores it
  everywhere else, so PlayHound rejects other combinations.
- A row has at most 50 applications. `more_url` is the store page with the full
  list.
- Some category pages have no rows, such as the `FAMILY_*` themes. The result is
  empty then.

## Blocking library API

Enable the `blocking` feature and use `playhound::blocking::Client`. The
operation and request types are shared with the async client:

```rust
use playhound::{
    PriceFilter, ReviewQuery, SearchQuery,
    blocking::Client,
};

fn main() -> playhound::Result<()> {
    let client = Client::new()?;

    let apps = client.search(
        SearchQuery::new("example query")
            .limit(10)
            .price(PriceFilter::All),
    )?;

    let reviews = client.reviews(
        ReviewQuery::new("com.example.app").page_size(25),
    )?;

    println!("{} apps, {} reviews", apps.len(), reviews.items.len());
    Ok(())
}
```

The blocking implementation uses Reqwest's native blocking client and does not
create an async runtime internally. Do not call it directly from an async task;
use the async client or move blocking work to an appropriate blocking thread.

## Client configuration

Both clients provide the same builder options:

```rust
use std::{num::NonZeroU32, time::Duration};
use playhound::{Client, Locale, Proxy, RetryPolicy};

let client = Client::builder()
    .default_locale(Locale::new("en", "us")?)
    .proxy(Proxy::all("socks5h://127.0.0.1:1080")?)
    .use_system_proxy(false)
    .request_timeout(Duration::from_secs(30))
    .connect_timeout(Duration::from_secs(10))
    .max_response_bytes(32 * 1024 * 1024)
    .requests_per_second(NonZeroU32::new(2).expect("nonzero"))
    .retry_policy(
        RetryPolicy::exponential(2)
            .base_delay(Duration::from_millis(250))
            .max_delay(Duration::from_secs(3))
            .honor_retry_after(true),
    )
    .build()?;
# Ok::<(), playhound::Error>(())
```

Default configuration:

| Setting | Default |
| --- | --- |
| Locale | `en` / `us` |
| Environment/system proxy discovery | Enabled |
| Request timeout | 30 seconds |
| Connection timeout | 10 seconds |
| Maximum response body, compressed and unpacked | 32 MiB |
| Client-side rate limit | Disabled |
| Retries | Disabled |
| TLS certificate verification | Enabled |
| Website fallback | Enabled |

Timeouts, the maximum response size, and a request interval must be nonzero, and
the interval is at most a year. A retry policy's maximum delay must not be shorter
than its base delay.

`danger_accept_invalid_certs(true)` disables server-certificate validation.
It is intentionally named as a dangerous operation and should be limited to
controlled troubleshooting. It should not be used in production.

### Website fallback

When Google refuses the call of `app`, `apps`, or `search`, or its answer cannot
be read, PlayHound requests the page of the website instead. That page has no
signing certificates, for example. Turn it off when such details are not useful:

```rust
let client = playhound::Client::builder()
    .web_page_fallback(false)
    .build()?;
# Ok::<(), playhound::Error>(())
```

There is no second request then, and the error of the call is returned:
`RpcStatus`, `HttpStatus`, `UnexpectedResponse`, or `Parse`. In `apps`, only the
applications of the refused call get it. A missing application is `AppNotFound`
in both cases.

## Localization

`Locale::new(language, country)` validates and normalizes its values:

```rust
use playhound::Locale;

let locale = Locale::new("ET", "EE")?;
assert_eq!(locale.language.as_str(), "et");
assert_eq!(locale.country.as_str(), "ee");
# Ok::<(), playhound::Error>(())
```

Language values use a nonempty BCP-47-style syntax. Country values must contain
exactly two ASCII letters. Locale selection controls the requested storefront
language and country; it does not guarantee that every returned field is
translated.

Set a default locale on the client and override it on individual request types
with their `.locale(...)` method.

## Proxies

Supported proxy URL schemes:

- `http://`;
- `https://`;
- `socks5://`;
- `socks5h://` for proxy-side DNS resolution.

Use `Proxy::all`, `Proxy::http`, or `Proxy::https`:

```rust
use playhound::{Client, Proxy};

let client = Client::builder()
    .proxy(Proxy::http("http://127.0.0.1:8080")?)
    .proxy(Proxy::https("socks5h://127.0.0.1:1080")?)
    .build()?;
# Ok::<(), playhound::Error>(())
```

With no explicit proxy, Reqwest discovers the standard `HTTP_PROXY`,
`HTTPS_PROXY`, `ALL_PROXY`, and `NO_PROXY` variables, including lowercase
variants.

Adding any explicit proxy switches the client to the explicit proxy set and
disables automatic environment proxy discovery. Scheme-specific rules take
precedence over an all-traffic rule. Adding another proxy for the same scope
replaces the previous rule.

Call `.use_system_proxy(false)` to guarantee that environment proxies are not
used:

```rust
let client = playhound::Client::builder()
    .use_system_proxy(false)
    .build()?;
# Ok::<(), playhound::Error>(())
```

Proxy credentials may be embedded in the URL:

```text
http://username:password@proxy.example:8080
socks5h://username:password@proxy.example:1080
```

PlayHound redacts credentials from proxy `Debug` output and transport errors.
Transport errors do not contain the requested URL either. Avoid putting credentials in source code, shell history, or
committed configuration.

## Retries and rate limiting

Retries are disabled by default. Enable a bounded exponential policy explicitly:

```rust
use playhound::{Client, RetryPolicy};

let client = Client::builder()
    .retry_policy(RetryPolicy::exponential(3))
    .build()?;
# Ok::<(), playhound::Error>(())
```

Only transient read-only failures are retried: transport failures, rate limits,
and service-unavailable responses. Other HTTP statuses, rejected storefront
calls, invalid inputs, parsing errors, and upstream response drift are returned
immediately.

A redirect to Google's captcha page is `Error::Blocked` and is not retried
either. Asking again after a few seconds is unlikely to help and may prolong the
block.

A valid server `Retry-After` delay is honored by default and capped by the
configured maximum delay. Set `.honor_retry_after(false)` to always use local
backoff.

Client-side throttling uses a burst capacity of one:

```rust
use std::num::NonZeroU32;

let client = playhound::Client::builder()
    .requests_per_second(NonZeroU32::new(2).expect("nonzero"))
    .build()?;
# Ok::<(), playhound::Error>(())
```

For less than one request per second, set the time between two requests with
`.request_interval(Duration::from_secs(10))`. Both methods change the same
setting, and it also applies to retries and to the pages of one operation.

Rate limiting is per client instance. Clones of a client share its configuration
and limiter.

## Result models

All public result models implement `Serialize` and `Deserialize`. They are
marked `#[non_exhaustive]` so fields and variants can be added compatibly.

### `AppOverview`

Search, collection, and promotion results contain:

- validated `app_id`;
- localized `title`;
- canonical `store_url`;
- optional icon, developer, and numeric developer ID (`developer_id` is `None`
  here because Google omits it from result cards; `AppDetails` has it);
- optional numeric and localized score;
- optional exact `Money`;
- optional free/paid determination for the current price, and the running `Sale`
  with the original price, the discount, and the end of the sale;
- optional price range of in-app products, and whether Play Pass includes the
  application;
- optional localized summary (`None` for collection and search results, which
  carry only the full description);
- optional plain and HTML descriptions. Collection and search results hold the
  text of the developer; `AppDetails` holds Google's translation when the
  developer has no text in the requested language;
- optional genre name, install text, and content rating;
- header image, screenshots, and video.

One search result is an exception. When PlayHound has to read the search page of
the website, its featured first result is a full record: it has the developer ID
and the summary, and its description may be Google's translation.

### `AppDetails`

`AppDetails` contains an `overview: AppOverview` plus optional detailed
metadata:

- origin and original text of a machine-translated description;
- min/max install counts;
- rating/review counts and star histogram;
- availability, including pre-registration, and declarations about in-app
  purchases and ads;
- required Android version;
- developer page, email, website, address, phone, and privacy policy;
- legal name, email, address, and phone of the developer;
- genre ID;
- release date and update timestamp;
- version and recent changes;
- additional comments;
- data-safety declaration;
- permissions, in the groups that Google Play shows. Names and descriptions are
  localized, the `key` of a group is not. Google does not send the names of the
  Android permissions;
- SHA-1 and SHA-256 fingerprints of all signing certificates, or `None` when they
  are unknown: the details come from the page of the website, Google sent none,
  or PlayHound cannot read one of them;
- target and minimum API level;
- all countries where the application is offered;
- support for Wear OS watches, and the version for computers with the system
  requirements of a Windows build;
- position in a chart of the requested country, when Google Play shows one;
- tags of a game, such as `Match 3`, with an `id` that is not localized;
- content descriptors and interactive elements of the content rating;
- `children`, for applications with an audience of children: the ages, the
  approval by teachers, and their notes;
- the badge for applications of a government;
- `from_web_page`, which is `true` when Google refused the details call and
  PlayHound read the page of the website instead. That page has no data-safety
  declaration, certificates, countries, watch support, or notes by teachers.

`score`, `histogram`, `reviews`, `pc_version`, and `chart_rank` describe the
requested country. `ratings`, `countries`, and the install counts are global.

Optional fields are `None` when Google omits them. `available` is `Some(false)`
when the application cannot be installed in the requested country, either
because it is not offered there or because it is still in pre-registration;
`availability` tells the two apart. Both are `None` when Google sends a status
that this version does not know. Google leaves the fields for in-app purchases,
ads, and Play Pass out when they do not apply, so `offers_in_app_purchases`,
`contains_ads`, and `in_play_pass` are `Some(false)` in that case. An empty
vector represents an available collection with no elements.

### `DataSafety`

`AppDetails::data_safety` is what the developer declares on the data-safety page:

- `shared` and `collected`: the data types with their category and purposes, and
  for collected data whether it is `optional`;
- whether data is encrypted in transit, and whether users can ask for its
  deletion, with the links for that;
- whether the application had an independent security review.

It is `None` when the developer has not declared anything, and when
`from_web_page` is `true`. Two empty lists mean that the developer declares
neither collection nor sharing. The names of
categories, types, and purposes do not depend on the locale. A code that this
version does not know becomes `Unknown`.

```rust
use playhound::{Client, DataPurpose};

# async fn example() -> playhound::Result<()> {
let app = Client::new()?.app("com.example.app").await?;
let for_ads = app.data_safety.is_some_and(|safety| {
    safety
        .shared
        .iter()
        .any(|data| data.purposes.contains(&DataPurpose::AdvertisingOrMarketing))
});
# Ok(())
# }
```

### `Developer`

`Developer` contains the numeric `developer_id`, the `name`, and the `store_url`
of the developer page, plus an optional website, plain-text description, icon,
and header image.

### `AppEvent`

An event has its ID, page URL, title, and optional description, start, end, and
image. `kind` is `Event`, `Offer`, or `MajorUpdate`, and `None` for a kind that
this version does not know; `kind_text` is the localized name of the kind.
Google gives no price or code for an offer, only the text.

### `EditorialStory`

A story has its ID, page URL, title, and optional subtitle, section label such as
`From the editors`, and image.

### `Money`

Prices use integer micros to avoid floating-point loss:

```rust
let price = playhound::Money::new(
    1_990_000,
    Some("USD".into()),
    Some("$1.99".into()),
);

assert_eq!(price.micros, 1_990_000);
assert!(!price.is_free());
assert_eq!(price.as_major_units(), 1.99);
```

`as_major_units()` is intended for display. Use `micros` for exact
comparison and storage.

### `SitemapEntry`

`SitemapEntry` has the page address, its `SitemapKind`, and the application ID
when the page belongs to one.

### `HomeRow`

`HomeRow` has the localized title, the applications as `AppOverview` values with
the same fields as collection results, and `more_url`.

### `CategoryInfo`

`CategoryInfo` has the `Category`, its localized name, and the parent category
for games and kids themes.

### Reviews and pages

`Review` includes the review ID, user display information, time of the last edit,
score, title/body, optional `DeveloperReply` with the name of the developer,
application version, helpful-vote count, device type, and an edit mark. Google
does not mark every edited review.

`answers` holds what the reviewer answered to Google's questions about the
application. Google sends a key such as `vaf_app_quality_performance`, not the
text of the question, and a number: `Yes`, `No`, `NotSure`, or a `Rating` from 1
through 5. Google does not document these numbers; PlayHound derives their
meaning from the scores of the reviews.

`ReviewVersion` is one state of an edited review: date, score, title/body,
application version, device type, and answers. Google sends about half of
the histories without dates; then only the current version has one, and not
even that one when Google does not return the review itself.

`Page<T>` contains:

- `items: Vec<T>`;
- `next_page_token: Option<PageToken>`.

## Errors

Match individual `Error` variants when details are needed, or use
`Error::kind()` for stable broad handling:

```rust
use playhound::{Client, Error, ErrorKind};

# async fn example() -> playhound::Result<()> {
let client = Client::new()?;
match client.app("com.example.app").await {
    Ok(app) => println!("{}", app.overview.title),
    Err(Error::AppNotFound { app_id }) => {
        eprintln!("not found: {app_id}");
    }
    Err(error) if error.kind() == ErrorKind::RateLimited => {
        eprintln!("Google Play requested a slower rate");
    }
    Err(error) => return Err(error),
}
# Ok(())
# }
```

| `ErrorKind` | Meaning |
| --- | --- |
| `InvalidInput` | A request argument failed validation. |
| `NotFound` | The application does not exist, was removed, or is blocked in the requested country, or the review does not exist. |
| `RateLimited` | Google Play returned a rate-limit/service-unavailable response. |
| `Blocked` | Google blocked the client and redirected it to its captcha page. |
| `HttpStatus` | Another non-success HTTP status was returned. |
| `RpcStatus` | Google answered with HTTP 200 but rejected the storefront call. |
| `Transport` | DNS, connection, TLS, proxy, timeout, or body-read failure. The message names the reason. |
| `ResponseTooLarge` | The configured response-size limit was exceeded. |
| `UnexpectedResponse` | Google returned an unknown response shape or content encoding. |
| `Parse` | Recognized response data could not be converted. |
| `Configuration` | Client construction or configuration failed. |

`UnexpectedResponse` is deliberately distinct from `NotFound`: upstream
format drift is not reported as a missing application.

Google gives the same not-found answer for an ID that never existed, for a
removed application, and for one that is blocked in the requested country. Try
another country before treating an application as gone. An application that is
merely not offered in a country usually still has a listing there, with
`available: Some(false)`.

`RpcStatus` carries Google's status code. Code 5 means "not found", but Google
also uses it for an invalid page token or argument, so it does not prove that
an application is missing. In the same way, `ReviewNotFound` stands for code 3,
"invalid argument", which is what Google sends for an unknown review ID.

## CLI installation

### Run from this repository

```console
cargo run -- --help
cargo run -- search --json "example query"
```

The `--` separates Cargo options from PlayHound options. Cargo may accept some
arguments without it, but using the separator is unambiguous and recommended.

### Build a standalone binary

```console
cargo build --release
./target/release/playhound --help
```

On Windows:

```console
target\release\playhound.exe --help
```

### Install from a local checkout

```console
cargo install --path .
playhound --help
```

### Install from crates.io

```console
cargo install playhound
```

## CLI command reference

Global options can appear before or after a subcommand.

### Application details

```console
playhound app <APP_ID>
playhound app --lang de --country de <APP_ID>
playhound app --json <APP_ID>
```

Human output is a compact summary. `--json` emits the complete serialized
`AppDetails` object.

### Details of many applications

```console
playhound apps <APP_ID>...
playhound apps --json <APP_ID>...
```

JSON output is an array with one object for each ID, in the same order:
`app_id`, `ok`, and either `value` with the `AppDetails` object or `error` and
`kind`. The exit status is zero even if some applications are missing.
Any other failure of an application gives the exit status that
`playhound app` has for it, after the output.

### Search

```console
playhound search [OPTIONS] <QUERY>
```

Search-specific options:

| Option | Values | Default |
| --- | --- | --- |
| `--limit <N>` | Positive integer | 20 |
| `--price <PRICE>` | `all`, `free`, `paid` | `all` |

Examples:

```console
playhound search "example query"
playhound search --limit 10 --price free "example query"
playhound search --json "example query"
```

JSON output is an array of `AppOverview` objects.

### Collections

```console
playhound list [OPTIONS]
```

List-specific options:

| Option | Default |
| --- | --- |
| `--collection <VALUE>` | `topselling_free` |
| `--category <VALUE>` | `APPLICATION` |
| `--age <VALUE>` | No age filter |
| `--limit <N>` | 50 |

Examples:

```console
playhound list
playhound list --collection topselling_paid --category GAME --limit 25
playhound list --category FAMILY --age six-to-eight --json
```

Collection and category arguments also accept forward-compatible custom values.

### Similar applications

```console
playhound similar [OPTIONS] <APP_ID>
```

| Option | Values | Default |
| --- | --- | --- |
| `--cluster <CLUSTER>` | `similar`, `same-developer` | `similar` |
| `--limit <N>` | Positive integer | 20 |

Examples:

```console
playhound similar <APP_ID>
playhound similar --cluster same-developer --limit 100 --json <APP_ID>
```

JSON output is an array of `AppOverview` objects.

### Developers

```console
playhound developer <DEVELOPER_ID>
playhound developer-apps [--limit <N>] <DEVELOPER_ID>
```

`<DEVELOPER_ID>` is the numeric `developer_id` from application details. The
default limit is 20. With `--json`, `developer` prints a `Developer` object, or
`null` for a developer without a profile, and `developer-apps` prints an array
of `AppOverview` objects.

### Promotions

```console
playhound promotion [--limit <N>] <PROMOTION>
playhound promotion pre-registration-games
playhound promotion --limit 100 --json early-access-games
```

`<PROMOTION>` is a CLI value from the [table of promotions](#promotions) or an
identifier of Google Play, which starts with `promotion_`. The default limit is
50. JSON output is an array of `AppOverview` objects.

### Events and offers

```console
playhound events <APP_ID>
playhound events --json <APP_ID>
```

JSON output is an array of `AppEvent` objects.

### Editorial stories

```console
playhound stories <APP_ID>
playhound stories --json <APP_ID>
```

JSON output is an array of `EditorialStory` objects.

### Device details

```console
playhound devices <APP_ID>
playhound devices --json <APP_ID>
```

JSON output is an array of `DeviceDetails` objects, one for each device type.

### Reviews

```console
playhound reviews [OPTIONS] <APP_ID>
```

Review-specific options:

| Option | Values | Default |
| --- | --- | --- |
| `--sort <SORT>` | `newest`, `rating`, `helpfulness` | `newest` |
| `--page-size <N>` | 1 through 4500 | 100 |
| `--page-token <TOKEN>` | Opaque token | None |
| `--pages <N>` | Positive integer | 1 |
| `--score <N>` | 1 through 5 | None |
| `--sentiment <SENTIMENT>` | `positive`, `critical` | None |
| `--device-type <TYPE>` | `phone`, `tablet`, `watch`, `chromebook`, `tv`, `car`, `pc`, `xr` | None |
| `--keyword <TEXT>` | Word or phrase, only with `--country us` | None |
| `--device-codename <NAME>` | Android codename (`Build.DEVICE`) | None |
| `--app-version-code <N>` | Android version code | None |

Examples:

```console
playhound reviews <APP_ID>
playhound reviews --sort helpfulness --page-size 25 <APP_ID>
playhound reviews --page-size 50 --pages 3 --json <APP_ID>
playhound reviews --page-token "<OPAQUE_TOKEN>" --json <APP_ID>
playhound reviews --score 1 --device-type tablet --keyword "login" <APP_ID>
```

Some filters cannot be combined; see [Reviews](#reviews). With `--page-token`,
repeat the filters of the first command.

The CLI follows at most `--pages` review pages and stops early when no token is
returned or a token repeats. JSON output is one accumulated array of reviews,
not a `Page<Review>` wrapper.

### One review

```console
playhound review <APP_ID> <REVIEW_ID>
playhound review-history <APP_ID> <REVIEW_ID>
```

`review` prints one review and `review-history` every version of it, newest
first. The `id` field of `playhound reviews --json` holds the review ID.

### Suggestions

```console
playhound suggest "example"
playhound suggest --json "example"
```

JSON output is an array of strings.

### Sitemaps

```console
playhound sitemap-index
playhound sitemap <FILE_URL>
playhound sitemap --json <FILE_URL>
```

`sitemap-index` prints the address of every sitemap file, about 90,000 lines.
`sitemap` reads one of them. JSON output is an array of strings for the index
and an array of `SitemapEntry` objects for a file.

### Categories

```console
playhound categories
playhound categories --lang de --country de --json
```

JSON output is an array of `CategoryInfo` objects.

### Store home and category pages

```console
playhound home
playhound home --category GAME --device tv
playhound home --category FAMILY --age six-to-eight --limit 5 --json
```

| Option | Values | Default |
| --- | --- | --- |
| `--category <VALUE>` | A category | `APPLICATION` |
| `--age <VALUE>` | An age range, only for `FAMILY` | No age filter |
| `--device <VALUE>` | `phone`, `tablet`, `watch`, `chromebook`, `tv`, `car`, `pc`, `xr` | `phone` |
| `--limit <N>` | Maximum number of rows | 20 |

JSON output is an array of `HomeRow` objects.

### Check all operations

```console
playhound check-all \
  --app-id <APP_ID> \
  --query "example query" \
  --limit 3
```

`check-all` runs app details, search, the default collection, one review page,
similar applications, the developer of the application, and suggestions. It
prints one status per operation, or a structured report with `--json`. It exits
nonzero if any operation fails.

This command is intended for an explicitly manual compatibility check. It
contacts the live storefront and is never run by the test suite or CI.

## CLI configuration and environment variables

Global CLI options:

| Option | Environment variable | Default | Meaning |
| --- | --- | --- | --- |
| `--lang <CODE>` | `PLAYHOUND_LANG` | `en` | Response language. |
| `--country <CODE>` | `PLAYHOUND_COUNTRY` | `us` | Store country. |
| `--proxy <URL>` | `PLAYHOUND_PROXY` | None | Proxy all traffic. |
| `--http-proxy <URL>` | `PLAYHOUND_HTTP_PROXY` | None | Proxy HTTP traffic. |
| `--https-proxy <URL>` | `PLAYHOUND_HTTPS_PROXY` | None | Proxy HTTPS traffic. |
| `--no-system-proxy` | `PLAYHOUND_NO_SYSTEM_PROXY` | False | Disable environment proxy discovery. |
| `--requests-per-second <N>` | `PLAYHOUND_REQUESTS_PER_SECOND` | Unlimited | Client-side request rate. |
| `--timeout <SECONDS>` | `PLAYHOUND_TIMEOUT` | 30 | Complete request timeout. |
| `--connect-timeout <SECONDS>` | `PLAYHOUND_CONNECT_TIMEOUT` | 10 | Connection timeout. |
| `--max-response-bytes <N>` | `PLAYHOUND_MAX_RESPONSE_BYTES` | 33554432 | Response body limit. |
| `--retries <N>` | `PLAYHOUND_RETRIES` | 0 | Maximum transient retries. |
| `--insecure` | `PLAYHOUND_INSECURE` | False | Disable TLS certificate validation. |
| `--json` | None | False | Emit machine-readable output. |
| `-v`, `-vv` | `RUST_LOG` also supported | Warnings | Increase diagnostic verbosity. |

Standard `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, and `NO_PROXY`
variables are used only when explicit PlayHound proxy options are absent and
system proxy discovery is enabled.

Example:

```console
PLAYHOUND_COUNTRY=ee \
PLAYHOUND_LANG=et \
PLAYHOUND_PROXY=socks5h://127.0.0.1:1080 \
playhound search --json "example query"
```

Diagnostics are written to stderr. `RUST_LOG` can select a tracing filter:

```console
RUST_LOG=playhound=debug playhound search "example query"
```

### JSON output and errors

Successful `--json` output is written to stdout. Errors are written to stderr
as a single JSON object:

```json
{
  "error": "application not found: com.example.missing",
  "kind": "NotFound",
  "ok": false
}
```

CLI exit statuses:

| Status | Meaning |
| --- | --- |
| 0 | Success |
| 2 | Invalid input or client configuration |
| 3 | Application not found in the requested country, or review not found |
| 4 | Rate limited |
| 5 | HTTP, RPC status, transport, TLS, timeout, or response-size failure |
| 6 | Upstream response drift or parsing failure |
| 7 | Blocked by Google, which asks for a captcha |
| 1 | Other failure |

## Operational notes

### Upstream stability

Google Play's storefront response formats are not a supported API. A PlayHound
release can stop parsing an operation when the storefront changes. Treat
`ErrorKind::UnexpectedResponse` as a compatibility problem, not proof that an
application is missing.

Pin a PlayHound version in production automation, monitor failures, and update
deliberately.

### Result counts

All limits are maximum requested counts. Google can return fewer items because
of storefront caps, locale availability, filtering, exhausted pagination, or
response-shape changes.

### Responsible request behavior

- Cache data when practical.
- Avoid unnecessary concurrency.
- Configure `requests_per_second` or `request_interval` for batch jobs.
- Keep retries bounded.
- Respect rate-limit responses.
- Stop when Google asks for a captcha (`ErrorKind::Blocked`).
- Do not retry parsing or invalid-input failures blindly.

### Security

- TLS validation is enabled by default.
- Response bodies are bounded to 32 MiB by default, both compressed and unpacked.
- Redirects are limited and restricted to the Google Play host.
- Proxy credentials are redacted from diagnostic formatting.
- No JavaScript from storefront pages is executed.

## Testing

Tests never contact Google Play or any other network service.

- Parser tests use synthetic wire fixtures.
- Normalized live snapshots are sanitized before being committed.
- Client tests inject in-memory async and blocking transports.
- Property tests feed malformed input to parsers.
- Repository policy tests reject inline production tests and known real fixture
  identities.
- Every test body lives in a separate file under `tests/`.

A separate scheduled workflow, not a test, asks Google Play once a day. It looks
for fields that moved, calls that Google refuses, and website pages that
changed. It asks from one place and for a small sample, so a green run does not
prove that every application, country, and language works. A confirmed break
appears in an open
[issue with the label `live-check`](https://github.com/RankoR/playhound/issues?q=is%3Aissue+label%3Alive-check);
each run has the full report in its
[summary](https://github.com/RankoR/playhound/actions/workflows/live-check.yml).

Run the full suite:

```console
cargo test --workspace --all-features --locked
```

Quality checks:

```console
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --no-default-features --lib --locked
cargo check --no-default-features --locked
cargo check --no-default-features --features blocking --locked
RUSTDOCFLAGS="-Dwarnings" cargo doc --all-features --no-deps --locked
cargo deny check
cargo llvm-cov --workspace --all-features --locked --summary-only
cargo package --all-features --locked
```

Maintainers can sanitize a normalized live capture with:

```console
cargo run -p playhound-xtask -- sanitize <kind> <input.json> <output.json>
```

`<kind>` is one of `app`, `search`, `list`, `reviews`, or
`suggestions`. Raw captures must not be committed.

## MSRV and platforms

- Rust edition: 2024.
- Minimum supported Rust version: 1.88.
- CI platforms: Linux, macOS, and Windows.
- TLS backend: Rustls through Reqwest.

The declared MSRV is checked in CI with all features enabled.

## License

PlayHound is licensed under the Apache License 2.0 (`Apache-2.0`). See the
`LICENSE` file distributed with the project and crate.
