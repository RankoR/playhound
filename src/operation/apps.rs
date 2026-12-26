use std::ops::Range;

use super::{Operation, is_endpoint_failure};
use crate::{AppDetails, AppId, Error, Locale, Result, protocol, transport::HttpRequest};

/// Applications per request. The storefront accepts far more; this keeps one
/// answer well below the default response-size limit.
pub(crate) const APPS_PER_REQUEST: usize = 50;

/// Refused HTTP requests in a row after which the operation gives up.
///
/// Every application can have a page of its own, so a client that Google blocks
/// would otherwise send one more request for each of them.
const MAX_REFUSALS: usize = 3;

enum Stage {
    /// Details calls, many applications in one request.
    Batch(Range<usize>),
    /// The details page of one application of the batch that ends at
    /// `batch_end`, whose call Google refused.
    HtmlPage {
        index: usize,
        batch_end: usize,
    },
    Done,
}

/// Fetches details for any number of applications, in the requested order.
///
/// Every failure ends up in the results, so finished ones are never lost.
pub(crate) struct AppsOperation {
    app_ids: Vec<AppId>,
    locale: Locale,
    stage: Stage,
    results: Vec<Option<Result<AppDetails>>>,
    refusals: usize,
    web_page_fallback: bool,
}

impl AppsOperation {
    pub(crate) fn new(app_ids: Vec<AppId>, locale: Locale) -> Self {
        Self {
            results: app_ids.iter().map(|_| None).collect(),
            stage: batch_from(0, app_ids.len()),
            app_ids,
            locale,
            refusals: 0,
            web_page_fallback: true,
        }
    }

    /// Chooses whether a refused call leads to the details page or to its error.
    pub(crate) fn web_page_fallback(mut self, enabled: bool) -> Self {
        self.web_page_fallback = enabled;
        self
    }

    fn falls_back_after(&self, error: &Error) -> bool {
        self.web_page_fallback && is_endpoint_failure(error)
    }

    /// Reads the page of an application, as if Google had refused the call.
    #[cfg(feature = "unstable-live-check")]
    pub(crate) fn from_page(app_id: AppId, locale: Locale) -> Self {
        Self {
            stage: Stage::HtmlPage {
                index: 0,
                batch_end: 1,
            },
            ..Self::new(vec![app_id], locale)
        }
    }

    /// Returns the error after which no further request makes sense.
    fn reason_to_stop(&mut self, outcome: &Result<String>) -> Option<Error> {
        match outcome {
            Err(error @ (Error::RateLimited { .. } | Error::Blocked | Error::Transport { .. })) => {
                Some(error.clone())
            }
            // The page answers this way for a missing application.
            Err(Error::HttpStatus { status: 404 })
                if matches!(self.stage, Stage::HtmlPage { .. }) =>
            {
                self.refusals = 0;
                None
            }
            Err(error @ Error::HttpStatus { .. }) => {
                self.refusals += 1;
                (self.refusals == MAX_REFUSALS).then(|| error.clone())
            }
            _ => {
                self.refusals = 0;
                None
            }
        }
    }

    fn accept_batch(&mut self, batch: Range<usize>, outcome: Result<String>) {
        let answers =
            outcome.and_then(|body| protocol::parse_apps(&body, &self.app_ids[batch.clone()]));
        match answers {
            Ok(answers) => {
                for (index, answer) in batch.clone().zip(answers) {
                    self.results[index] = match answer {
                        Err(error) if self.falls_back_after(&error) => {
                            tracing::warn!(
                                operation = "app",
                                app_id = %self.app_ids[index],
                                %error,
                                "falling back to the details page"
                            );
                            None
                        }
                        answer => Some(answer),
                    };
                }
            }
            Err(error) if self.falls_back_after(&error) => {
                tracing::warn!(
                    operation = "app",
                    applications = batch.len(),
                    %error,
                    "falling back to the details pages"
                );
            }
            Err(error) => self.fail_open(batch.clone(), &error),
        }
        self.stage = self.next_stage(batch.start, batch.end);
    }

    fn accept_page(&mut self, index: usize, batch_end: usize, outcome: Result<String>) {
        let app_id = &self.app_ids[index];
        self.results[index] = Some(match outcome {
            Err(Error::HttpStatus { status: 404 }) => Err(Error::AppNotFound {
                app_id: app_id.to_string(),
            }),
            outcome => outcome.and_then(|html| protocol::parse_app_html(&html, app_id.clone())),
        });
        self.stage = self.next_stage(index + 1, batch_end);
    }

    /// Continues with the refused calls of the current batch, then with the next batch.
    fn next_stage(&self, start: usize, batch_end: usize) -> Stage {
        (start..batch_end)
            .find(|index| self.results[*index].is_none())
            .map_or_else(
                || batch_from(batch_end, self.app_ids.len()),
                |index| Stage::HtmlPage { index, batch_end },
            )
    }

    fn fail_open(&mut self, range: Range<usize>, error: &Error) {
        for result in &mut self.results[range] {
            result.get_or_insert_with(|| Err(error.clone()));
        }
    }
}

fn batch_from(start: usize, count: usize) -> Stage {
    if start < count {
        Stage::Batch(start..count.min(start + APPS_PER_REQUEST))
    } else {
        Stage::Done
    }
}

impl Operation for AppsOperation {
    type Output = Vec<Result<AppDetails>>;

    fn next_request(&self) -> Option<HttpRequest> {
        match &self.stage {
            Stage::Batch(batch) => Some(protocol::apps_request(
                &self.app_ids[batch.clone()],
                &self.locale,
            )),
            Stage::HtmlPage { index, .. } => Some(protocol::app_html_request(
                &self.app_ids[*index],
                &self.locale,
            )),
            Stage::Done => None,
        }
    }

    fn accept(&mut self, outcome: Result<String>) -> Result<()> {
        if let Some(error) = self.reason_to_stop(&outcome) {
            self.fail_open(0..self.app_ids.len(), &error);
            self.stage = Stage::Done;
            return Ok(());
        }
        match &self.stage {
            Stage::Batch(batch) => self.accept_batch(batch.clone(), outcome),
            Stage::HtmlPage { index, batch_end } => self.accept_page(*index, *batch_end, outcome),
            Stage::Done => {}
        }
        Ok(())
    }

    fn finish(self) -> Vec<Result<AppDetails>> {
        self.results
            .into_iter()
            .map(|result| {
                result.unwrap_or_else(|| Err(Error::unexpected("app", "operation is incomplete")))
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/operation_apps.rs"]
mod tests;
