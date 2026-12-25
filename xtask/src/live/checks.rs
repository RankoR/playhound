//! The checks of the single operations. This is the only part that needs a
//! connection, so everything that can be judged without one lives elsewhere.

mod details;
mod lists;
mod related;
mod reviews;
mod store;

use std::{
    pin::Pin,
    time::{Duration, Instant},
};

use playhound::{
    AppDetails, Category, Client, Collection, ListQuery, Locale, Result as StoreResult,
};

use super::{
    asking::{CONTROL_LIMIT, Checked, finish, limited, needs},
    outcome::{Break, CheckResult},
    rounds::Runner,
    subjects::{Subjects, filled},
    warnings::Warnings,
};

/// Runs a check in a round and adds what is broken to the list.
type Check = for<'a> fn(
    &'a mut Checks,
    &'a mut Vec<Break>,
    &'static str,
    usize,
) -> Pin<Box<dyn Future<Output = Checked> + 'a>>;

/// Checks in the order they run. A check comes after those whose data it needs.
const CHECKS: &[(&str, Check)] = &[
    ("list", |c, found, name, _| Box::pin(c.list(found, name))),
    ("promotion", |c, found, name, _| {
        Box::pin(c.promotion(found, name))
    }),
    ("apps", |c, found, name, _| Box::pin(c.apps(found, name))),
    ("apps_sale", |c, found, name, _| {
        Box::pin(c.apps_sale(found, name))
    }),
    ("apps_kids", |c, found, name, _| {
        Box::pin(c.apps_kids(found, name))
    }),
    ("apps_translated", |c, found, name, _| {
        Box::pin(c.apps_translated(found, name))
    }),
    ("apps_pre_registration", |c, found, name, _| {
        Box::pin(c.apps_pre_registration(found, name))
    }),
    ("apps_watch_faces", |c, found, name, _| {
        Box::pin(c.apps_watch_faces(found, name))
    }),
    ("apps_pc_games", |c, found, name, _| {
        Box::pin(c.apps_pc_games(found, name))
    }),
    ("app", |c, found, name, round| {
        Box::pin(c.app(found, name, round))
    }),
    ("app_page", |c, found, name, round| {
        Box::pin(c.app_page(found, name, round))
    }),
    ("search", |c, found, name, _| {
        Box::pin(c.search(found, name))
    }),
    ("search_page", |c, found, name, _| {
        Box::pin(c.search_page(found, name))
    }),
    ("suggestions", |c, found, name, _| {
        Box::pin(c.suggestions(found, name))
    }),
    ("reviews", |c, found, name, round| {
        Box::pin(c.reviews(found, name, round))
    }),
    ("review", |c, found, name, round| {
        Box::pin(c.review(found, name, round))
    }),
    ("review_history", |c, found, name, round| {
        Box::pin(c.review_history(found, name, round))
    }),
    ("similar", |c, found, name, round| {
        Box::pin(c.similar(found, name, round))
    }),
    ("developer", |c, found, name, round| {
        Box::pin(c.developer(found, name, round))
    }),
    ("developer_apps", |c, found, name, round| {
        Box::pin(c.developer_apps(found, name, round))
    }),
    ("categories", |c, found, name, _| {
        Box::pin(c.categories(found, name))
    }),
    ("home", |c, found, name, _| Box::pin(c.home(found, name))),
    ("events", |c, found, name, round| {
        Box::pin(c.events(found, name, round))
    }),
    ("stories", |c, found, name, round| {
        Box::pin(c.stories(found, name, round))
    }),
    ("device_details", |c, found, name, round| {
        Box::pin(c.device_details(found, name, round))
    }),
    ("sitemap", |c, found, name, _| {
        Box::pin(c.sitemap(found, name))
    }),
];

/// Returns the names of all checks in the order they run.
#[must_use]
pub fn names() -> Vec<&'static str> {
    CHECKS.iter().map(|(name, _)| *name).collect()
}

/// Runs the checks and keeps the data that they share.
pub struct Checks {
    client: Client,
    warnings: Warnings,
    subjects: Subjects,
    start: Instant,
}

impl Runner for Checks {
    async fn check(&mut self, name: &'static str, round: usize) -> CheckResult {
        let (_, check) = CHECKS
            .iter()
            .find(|(known, _)| *known == name)
            .expect("all names come from this table");
        let mut found = Vec::new();
        let end = limited(check(self, &mut found, name, round)).await;
        finish(name, end, found, &self.warnings.take())
    }

    async fn is_answered(&mut self) -> bool {
        // Two different calls, because one can be the broken one. Each has its own
        // limit, because the broken one can also be the one that never ends.
        let query = ListQuery::new(Collection::TopFree, Category::Application);
        is_ok_in_time(self.client.list(query)).await
            || is_ok_in_time(self.client.suggestions(lists::SEARCH_TERM)).await
    }

    async fn pause(&mut self, duration: Duration) {
        tokio::time::sleep(duration).await;
    }

    fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    fn log(&mut self, line: &str) {
        println!("{line}");
    }
}

impl Checks {
    /// Creates the checks. The warnings must be those of the same client.
    #[must_use]
    pub fn new(client: Client, warnings: Warnings) -> Self {
        Self {
            client,
            warnings,
            subjects: Subjects::default(),
            start: Instant::now(),
        }
    }

    fn known(&self) -> Checked<&[AppDetails]> {
        needs(self.subjects.details.as_deref().and_then(filled), "apps")
    }
}

async fn is_ok_in_time<T>(call: impl Future<Output = StoreResult<T>>) -> bool {
    let answer = tokio::time::timeout(CONTROL_LIMIT, call).await;
    answer.is_ok_and(|answer| answer.is_ok())
}

/// A country whose applications often have no English text, read in English.
fn foreign_locale() -> Locale {
    Locale::new("en", "jp").expect("constant locale")
}
