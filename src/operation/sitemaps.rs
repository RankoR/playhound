use std::collections::VecDeque;

use super::Operation;
use crate::{Result, SitemapFile, protocol, transport::HttpRequest};

const ROBOTS_PATH: &str = "/robots.txt";

/// Reads the list of sitemap files.
///
/// The index files come from `robots.txt`: one index holds at most 50,000
/// files, so their number grows with the catalogue.
pub(crate) struct SitemapIndexOperation {
    pending: VecDeque<String>,
    files: Vec<SitemapFile>,
}

impl SitemapIndexOperation {
    pub(crate) fn new() -> Self {
        Self {
            pending: VecDeque::from([ROBOTS_PATH.to_owned()]),
            files: Vec::new(),
        }
    }
}

impl Operation for SitemapIndexOperation {
    type Output = Vec<SitemapFile>;

    fn next_request(&self) -> Option<HttpRequest> {
        self.pending
            .front()
            .map(|path| protocol::sitemap_request(path))
    }

    fn accept(&mut self, outcome: Result<String>) -> Result<()> {
        let body = outcome?;
        if self.pending.pop_front().as_deref() == Some(ROBOTS_PATH) {
            self.pending.extend(protocol::parse_robots(&body)?);
        } else {
            self.files.extend(protocol::parse_sitemap_index(&body)?);
        }
        Ok(())
    }

    fn finish(self) -> Vec<SitemapFile> {
        self.files
    }
}

#[cfg(test)]
#[path = "../../tests/unit/operation_sitemaps.rs"]
mod tests;
