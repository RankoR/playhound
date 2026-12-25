use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{robots_txt, sitemap_index_xml, sitemap_xml},
};

#[test]
fn robots_txt_names_the_index_files() {
    let robots = robots_txt(&[
        "example-index-0.xml",
        "example-index-1.xml",
        "example-index-0.xml",
    ]);
    assert_eq!(
        parse_robots(&robots).unwrap(),
        [
            "/sitemaps/example-index-0.xml",
            "/sitemaps/example-index-1.xml"
        ]
    );
    assert_eq!(
        parse_robots("SITEMAP:https://play.google.com/sitemaps/example.xml\r\n").unwrap(),
        ["/sitemaps/example.xml"]
    );
}

#[test]
fn an_index_on_another_host_is_never_used() {
    let foreign = "Sitemap: https://example.invalid/sitemaps/index.xml\n";
    let mixed = format!("{foreign}{}", robots_txt(&["example.xml"]));
    assert_eq!(parse_robots(&mixed).unwrap(), ["/sitemaps/example.xml"]);
    for robots in [foreign, "User-agent: *\n", ""] {
        assert_eq!(
            parse_robots(robots).unwrap_err().kind(),
            ErrorKind::UnexpectedResponse
        );
    }
}

#[test]
fn reads_the_files_of_an_index_and_skips_foreign_ones() {
    let first = "https://play.google.com/sitemaps/example-0.xml.gz";
    let second = "https://play.google.com/sitemaps/example-1.xml.gz";
    let foreign = "https://example.invalid/sitemaps/example-2.xml.gz";
    let files = parse_sitemap_index(&sitemap_index_xml(&[first, foreign, second])).unwrap();
    assert_eq!(
        files.iter().map(SitemapFile::as_str).collect::<Vec<_>>(),
        [first, second]
    );
    let error = parse_sitemap_index(&sitemap_index_xml(&[foreign])).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
}

#[test]
fn classifies_store_pages() {
    let pages = [
        (
            "/store/apps/details?id=com.example.app",
            SitemapKind::Application,
        ),
        (
            "/pc-store/games/details?id=com.example.app",
            SitemapKind::PcGame,
        ),
        (
            "/store/books/details/Example_Book?id=EXAMPLE",
            SitemapKind::Book,
        ),
        (
            "/store/audiobooks/details/Example?id=EXAMPLE",
            SitemapKind::Audiobook,
        ),
        ("/store/books/series?id=EXAMPLE", SitemapKind::Series),
        ("/store/audiobooks/series?id=EXAMPLE", SitemapKind::Series),
        (
            "/store/books/container/books_series_EXAMPLE_free",
            SitemapKind::BookList,
        ),
        (
            "/store/info/name/Example_Author?id=example",
            SitemapKind::Author,
        ),
        ("/store/info/name?id=example", SitemapKind::Author),
        ("/store/apps/editorial?id=example", SitemapKind::Editorial),
        (
            "/store/apps/eventdetails/1000000000000000001",
            SitemapKind::Event,
        ),
        ("/store/future/details?id=example", SitemapKind::Other),
        ("/", SitemapKind::Other),
    ];
    let urls = pages.map(|(path, _)| format!("https://play.google.com{path}"));
    let entries = parse_sitemap(&sitemap_xml(&urls.each_ref().map(String::as_str))).unwrap();
    assert_eq!(entries.len(), pages.len());
    for (entry, (path, kind)) in entries.iter().zip(pages) {
        assert_eq!(entry.kind, kind, "{path}");
        assert!(entry.url.as_str().ends_with(path));
        let has_app = matches!(kind, SitemapKind::Application | SitemapKind::PcGame);
        assert_eq!(
            entry.app_id.as_ref().map(AppId::as_str),
            has_app.then_some("com.example.app")
        );
    }
}

#[test]
fn unusual_addresses_do_not_break_a_file() {
    let entries = parse_sitemap(&sitemap_xml(&[
        "https://play.google.com/store/apps/details?hl=en&amp;id=com.example.app",
        "not an address",
        "https://play.google.com/store/apps/details?hl=en&#38;id=com.example.app",
        "https://play.google.com/store/apps/details",
        "https://example.invalid/store/apps/details?id=com.example.app",
    ]))
    .unwrap();
    let ids = entries
        .iter()
        .map(|entry| (entry.kind, entry.app_id.as_ref().map(ToString::to_string)));
    assert_eq!(
        ids.collect::<Vec<_>>(),
        [
            (SitemapKind::Application, Some("com.example.app".to_owned())),
            (SitemapKind::Application, None),
            (SitemapKind::Other, None),
        ]
    );
    assert_eq!(unescape("a&amp;lt;b&lt;c").unwrap(), "a&lt;b<c");
}

#[test]
fn an_empty_file_is_empty_and_an_unknown_one_is_an_error() {
    assert_eq!(parse_sitemap(&sitemap_xml(&[])).unwrap(), Vec::new());
    let complete = sitemap_xml(&["https://play.google.com/store/apps/details?id=com.example.app"]);
    for unknown in [
        "",
        "<html><body>not found</body></html>",
        &sitemap_index_xml(&["https://play.google.com/sitemaps/example.xml.gz"]),
        &complete[..complete.len() - 5],
        &sitemap_xml(&["not an address"]),
        &complete.replace("loc>", "address>"),
    ] {
        assert_eq!(
            parse_sitemap(unknown).unwrap_err().kind(),
            ErrorKind::UnexpectedResponse
        );
    }
}
