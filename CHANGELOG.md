# Changelog

All notable changes are documented here. This project follows Semantic Versioning.

## [Unreleased]

## [0.4.2] - 2026-12-26

- A redirect to the page where Google asks a blocked caller for a captcha is the
  new `Error::Blocked` with `ErrorKind::Blocked`. It was `Error::RateLimited`, so
  code that matches `RateLimited` to notice a captcha must be changed. The retry
  policy does not repeat such a request, and the exit status of the command line
  is 7 instead of 4. Status 429 and 503 stay `RateLimited`.

## [0.4.1] - 2026-12-26

- A page of the website with status 200 and no application details is always
  `UnexpectedResponse`. It was `AppNotFound` when its text contained words such
  as "not found" or "We're sorry", which a block page can contain too. Google
  answers with status 404 for a missing application, and that is still
  `AppNotFound`.
- Add `ClientBuilder::web_page_fallback` to both clients. With `false`, `app`,
  `apps`, and `search` return the error of a refused or unreadable call instead
  of requesting the page of the website. The default stays `true`.
- The messages of `Error::Transport` and `Error::Configuration` name the reason
  of a failure, such as a DNS or TLS error or a refused connection. They no
  longer contain the requested URL. Credentials stay hidden, now in the blocking
  client also when a response breaks off or the client cannot be created.
- Do not enable the `brotli`, `charset`, `deflate`, `gzip`, `json`, and `zstd`
  features of Reqwest. Cargo enabled them for every Reqwest client in the same
  build, and those clients then unpacked responses on their own. An application
  that relied on this must enable the features itself. PlayHound asks for gzip,
  unpacks it itself, and has 14 fewer dependencies.
- `max_response_bytes` also bounds the compressed size of a response. An unknown
  content encoding is `UnexpectedResponse`.
- A refusal by HTTP status keeps its status when its body cannot be read as text.

## [0.4.0] - 2026-12-26

- Read HTML with the tokenizer of `html5ever` instead of `scraper`. Texts and
  web pages of Google Play give the same results as before. No dependency is
  under MPL-2.0 any more.
- Keep the interval between requests without `governor`. As before, the first
  request starts at once, clones share the interval, and a cancelled request
  does not delay the others.
- **Breaking:** `AppDetails::signing_certificates` is an `Option`. It is `None`,
  and `null` in JSON instead of `[]`, when the certificates are unknown: the
  details come from the page of the website, or Google sent no certificates or
  one that cannot be read. Unreadable certificates were left out before, so a
  list could be incomplete without a sign. `[]` in stored JSON is read as `None`,
  but other lists stored by version 0.3.0 can still be incomplete.

## [0.3.0] - 2026-12-26

- The license is now Apache-2.0 instead of EUPL-1.2. Versions 0.1.0 and 0.2.0
  remain available under EUPL-1.2.
- Search reaches up to about 250 results instead of about 30, and every result
  has its price. It uses the storefront search call and falls back to the search
  page of the website when Google refuses the call. Repeated applications are
  removed.
- **Breaking:** `developer_id` is the numeric identifier that every developer
  has. It held the developer name for the many developers without a branded
  page. It is `None` for collection and search results, whose cards carry no
  identifier. The new `AppDetails::developer_url` holds the link to the
  developer page.
- **Breaking:** `summary`, `description`, and `recent_changes` are plain text
  with decoded HTML entities rather than raw HTML or entity-encoded strings;
  `description_html` prefers the localized description.
- Application details recognize current availability, in-app-purchase,
  developer-address, and localized not-found responses;
  `offers_in_app_purchases` is `Some(false)` when a listing declares none.
- Searches, collections, reviews, and suggestions without results return empty
  values instead of `UnexpectedResponse`.
- Fields that Google folds into the trailing object of a sparse record are read.
  Most less popular applications use that form, and previously lost `updated`,
  `version`, `android_version`, `recent_changes`, and other late fields.
- Calls that Google rejects inside an HTTP 200 response return the new
  `Error::RpcStatus` with the status code instead of a misleading
  `UnexpectedResponse`; `ErrorKind::RpcStatus` maps to CLI exit status 5.
- A review page size above 4500, which Google always rejects, fails validation
  before transmission.
- Document that `NotFound` also covers applications blocked in the requested
  country, and which rating numbers depend on the country.
- **Breaking:** `summary` is `None` on collection and search results. It held
  the full description there, because Google sends no short summary with a card.
  Only the featured result of the fallback search page keeps its summary and
  developer ID.
- **Breaking:** `description` and `description_html` move from `AppDetails` to
  `AppOverview`, so search and collection results carry them too, in the
  language of the developer. The JSON form of `AppDetails` does not change.
- The age range of a collection request takes effect. It was sent in a place
  that Google ignores.
- Document that a chart holds at most 200 applications.
- `AppDetails::availability` tells pre-registration apart from available and
  unavailable applications. **Breaking:** `available` is `Some(false)` for an
  application in pre-registration, which cannot be installed yet, and `None`
  for a status that PlayHound does not know.
- `AppDetails::description_translation` marks a description that Google
  translated by machine and holds the text the developer wrote.
- Add the `TopNewFree`, `TopNewPaid`, and `Trending` collections, six
  `FAMILY_*` categories, and the Android Auto category.
- A search or collection answer in which no entry can be read is an
  `UnexpectedResponse` instead of an empty list.
- Review titles are read. `Review::title` was always `None`.
- Add `Client::apps` and `playhound apps`, which fetch the details of many
  applications with 50 of them per HTTP request. A failure in the middle keeps
  the finished results.
- `Error` implements `Clone`, and `AppId` converts into `String`, so IDs from
  search results can go straight into `AppsRequest::new`.
- Application details use the storefront details call, a few kilobytes instead
  of a page of about 200, and fall back to the details page of the website when
  Google refuses the call.
- **Breaking:** `genre`, `installs_text`, `content_rating`, `header_image_url`,
  `screenshot_urls`, and `video_url` move from `AppDetails` to `AppOverview`, so
  search and collection results carry them too. The JSON form of `AppDetails`
  keeps the same keys.
- Add `AppOverview::sale` with the original price, discount, and end of a running
  sale, `in_app_price_range`, and `in_play_pass`, for details and for search and
  collection results. Add `AppDetails::contains_ads`.
- Add `AppDetails::data_safety`, the data-safety declaration with typed data
  types, categories, and purposes, and `AppDetails::from_web_page`, which marks
  details from the page of the website, where the declaration is missing.
- Add `Client::similar` and `playhound similar`, which list similar applications
  or, with `AppCluster::SameDeveloper`, others of the same developer.
- Add `Client::developer_apps` and `playhound developer-apps`, which list the
  applications of a developer, and `Client::developer` and `playhound developer`,
  which read the profile of a developer with a branded page. They take the
  numeric `developer_id` of application details.
- Add `AppDetails::permissions`, the permissions in the groups that Google Play
  shows.
- Add `AppDetails::signing_certificates`, the SHA-1 and SHA-256 fingerprints of
  the certificates that sign the application.
- Add `target_sdk`, `min_sdk`, `countries`, `wear_os`, and `pc_version` to
  `AppDetails`: the API levels, the countries where the application is offered,
  the support for watches, and the version for computers with its requirements.
- `ReviewQuery` and `playhound reviews` filter reviews by score, sentiment,
  device type, keyword, device codename, and application version code. Filter
  pairs that Google does not combine fail validation.
- `Review` has the device type, an edit mark, and the answers to Google's
  questions, and `DeveloperReply` has the name of the developer.
- Add `Client::review`, which fetches one review by its ID, and
  `Client::review_history`, which fetches every version of an edited review,
  with the `review` and `review-history` commands. A review that does not exist
  is the new `Error::ReviewNotFound`.
- Add `Client::sitemap_index` and `Client::sitemap` with the commands
  `playhound sitemap-index` and `playhound sitemap`. They read the sitemaps that
  Google publishes, which list the applications of the whole store. Gzip files
  are unpacked, and `max_response_bytes` limits their unpacked size too.
- Add `Client::categories` and `playhound categories`, which read the categories
  of the store menu with their localized names.
- Add `Client::home` and `playhound home`, which read the rows of applications
  on the store home and category pages, also for tablets, watches, televisions,
  cars, and other device types.
- Add `Client::promotion` and `playhound promotion`, which list the applications
  of a promotion: games in pre-registration or early access, and picks for
  tablets, Chromebooks, watches, cars, TVs, and PCs. Other promotions work by
  their identifier.
- Add `Client::events` and `playhound events`, which read the events, offers,
  and major updates of an application with their dates.
- Add `Client::stories` and `playhound stories`, which list the stories by the
  Google Play editors that feature an application.
- Add `chart_rank`, `tags`, `content_descriptors`, `interactive_elements`,
  `children`, and `is_government` to `AppDetails`: the position in a chart, the
  tags of a game, the details of the content rating, the ages of an audience of
  children with the approval by teachers, and the badge of a government.
- Add `AppDetails::developer_phone` and `AppDetails::developer_legal`, the legal
  name, email, address, and phone of the developer.
- A redirect to the page where Google asks a blocked caller for a captcha is
  `Error::RateLimited`, and the exit status of the command line is 4. It was
  `Error::HttpStatus` with status 302 and exit status 5, and the retry policy did
  not apply.
- Add `Client::device_details` and `playhound devices`, which read the rating,
  the screenshots, and integrations such as Android Auto or Health Connect for
  each type of device.
- The command line ends normally when the reader of its output stops early, as in
  `playhound sitemap-index | head`. It panicked with exit status 101. A failed
  command keeps its exit status when nobody reads its error message.
- Add `ClientBuilder::request_interval` for less than one request per second.

## [0.2.0] - 2026-12-25

- **Breaking:** upgrade `jiff` from 0.2 to 1.x. The public timestamp fields on
  the models now use `jiff` 1.x `Timestamp`, so code that names or passes these
  values must also depend on `jiff` 1.x.
- Upgrade `scraper` to 0.29 and refresh the locked dependencies, resolving all
  RustSec advisories reported against the previous lockfile.
- Discover current storefront search results across ordered page sections so
  featured content preceding the result list does not break parsing.
- Add tag-triggered crates.io Trusted Publishing with OIDC authentication,
  release validation, and idempotent package checksum verification.

## [0.1.0] - 2026-07-18

- Initial async-first Rust library.
- Application details, search pagination and price filters, collections and age
  filters, review pagination and sorting, and search suggestions.
- Optional native blocking client.
- Explicit and environment proxy support, bounded responses, throttling, optional
  retries, strict TLS defaults, typed errors, structured tracing, and JSON output.
- Companion CLI with one command per operation and `check-all`.
- Compatibility with the current `/store/search` response and its server-side result
  cap, while retaining legacy continuation parsing for compatible responses.
