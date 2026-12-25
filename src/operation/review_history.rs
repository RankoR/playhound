use super::Operation;
use crate::{AppId, Error, Locale, Result, ReviewVersion, protocol, transport::HttpRequest};

/// Status of the history call for a review that has only one version.
const NO_HISTORY: u32 = 13;

enum Gap {
    /// The date of the current version. Google sends some histories without
    /// dates.
    Date,
    /// The only version. Google has no history for some reviews that were never
    /// edited. The error is the result if the review turns out edited.
    Version(Error),
}

enum Stage {
    History,
    /// The review itself, for what the history lacks.
    Review(Gap),
    Done,
}

/// Fetches all versions of one review.
pub(crate) struct ReviewHistoryOperation {
    app_id: AppId,
    review_id: String,
    locale: Locale,
    stage: Stage,
    versions: Vec<ReviewVersion>,
}

impl ReviewHistoryOperation {
    pub(crate) fn new(app_id: AppId, review_id: String, locale: Locale) -> Self {
        Self {
            app_id,
            review_id,
            locale,
            stage: Stage::History,
            versions: Vec::new(),
        }
    }
}

impl Operation for ReviewHistoryOperation {
    type Output = Vec<ReviewVersion>;

    fn next_request(&self) -> Option<HttpRequest> {
        match self.stage {
            Stage::History => Some(protocol::review_history_request(
                &self.app_id,
                &self.review_id,
                &self.locale,
            )),
            Stage::Review(_) => Some(protocol::single_review_request(
                &self.app_id,
                &self.review_id,
                &self.locale,
            )),
            Stage::Done => None,
        }
    }

    fn accept(&mut self, outcome: Result<String>) -> Result<()> {
        match std::mem::replace(&mut self.stage, Stage::Done) {
            Stage::History => {
                let history =
                    outcome.and_then(|body| protocol::parse_review_history(&body, &self.review_id));
                match history {
                    Ok(versions) => {
                        self.stage = match versions.first() {
                            None => Stage::Review(Gap::Version(Error::unexpected(
                                "review history",
                                "no versions of an edited review",
                            ))),
                            Some(current) if current.date.is_none() => Stage::Review(Gap::Date),
                            Some(_) => Stage::Done,
                        };
                        self.versions = versions;
                    }
                    Err(
                        error @ Error::RpcStatus {
                            code: NO_HISTORY, ..
                        },
                    ) => self.stage = Stage::Review(Gap::Version(error)),
                    Err(error) => return Err(error),
                }
            }
            Stage::Review(gap) => {
                let review = protocol::parse_review(&outcome?, &self.review_id);
                match (gap, review) {
                    (Gap::Date, Ok(review)) => {
                        if let Some(current) = self.versions.first_mut() {
                            current.date = review.date;
                        }
                    }
                    // The versions are complete without the date.
                    (Gap::Date, Err(error)) => tracing::warn!(
                        operation = "review history",
                        %error,
                        "leaving the current version without a date"
                    ),
                    (Gap::Version(_), Err(error)) => return Err(error),
                    (Gap::Version(error), Ok(review)) if review.edited => return Err(error),
                    (Gap::Version(_), Ok(review)) => self.versions = vec![review.into()],
                }
            }
            Stage::Done => {}
        }
        Ok(())
    }

    fn finish(self) -> Vec<ReviewVersion> {
        self.versions
    }
}

#[cfg(test)]
#[path = "../../tests/unit/operation_review_history.rs"]
mod tests;
