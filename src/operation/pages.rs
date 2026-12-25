use std::collections::HashSet;

use crate::{AppId, AppOverview, Page, PageToken};

/// Applications gathered from continuation pages, without duplicates.
pub(super) struct AppPages {
    operation: &'static str,
    limit: usize,
    items: Vec<AppOverview>,
    seen_apps: HashSet<AppId>,
    seen_tokens: HashSet<String>,
}

impl AppPages {
    pub(super) fn new(operation: &'static str, limit: usize) -> Self {
        Self {
            operation,
            limit,
            items: Vec::new(),
            seen_apps: HashSet::new(),
            seen_tokens: HashSet::new(),
        }
    }

    /// Adds a page and returns the token of the next one to fetch.
    ///
    /// Returns `None` when the limit is reached, when the page adds nothing, and
    /// when there is no token or a token repeats.
    pub(super) fn add(&mut self, page: Page<AppOverview>) -> Option<PageToken> {
        let known = self.items.len();
        for app in page.items {
            if self.seen_apps.insert(app.app_id.clone()) {
                self.items.push(app);
            }
        }
        if self.items.len() == known || self.items.len() >= self.limit {
            return None;
        }
        let token = page.next_page_token?;
        if !self.seen_tokens.insert(token.expose().to_owned()) {
            tracing::warn!(
                operation = self.operation,
                "stopping after repeated continuation token"
            );
            return None;
        }
        Some(token)
    }

    pub(super) fn finish(mut self) -> Vec<AppOverview> {
        self.items.truncate(self.limit);
        self.items
    }
}
