use super::*;
use crate::{
    Error, ErrorKind,
    test_support::fixtures::{robots_txt, sitemap_index_xml},
};

const FIRST: &str = "https://play.google.com/sitemaps/example-0.xml.gz";
const SECOND: &str = "https://play.google.com/sitemaps/example-1.xml.gz";

#[test]
fn reads_every_index_that_robots_txt_names() {
    let mut operation = SitemapIndexOperation::new();
    let mut paths = Vec::new();
    for body in [
        robots_txt(&["index-0.xml", "index-1.xml"]),
        sitemap_index_xml(&[FIRST]),
        sitemap_index_xml(&[SECOND]),
    ] {
        let request = operation.next_request().unwrap();
        assert_eq!(request.query, []);
        paths.push(request.path);
        operation.accept(Ok(body)).unwrap();
    }
    assert_eq!(operation.next_request(), None);
    assert_eq!(
        paths,
        [
            "/robots.txt",
            "/sitemaps/index-0.xml",
            "/sitemaps/index-1.xml"
        ]
    );
    let files = operation.finish();
    assert_eq!(
        files.iter().map(SitemapFile::as_str).collect::<Vec<_>>(),
        [FIRST, SECOND]
    );
}

#[test]
fn an_index_that_fails_makes_the_list_fail() {
    let mut operation = SitemapIndexOperation::new();
    for body in [
        robots_txt(&["index-0.xml", "index-1.xml"]),
        sitemap_index_xml(&[FIRST]),
    ] {
        operation.accept(Ok(body)).unwrap();
    }
    let error = operation
        .accept(Err(Error::HttpStatus { status: 500 }))
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::HttpStatus);
}
