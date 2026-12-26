//! Request sequences shared by the asynchronous and the blocking client.

mod apps;
mod clusters;
mod events;
mod home;
mod pages;
mod promotion;
mod review_history;
mod search;
mod sitemaps;

#[cfg(feature = "unstable-live-check")]
pub(crate) use apps::APPS_PER_REQUEST;
pub(crate) use apps::AppsOperation;
pub(crate) use clusters::{ClusterOperation, ClusterSource};
pub(crate) use events::EventsOperation;
pub(crate) use home::HomeOperation;
pub(crate) use promotion::PromotionOperation;
pub(crate) use review_history::ReviewHistoryOperation;
pub(crate) use search::SearchOperation;
pub(crate) use sitemaps::SitemapIndexOperation;

use crate::{Error, Result, transport::HttpRequest};

/// An operation that may take several requests.
///
/// Implementations only build requests and consume response bodies. The clients
/// drive them and do the actual transfer, so pagination and fallbacks behave
/// the same in both.
pub(crate) trait Operation {
    type Output;

    /// Returns the next request, or `None` when the operation is complete.
    fn next_request(&self) -> Option<HttpRequest>;

    /// Consumes the outcome of the request that `next_request` returned.
    ///
    /// An error ends the operation. An implementation that has another way to
    /// get the data handles a failed outcome itself and returns `Ok`.
    fn accept(&mut self, outcome: Result<String>) -> Result<()>;

    /// Returns the collected result.
    fn finish(self) -> Self::Output;
}

/// Reports whether another storefront endpoint may still answer after `error`.
///
/// That holds when the storefront refused or changed one call, and not when the
/// connection failed, the caller should slow down, or Google blocks the caller.
fn is_endpoint_failure(error: &Error) -> bool {
    matches!(
        error,
        Error::RpcStatus { .. }
            | Error::HttpStatus { .. }
            | Error::UnexpectedResponse { .. }
            | Error::Parse { .. }
    )
}
