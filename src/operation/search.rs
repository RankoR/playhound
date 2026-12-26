use super::{Operation, is_endpoint_failure, pages::AppPages};
use crate::{
    AppOverview, Locale, PageToken, Result, SearchQuery, protocol, transport::HttpRequest,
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
    pages: AppPages,
    web_page_fallback: bool,
}

impl SearchOperation {
    pub(crate) fn new(query: SearchQuery, locale: Locale) -> Self {
        Self {
            pages: AppPages::new("search", query.limit),
            query,
            locale,
            stage: Stage::Call,
            web_page_fallback: true,
        }
    }

    /// Chooses whether a refused call leads to the search page or to its error.
    pub(crate) fn web_page_fallback(mut self, enabled: bool) -> Self {
        self.web_page_fallback = enabled;
        self
    }

    /// Starts with the search page, as if Google had refused the call.
    #[cfg(feature = "unstable-live-check")]
    pub(crate) fn from_page(query: SearchQuery, locale: Locale) -> Self {
        Self {
            stage: Stage::HtmlPage,
            ..Self::new(query, locale)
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
                Err(error) if self.web_page_fallback && is_endpoint_failure(&error) => {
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
        self.stage = self
            .pages
            .add(page)
            .map_or(Stage::Done, Stage::Continuation);
        Ok(())
    }

    fn finish(self) -> Vec<AppOverview> {
        self.pages.finish()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/operation_search.rs"]
mod tests;
