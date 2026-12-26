//! What each kind of record must have.
//!
//! The minimums are at most about half of the shares measured in two countries,
//! so a change of the market does not reach them. Only fields that every record
//! needs have a higher one. A moved field drops to zero, which is a break even
//! where the minimum is 0.

use playhound::{Category, CategoryInfo, Promotion};

use super::{
    outcome::Break,
    shares::{Rule, Test, present, rule},
};

/// Details of the applications in the main charts.
pub const DETAILS: &[Rule] = &[
    present("title", 90),
    present("icon_url", 50),
    present("developer", 50),
    present("developer_id", 50),
    rule("score", Test::Between(1.0, 5.0), 50),
    present("score_text", 50),
    present("price.currency", 50),
    present("is_free", 25),
    present("summary", 50),
    present("description", 50),
    present("description_html", 50),
    present("genre", 50),
    present("installs_text", 50),
    present("content_rating", 50),
    present("header_image_url", 50),
    present("screenshot_urls", 50),
    present("video_url", 15),
    present("in_app_price_range", 30),
    rule("min_installs", Test::NotAbove("max_installs"), 50),
    present("max_installs", 50),
    present("ratings", 50),
    present("reviews", 50),
    present("histogram.one_star", 50),
    present("histogram.two_star", 50),
    present("histogram.three_star", 50),
    present("histogram.four_star", 50),
    present("histogram.five_star", 50),
    present("available", 50),
    rule("availability", Test::Is("available"), 50),
    present("offers_in_app_purchases", 30),
    present("contains_ads", 15),
    present("android_version", 35),
    rule("developer_url", Test::Contains("/store/apps/dev"), 50),
    rule("developer_email", Test::Contains("@"), 50),
    present("developer_website", 45),
    present("developer_address", 50),
    present("privacy_policy", 50),
    present("genre_id", 50),
    present("released", 50),
    present("updated", 50),
    present("version", 35),
    present("recent_changes", 40),
    present("data_safety.collected.category", 35),
    present("data_safety.collected.data_type", 35),
    present("data_safety.collected.purposes", 35),
    present("data_safety.collected.optional", 25),
    present("data_safety.shared.category", 25),
    present("data_safety.shared.data_type", 25),
    present("data_safety.shared.purposes", 25),
    present("data_safety.encrypted_in_transit", 35),
    present("data_safety.deletion_on_request", 25),
    present("data_safety.deletion_urls", 25),
    present("permissions.name", 45),
    present("permissions.key", 45),
    present("permissions.permissions", 45),
    // Every application has them, but not when its details come from the page.
    present("signing_certificates.sha1", 80),
    present("signing_certificates.sha256", 80),
    rule("target_sdk", Test::Between(1.0, 99.0), 50),
    rule("min_sdk", Test::Between(1.0, 99.0), 35),
    present("countries", 50),
    present("chart_rank.rank", 40),
    present("chart_rank.chart", 40),
    present("content_descriptors", 20),
    present("interactive_elements", 25),
    present("developer_phone", 4),
    present("developer_legal.name", 50),
    rule("developer_legal.email", Test::Contains("@"), 50),
    present("developer_legal.address", 50),
    present("developer_legal.phone", 40),
];

/// Details of the paid applications among them.
pub const PAID_DETAILS: &[Rule] = &[
    rule("price.micros", Test::AtLeast(1.0), 60),
    present("price.formatted", 50),
    present("in_play_pass", 7),
];

/// Details of the games among them.
pub const GAME_DETAILS: &[Rule] = &[
    present("tags.id", 40),
    present("tags.name", 40),
    present("tags.category", 40),
    present("tags.store_url", 40),
];

/// Cards that show a sale, and the details of these applications.
pub const SALES: &[Rule] = &[
    present("sale.original_price.micros", 50),
    present("sale.original_price.currency", 50),
    present("sale.original_price.formatted", 50),
    present("sale.discount_percent", 40),
    present("sale.ends", 40),
];

/// Details of the applications in the chart for children from six to eight.
pub const KIDS: &[Rule] = &[
    present("children.ages", 50),
    rule("children.age_ranges", Test::Is("six_to_eight"), 50),
    present("children.teacher_approved", 20),
    present("children.teacher_notes.title", 20),
    present("children.teacher_notes.points", 20),
];

/// Details in English of the applications in a chart of Japan.
pub const TRANSLATED: &[Rule] = &[
    present("description_translation.source_language", 10),
    present("description_translation.target_language", 10),
    present("description_translation.original_description", 10),
    present("description_translation.original_description_html", 10),
];

/// Details of games in pre-registration.
pub const PRE_REGISTRATION: &[Rule] = &[rule("availability", Test::Is("pre_registration"), 50)];

/// Details of watch faces.
pub const WATCH_FACES: &[Rule] = &[rule("wear_os", Test::Is("watch_face"), 50)];

/// Details of games for computers.
pub const PC_GAMES: &[Rule] = &[
    present("pc_version.native", 10),
    present("pc_version.requirements.name", 10),
    present("pc_version.requirements.value", 10),
];

/// Result of a call for one application.
pub const ONE_APP: &[Rule] = &[present("title", 100), present("description", 100)];

/// Cards of applications in every kind of list.
pub const CARDS: &[Rule] = &[
    present("title", 90),
    present("icon_url", 50),
    present("developer", 50),
    rule("score", Test::Between(1.0, 5.0), 40),
    present("score_text", 40),
    present("price.currency", 50),
    present("is_free", 20),
    present("description", 50),
    present("description_html", 50),
    present("genre", 50),
    present("installs_text", 50),
    present("content_rating", 50),
    present("header_image_url", 50),
    present("screenshot_urls", 50),
];

/// Cards of the charts, which are enough for fields that many applications lack.
pub const CHART_CARDS: &[Rule] = &[present("video_url", 15), present("in_app_price_range", 15)];

/// Cards of the charts of paid applications.
pub const PAID_CARDS: &[Rule] = &[
    rule("price.micros", Test::AtLeast(1.0), 60),
    present("price.formatted", 50),
    present("in_play_pass", 4),
];

/// Reviews of a few applications. How many developers reply differs a lot.
pub const REVIEWS: &[Rule] = &[
    present("user_name", 90),
    present("user_image_url", 50),
    present("date", 50),
    rule("score", Test::Between(1.0, 5.0), 90),
    present("text", 50),
    present("developer_reply.text", 1),
    present("developer_reply.date", 1),
    present("developer_reply.author_name", 1),
    present("app_version", 30),
    present("thumbs_up", 15),
    present("device_type", 50),
    present("edited", 7),
    present("answers.question", 10),
    present("answers.answer", 10),
];

/// Reviews with a keyword, which Google sends in another form.
pub const FOUND_REVIEWS: &[Rule] = &[
    present("date", 50),
    rule("score", Test::Between(1.0, 5.0), 90),
    present("text", 90),
];

/// Versions of a few edited reviews. Often only the current one has a date.
pub const REVIEW_VERSIONS: &[Rule] = &[
    present("date", 5),
    rule("score", Test::Between(1.0, 5.0), 90),
    present("text", 20),
    present("app_version", 20),
    present("device_type", 40),
];

/// Profiles of a few developers with a branded page. In some countries most of
/// them have no website, for example.
pub const DEVELOPERS: &[Rule] = &[
    present("name", 90),
    present("website", 0),
    present("description", 0),
    present("icon_url", 0),
    present("header_image_url", 0),
];

/// Rows of a store page.
pub const HOME_ROWS: &[Rule] = &[
    present("title", 50),
    present("apps.app_id", 50),
    present("more_url", 30),
];

/// Events of a few games.
pub const EVENTS: &[Rule] = &[
    present("title", 90),
    present("kind", 50),
    present("kind_text", 50),
    present("description", 50),
    present("start", 50),
    present("end", 50),
    present("image_url", 50),
];

/// Stories about a few applications.
pub const STORIES: &[Rule] = &[
    present("title", 90),
    present("subtitle", 40),
    present("label", 50),
    present("image_url", 50),
];

/// Entries for all device types of a few applications. Ratings exist only for
/// some of the types, and integrations only for some of the applications.
pub const DEVICES: &[Rule] = &[
    rule("score", Test::Between(1.0, 5.0), 15),
    present("ratings", 15),
    present("reviews", 15),
    present("histogram.one_star", 15),
    present("histogram.two_star", 15),
    present("histogram.three_star", 15),
    present("histogram.four_star", 15),
    present("histogram.five_star", 15),
    present("screenshot_urls", 40),
    present("integrations.kind", 0),
    present("integrations.name", 0),
];

/// Pages of one sitemap file, most of which are books.
pub const SITEMAP: &[Rule] = &[
    rule("kind", Test::Is("application"), 2),
    present("app_id", 2),
];

/// Fields without a rule: kind of record, path, and reason.
pub const UNCHECKED: &[(&str, &str, &str)] = &[
    ("details", "app_id", "copied from the request"),
    ("details", "store_url", "made by the library"),
    ("details", "comments", "always empty"),
    (
        "details",
        "data_safety.shared.optional",
        "never declared for shared data",
    ),
    (
        "details",
        "data_safety.independent_security_review",
        "about 1 % have it",
    ),
    ("details", "is_government", "about 1 % have it"),
    (
        "details",
        "from_web_page",
        "the check for the fallback reads it",
    ),
    (
        "card",
        "app_id",
        "a card without it is skipped with a warning",
    ),
    ("card", "store_url", "made by the library"),
    ("card", "developer_id", "never on a card"),
    ("card", "summary", "never on a card"),
    (
        "review",
        "id",
        "a review without it is skipped with a warning",
    ),
    ("review", "title", "less than 1 % have it"),
    ("review version", "title", "less than 1 % have it"),
    (
        "review version",
        "answers.question",
        "too few versions have answers",
    ),
    (
        "review version",
        "answers.answer",
        "too few versions have answers",
    ),
    ("developer", "developer_id", "copied from the request"),
    ("developer", "store_url", "made by the library"),
    (
        "event",
        "id",
        "an event without it is skipped with a warning",
    ),
    ("event", "url", "made by the library"),
    (
        "story",
        "id",
        "a story without it is skipped with a warning",
    ),
    (
        "story",
        "url",
        "a story without it is skipped with a warning",
    ),
    ("device", "device", "made by the library"),
    (
        "sitemap",
        "url",
        "an entry without it is skipped with a warning",
    ),
];

/// Fields with a rule that cannot see every change: kind of record, path, and
/// reason. The library fills them from more than one place, so they are still
/// there when one of the places moves.
pub const PARTLY_CHECKED: &[(&str, &str, &str)] = &[
    (
        "details",
        "developer_address",
        "the address of the legal identity takes its place",
    ),
    (
        "details",
        "permissions.permissions",
        "known groups, other groups, and permissions without a group are apart",
    ),
    (
        "review",
        "answers.answer",
        "choices and ratings are apart, and one of them is enough",
    ),
    (
        "review version",
        "date",
        "the date of the review itself takes the place of the first one",
    ),
];

/// Promotions with a name in the library.
pub const PROMOTIONS: &[Promotion] = &[
    Promotion::PreRegistrationGames,
    Promotion::EarlyAccessGames,
    Promotion::TabletApps,
    Promotion::ChromebookApps,
    Promotion::WatchApps,
    Promotion::WatchFaces,
    Promotion::CarStreaming,
    Promotion::TvGames,
    Promotion::PcGames,
];

/// Categories with a name in the library that the store menu lists. The menu
/// has neither `APPLICATION`, which stands for all, nor the themes of `FAMILY`.
pub const CATEGORIES: &[Category] = &[
    Category::Game,
    Category::Family,
    Category::AndroidWear,
    Category::ArtAndDesign,
    Category::AutoAndVehicles,
    Category::Beauty,
    Category::BooksAndReference,
    Category::Business,
    Category::Comics,
    Category::Communication,
    Category::Dating,
    Category::Education,
    Category::Entertainment,
    Category::Events,
    Category::Finance,
    Category::FoodAndDrink,
    Category::HealthAndFitness,
    Category::HouseAndHome,
    Category::LibrariesAndDemo,
    Category::Lifestyle,
    Category::MapsAndNavigation,
    Category::Medical,
    Category::MusicAndAudio,
    Category::NewsAndMagazines,
    Category::Parenting,
    Category::Personalization,
    Category::Photography,
    Category::Productivity,
    Category::Shopping,
    Category::Social,
    Category::Sports,
    Category::Tools,
    Category::TravelAndLocal,
    Category::VideoPlayers,
    Category::WatchFace,
    Category::Weather,
    Category::GameAction,
    Category::GameAdventure,
    Category::GameArcade,
    Category::GameBoard,
    Category::GameCard,
    Category::GameCasino,
    Category::GameCasual,
    Category::GameEducational,
    Category::GameMusic,
    Category::GamePuzzle,
    Category::GameRacing,
    Category::GameRolePlaying,
    Category::GameSimulation,
    Category::GameSports,
    Category::GameStrategy,
    Category::GameTrivia,
    Category::GameWord,
    Category::AndroidAuto,
];

/// Returns a break for each known category that the store does not list, and one
/// when the menu does not tell games from other applications.
#[must_use]
pub fn category_breaks(check: &str, listed: &[CategoryInfo]) -> Vec<Break> {
    let found = format!("{} other categories", listed.len());
    let missing = CATEGORIES
        .iter()
        .filter(|category| listed.iter().all(|info| info.category != **category))
        .map(|category| Break::new(check, category.as_str(), "in the store menu", found.clone()));
    let has_parent = listed
        .iter()
        .any(|info| info.category == Category::GameAction && info.parent == Some(Category::Game));
    missing
        .chain((!has_parent).then(|| {
            Break::new(
                check,
                "parent",
                "`GAME` as parent of `GAME_ACTION`",
                "another parent",
            )
        }))
        .collect()
}
