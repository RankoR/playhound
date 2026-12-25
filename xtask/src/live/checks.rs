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

use playhound::{AppDetails, Category, Client, Collection, ListQuery, Locale};

use super::{
    asking::{CONTROL_LIMIT, Checked, finish, limited, needs},
    outcome::CheckResult,
    rounds::Runner,
    subjects::{Subjects, filled},
    warnings::Warnings,
};

/// Runs a check under its name in a round.
type Check =
    for<'a> fn(&'a mut Checks, &'static str, usize) -> Pin<Box<dyn Future<Output = Checked> + 'a>>;

/// Checks in the order they run. A check comes after those whose data it needs.
const CHECKS: &[(&str, Check)] = &[
    ("list", |c, name, _| Box::pin(c.list(name))),
    ("promotion", |c, name, _| Box::pin(c.promotion(name))),
    ("apps", |c, name, _| Box::pin(c.apps(name))),
    ("apps_sale", |c, name, _| Box::pin(c.apps_sale(name))),
    ("apps_kids", |c, name, _| Box::pin(c.apps_kids(name))),
    ("apps_translated", |c, name, _| {
        Box::pin(c.apps_translated(name))
    }),
    ("apps_pre_registration", |c, name, _| {
        Box::pin(c.apps_pre_registration(name))
    }),
    ("apps_watch_faces", |c, name, _| {
        Box::pin(c.apps_watch_faces(name))
    }),
    ("apps_pc_games", |c, name, _| {
        Box::pin(c.apps_pc_games(name))
    }),
    ("app", |c, name, round| Box::pin(c.app(name, round))),
    ("app_page", |c, name, round| {
        Box::pin(c.app_page(name, round))
    }),
    ("search", |c, name, _| Box::pin(c.search(name))),
    ("search_page", |c, name, _| Box::pin(c.search_page(name))),
    ("suggestions", |c, name, _| Box::pin(c.suggestions(name))),
    ("reviews", |c, name, round| Box::pin(c.reviews(name, round))),
    ("review", |c, name, round| Box::pin(c.review(name, round))),
    ("review_history", |c, name, round| {
        Box::pin(c.review_history(name, round))
    }),
    ("similar", |c, name, round| Box::pin(c.similar(name, round))),
    ("developer", |c, name, round| {
        Box::pin(c.developer(name, round))
    }),
    ("developer_apps", |c, name, round| {
        Box::pin(c.developer_apps(name, round))
    }),
    ("categories", |c, name, _| Box::pin(c.categories(name))),
    ("home", |c, name, _| Box::pin(c.home(name))),
    ("events", |c, name, round| Box::pin(c.events(name, round))),
    ("stories", |c, name, round| Box::pin(c.stories(name, round))),
    ("device_details", |c, name, round| {
        Box::pin(c.device_details(name, round))
    }),
    ("sitemap", |c, name, _| Box::pin(c.sitemap(name))),
];

/// Returns the names of all checks in the order they run.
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
        let end = limited(check(self, name, round)).await;
        finish(name, end, &self.warnings.take())
    }

    async fn is_answered(&mut self) -> bool {
        // Two different calls, because one can be the broken one.
        let control = async {
            let query = ListQuery::new(Collection::TopFree, Category::Application);
            self.client.list(query).await.is_ok()
                || self.client.suggestions(lists::SEARCH_TERM).await.is_ok()
        };
        let answer = tokio::time::timeout(CONTROL_LIMIT, control).await;
        answer.unwrap_or(false)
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

/// A country whose applications often have no English text, read in English.
fn foreign_locale() -> Locale {
    Locale::new("en", "jp").expect("constant locale")
}
