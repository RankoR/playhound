use super::{Operation, pages::AppPages};
use crate::{
    AppOverview, Locale, PageToken, PromotionQuery, Result, protocol, transport::HttpRequest,
};

enum Stage {
    FirstPage,
    Continuation(PageToken),
    Done,
}

/// Reads a promotion with its continuation pages up to the requested limit.
pub(crate) struct PromotionOperation {
    query: PromotionQuery,
    locale: Locale,
    stage: Stage,
    pages: AppPages,
}

impl PromotionOperation {
    pub(crate) fn new(query: PromotionQuery, locale: Locale) -> Self {
        Self {
            pages: AppPages::new("promotion", query.limit),
            query,
            locale,
            stage: Stage::FirstPage,
        }
    }
}

impl Operation for PromotionOperation {
    type Output = Vec<AppOverview>;

    fn next_request(&self) -> Option<HttpRequest> {
        match &self.stage {
            Stage::FirstPage => Some(protocol::promotion_request(
                &self.query.promotion,
                &self.locale,
            )),
            Stage::Continuation(token) => {
                Some(protocol::promotion_page_request(token, &self.locale))
            }
            Stage::Done => None,
        }
    }

    fn accept(&mut self, outcome: Result<String>) -> Result<()> {
        let page = match self.stage {
            Stage::FirstPage => protocol::parse_promotion(&outcome?)?,
            Stage::Continuation(_) => protocol::parse_promotion_page(&outcome?)?,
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
#[path = "../../tests/unit/operation_promotion.rs"]
mod tests;
