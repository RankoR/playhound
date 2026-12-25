use std::collections::HashSet;

use super::{Operation, is_endpoint_failure};
use crate::{
    AppId, AppOverview, Locale, PageToken, Result, SearchQuery,
    protocol::{self, SearchPage},
    transport::HttpRequest,
};

enum Stage {
    /// The search call, which reaches every result.
    Call,
    /// The search page, used when Google refuses the call.
    HtmlPage,
    Continuation(PageToken),
    Done,
}

/// A search that follows continuation pages up to the requested limit.
pub(crate) struct SearchOperation {
    query: SearchQuery,
    locale: Locale,
    stage: Stage,
    items: Vec<AppOverview>,
    seen_apps: HashSet<AppId>,
    seen_tokens: HashSet<String>,
}

impl SearchOperation {
    pub(crate) fn new(query: SearchQuery, locale: Locale) -> Self {
        Self {
            query,
            locale,
            stage: Stage::Call,
            items: Vec::new(),
            seen_apps: HashSet::new(),
            seen_tokens: HashSet::new(),
        }
    }

    fn add_page(&mut self, page: SearchPage) -> Stage {
        let known = self.items.len();
        for app in page.items {
            if self.seen_apps.insert(app.app_id.clone()) {
                self.items.push(app);
            }
        }
        if self.items.len() == known || self.items.len() >= self.query.limit {
            return Stage::Done;
        }
        match page.next_page_token {
            Some(token) if self.seen_tokens.insert(token.expose().to_owned()) => {
                Stage::Continuation(token)
            }
            Some(_) => {
                tracing::warn!(
                    operation = "search",
                    "stopping after repeated continuation token"
                );
                Stage::Done
            }
            None => Stage::Done,
        }
    }
}

impl Operation for SearchOperation {
    type Output = Vec<AppOverview>;

    fn next_request(&self) -> Option<HttpRequest> {
        match &self.stage {
            Stage::Call => Some(protocol::search_request(&self.query, &self.locale)),
            Stage::HtmlPage => Some(protocol::search_html_request(&self.query, &self.locale)),
            Stage::Continuation(token) => {
                Some(protocol::search_page_request(token.expose(), &self.locale))
            }
            Stage::Done => None,
        }
    }

    fn accept(&mut self, outcome: Result<String>) -> Result<()> {
        let page = match self.stage {
            Stage::Call => match outcome.and_then(|body| protocol::parse_search(&body)) {
                Err(error) if is_endpoint_failure(&error) => {
                    tracing::warn!(operation = "search", %error, "falling back to the search page");
                    self.stage = Stage::HtmlPage;
                    return Ok(());
                }
                page => page?,
            },
            Stage::HtmlPage => protocol::parse_search_html(&outcome?)?,
            Stage::Continuation(_) => protocol::parse_search_page(&outcome?)?,
            Stage::Done => return Ok(()),
        };
        self.stage = self.add_page(page);
        Ok(())
    }

    fn finish(mut self) -> Vec<AppOverview> {
        self.items.truncate(self.query.limit);
        self.items
    }
}

#[cfg(test)]
#[path = "../../tests/unit/operation_search.rs"]
mod tests;
