use std::borrow::Cow;

use url::Url;

use crate::{AppId, Error, Result, SitemapEntry, SitemapFile, SitemapKind, model::sitemap_path};

/// Returns the paths of the index files that `robots.txt` names.
pub(crate) fn parse_robots(input: &str) -> Result<Vec<String>> {
    let mut paths = Vec::new();
    let urls = input
        .lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(field, _)| field.trim().eq_ignore_ascii_case("sitemap"))
        .map(|(_, url)| url.trim());
    for url in urls {
        match sitemap_path(url, ".xml").map(ToOwned::to_owned) {
            Some(path) if paths.contains(&path) => {}
            Some(path) => paths.push(path),
            None => tracing::warn!(
                operation = "sitemap",
                "skipping index outside the sitemap directory"
            ),
        }
    }
    if paths.is_empty() {
        return Err(Error::unexpected(
            "sitemap",
            "robots.txt names no sitemap index",
        ));
    }
    Ok(paths)
}

pub(crate) fn parse_sitemap_index(input: &str) -> Result<Vec<SitemapFile>> {
    parse_locations(input, "sitemapindex", |url| SitemapFile::new(url).ok())
}

pub(crate) fn parse_sitemap(input: &str) -> Result<Vec<SitemapEntry>> {
    parse_locations(input, "urlset", |url| Url::parse(&url).ok().map(entry))
}

/// Reads the `<loc>` elements of a sitemap document.
///
/// The format is fixed and flat, and almost all of a file is about 400 language
/// links for each page. A scan for the one needed element avoids a tree of the
/// whole document. It knows no comments and no CDATA sections, which these files
/// do not have.
fn parse_locations<T>(
    input: &str,
    root: &str,
    read: impl Fn(String) -> Option<T>,
) -> Result<Vec<T>> {
    let content = root_content(input, root)
        .ok_or_else(|| Error::unexpected("sitemap", format!("missing complete {root} element")))?;
    let mut items = Vec::new();
    for rest in content.split("<loc>").skip(1) {
        let item = rest
            .split_once("</loc>")
            .and_then(|(url, _)| read(unescape(url.trim())?.into_owned()));
        if item.is_none() {
            tracing::warn!(operation = "sitemap", "skipping unreadable address");
        }
        items.extend(item);
    }
    if items.is_empty() && !content.trim().is_empty() {
        return Err(Error::unexpected("sitemap", "no readable address"));
    }
    Ok(items)
}

/// Returns the text between the tags of the root element.
///
/// A missing end tag means that the document was cut off.
fn root_content<'a>(input: &'a str, root: &str) -> Option<&'a str> {
    let (_, rest) = input.split_once(&format!("<{root}"))?;
    let (_, rest) = rest.split_once('>')?;
    rest.rsplit_once(&format!("</{root}>"))
        .map(|(content, _)| content)
}

/// Replaces the five entities that the sitemap format uses in an address.
///
/// Returns `None` for a character number such as `&#38;`, which the format does
/// not use. The address would silently be a wrong one.
fn unescape(text: &str) -> Option<Cow<'_, str>> {
    if !text.contains('&') {
        return Some(Cow::Borrowed(text));
    }
    if text.contains("&#") {
        return None;
    }
    // The ampersand comes last, or `&amp;lt;` would be decoded twice.
    Some(Cow::Owned(
        text.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&amp;", "&"),
    ))
}

fn entry(url: Url) -> SitemapEntry {
    let kind = kind(&url);
    let app_id = matches!(kind, SitemapKind::Application | SitemapKind::PcGame)
        .then(|| url.query_pairs().find(|(name, _)| name == "id"))
        .flatten()
        .and_then(|(_, id)| AppId::new(id).ok());
    SitemapEntry { url, kind, app_id }
}

fn kind(url: &Url) -> SitemapKind {
    if url.host_str() != Some("play.google.com") {
        return SitemapKind::Other;
    }
    let mut segments = url.path().trim_start_matches('/').split('/');
    match [segments.next(), segments.next(), segments.next()].map(Option::unwrap_or_default) {
        ["store", "apps", "details"] => SitemapKind::Application,
        ["pc-store", "games", "details"] => SitemapKind::PcGame,
        ["store", "books", "details"] => SitemapKind::Book,
        ["store", "audiobooks", "details"] => SitemapKind::Audiobook,
        ["store", "books" | "audiobooks", "series"] => SitemapKind::Series,
        ["store", "books", "container"] => SitemapKind::BookList,
        ["store", "info", "name"] => SitemapKind::Author,
        ["store", "apps", "editorial"] => SitemapKind::Editorial,
        ["store", "apps", "eventdetails"] => SitemapKind::Event,
        _ => SitemapKind::Other,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_sitemaps.rs"]
mod tests;
