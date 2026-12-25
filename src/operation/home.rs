use std::collections::HashSet;

use super::Operation;
use crate::{
    Error, HomeQuery, HomeRow, Locale, PageToken, Result, protocol, transport::HttpRequest,
};

/// Pages without rows in a row after which the operation ends.
///
/// The first page for some devices has no rows, only a token for the next one.
const MAX_EMPTY_PAGES: usize = 3;

enum Stage {
    Page(Option<PageToken>),
    Done,
}

/// Reads the rows of a store page, a few with each request, up to the limit.
pub(crate) struct HomeOperation {
    query: HomeQuery,
    locale: Locale,
    stage: Stage,
    rows: Vec<HomeRow>,
    has_unreadable_rows: bool,
    empty_pages: usize,
    seen_tokens: HashSet<String>,
}

impl HomeOperation {
    pub(crate) fn new(query: HomeQuery, locale: Locale) -> Self {
        Self {
            query,
            locale,
            stage: Stage::Page(None),
            rows: Vec::new(),
            has_unreadable_rows: false,
            empty_pages: 0,
            seen_tokens: HashSet::new(),
        }
    }
}

impl HomeOperation {
    /// Returns the token of the next page to fetch, if the list goes on.
    fn next_token(&mut self, token: Option<PageToken>) -> Option<PageToken> {
        let token = token.filter(|_| self.rows.len() < self.query.limit)?;
        if self.empty_pages == MAX_EMPTY_PAGES {
            tracing::warn!(operation = "home", "stopping after pages without rows");
            return None;
        }
        if !self.seen_tokens.insert(token.expose().to_owned()) {
            tracing::warn!(
                operation = "home",
                "stopping after repeated continuation token"
            );
            return None;
        }
        Some(token)
    }
}

impl Operation for HomeOperation {
    type Output = Vec<HomeRow>;

    fn next_request(&self) -> Option<HttpRequest> {
        match &self.stage {
            Stage::Page(token) => Some(protocol::home_request(
                &self.query,
                token.as_ref(),
                &self.locale,
            )),
            Stage::Done => None,
        }
    }

    fn accept(&mut self, outcome: Result<String>) -> Result<()> {
        let page = protocol::parse_home(&outcome?, self.query.device)?;
        self.has_unreadable_rows |= page.has_unreadable_rows;
        self.empty_pages = if page.rows.is_empty() {
            self.empty_pages + 1
        } else {
            0
        };
        self.rows.extend(page.rows);
        if let Some(token) = self.next_token(page.next_page_token) {
            self.stage = Stage::Page(Some(token));
            return Ok(());
        }
        self.stage = Stage::Done;
        if self.rows.is_empty() && self.has_unreadable_rows {
            return Err(Error::unexpected("home", "no readable row"));
        }
        Ok(())
    }

    fn finish(mut self) -> Vec<HomeRow> {
        self.rows.truncate(self.query.limit);
        self.rows
    }
}

#[cfg(test)]
#[path = "../../tests/unit/operation_home.rs"]
mod tests;
