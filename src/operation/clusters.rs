use super::{Operation, pages::AppPages};
use crate::{
    AppCluster, AppId, AppOverview, Locale, PageToken, Result, protocol, transport::HttpRequest,
};

/// Where the first page of a cluster comes from.
pub(crate) enum ClusterSource {
    /// A cluster on the page of an application.
    App { app_id: AppId, cluster: AppCluster },
    /// The application list of a developer.
    Developer { developer_id: String },
}

impl ClusterSource {
    const fn operation(&self) -> &'static str {
        match self {
            Self::App { .. } => "similar",
            Self::Developer { .. } => "developer-apps",
        }
    }
}

enum Stage {
    First,
    Continuation(PageToken),
    Done,
}

/// Reads a cluster of applications and follows its continuation pages up to a limit.
pub(crate) struct ClusterOperation {
    source: ClusterSource,
    locale: Locale,
    stage: Stage,
    pages: AppPages,
}

impl ClusterOperation {
    pub(crate) fn new(source: ClusterSource, limit: usize, locale: Locale) -> Self {
        Self {
            pages: AppPages::new(source.operation(), limit),
            source,
            locale,
            stage: Stage::First,
        }
    }
}

impl Operation for ClusterOperation {
    type Output = Vec<AppOverview>;

    fn next_request(&self) -> Option<HttpRequest> {
        match &self.stage {
            Stage::First => Some(match &self.source {
                ClusterSource::App { app_id, .. } => {
                    protocol::similar_request(app_id, &self.locale)
                }
                ClusterSource::Developer { developer_id } => {
                    protocol::developer_apps_request(developer_id, &self.locale)
                }
            }),
            Stage::Continuation(token) => {
                Some(protocol::cluster_page_request(token.expose(), &self.locale))
            }
            Stage::Done => None,
        }
    }

    fn accept(&mut self, outcome: Result<String>) -> Result<()> {
        let body = outcome?;
        let page = match self.stage {
            Stage::First => match &self.source {
                ClusterSource::App { app_id, cluster } => {
                    protocol::parse_similar(&body, app_id, *cluster)?
                }
                ClusterSource::Developer { .. } => protocol::parse_developer_apps(&body)?,
            },
            Stage::Continuation(_) => protocol::parse_cluster_page(&body, self.source.operation())?,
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
#[path = "../../tests/unit/operation_clusters.rs"]
mod tests;
