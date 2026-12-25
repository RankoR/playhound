use serde_json::json;

use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{
        cluster, cluster_page_rpc, developer_apps_rpc, empty_developer_apps_rpc, fold_tail,
        rejected_rpc, rpc, similar_cluster, similar_rpc,
    },
};

const SEE_ALL: &str = "/store/apps/collection/cluster?gsr=EXAMPLE";

fn parse(input: &str, wanted: AppCluster) -> Result<Page<AppOverview>> {
    parse_similar(input, &AppId::new("com.example.app").unwrap(), wanted)
}

fn ids(page: &Page<AppOverview>) -> Vec<&str> {
    page.items.iter().map(|app| app.app_id.as_str()).collect()
}

#[test]
fn clusters_are_told_apart_by_name_or_developer_link() {
    for developer in [
        cluster(
            Some("more_by_1000000000000000001"),
            SEE_ALL,
            &["com.example.sibling"],
            None,
        ),
        cluster(
            None,
            "/store/apps/dev?id=1000000000000000001",
            &["com.example.sibling"],
            None,
        ),
    ] {
        let games = cluster(
            Some("similar_apps_GAME"),
            SEE_ALL,
            &["com.example.game"],
            Some("NEXT"),
        );
        let body = similar_rpc(vec![developer, games]);
        let page = parse(&body, AppCluster::Similar).unwrap();
        assert_eq!(ids(&page), ["com.example.game"]);
        assert_eq!(page.next_page_token.unwrap().expose(), "NEXT");
        let page = parse(&body, AppCluster::SameDeveloper).unwrap();
        assert_eq!(ids(&page), ["com.example.sibling"]);
        assert!(page.next_page_token.is_none());
    }
}

#[test]
fn cards_of_a_cluster_are_read_like_search_cards() {
    let body = similar_rpc(vec![similar_cluster(&["com.example.one"], None)]);
    let page = parse(&body, AppCluster::Similar).unwrap();
    assert_eq!(page.items[0].title, "Example App");
    assert_eq!(page.items[0].is_free, Some(true));
    assert_eq!(page.items[0].genre.as_deref(), Some("Tools"));
}

#[test]
fn folded_sections_are_read() {
    let section = fold_tail(&similar_cluster(&["com.example.one"], Some("NEXT")), 0);
    let page = parse(&similar_rpc(vec![section]), AppCluster::Similar).unwrap();
    assert_eq!(ids(&page), ["com.example.one"]);
    assert!(page.next_page_token.is_some());
}

#[test]
fn a_missing_cluster_is_empty() {
    let none = rpc("ag2B9c", json!([null, [null, null, null, [], false]]));
    let only_similar = similar_rpc(vec![similar_cluster(&["com.example.one"], None)]);
    for body in [none, only_similar] {
        let page = parse(&body, AppCluster::SameDeveloper).unwrap();
        assert_eq!(page.items, Vec::new());
        assert!(page.next_page_token.is_none());
    }
}

#[test]
fn unknown_shapes_are_errors() {
    let unknown = || cluster(Some("future"), SEE_ALL, &["com.example.one"], None);
    let mut unreadable = similar_cluster(&[], None);
    unreadable[21][0] = json!([["moved"]]);
    for body in [
        rpc("ag2B9c", json!([])),
        similar_rpc(vec![]),
        similar_rpc(vec![unknown()]),
        similar_rpc(vec![unreadable]),
    ] {
        let error = parse(&body, AppCluster::Similar).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
    // An unknown cluster next to the wanted one does no harm.
    let known = similar_cluster(&["com.example.two"], None);
    let page = parse(&similar_rpc(vec![unknown(), known]), AppCluster::Similar).unwrap();
    assert_eq!(ids(&page), ["com.example.two"]);
}

#[test]
fn status_five_means_a_missing_application() {
    let error = parse(&rejected_rpc("ag2B9c", 5), AppCluster::Similar).unwrap_err();
    assert!(matches!(error, Error::AppNotFound { app_id } if app_id == "com.example.app"));
    let error = parse(&rejected_rpc("ag2B9c", 3), AppCluster::Similar).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::RpcStatus);
}

#[test]
fn continuation_pages_hold_the_same_section() {
    let page = parse_cluster_page(
        &cluster_page_rpc(&["com.example.two"], Some("MORE")),
        "similar",
    )
    .unwrap();
    assert_eq!(ids(&page), ["com.example.two"]);
    assert_eq!(page.next_page_token.unwrap().expose(), "MORE");

    let error = parse_cluster_page(&rpc("qnKhOb", json!([])), "similar").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    let error = parse_cluster_page(&rejected_rpc("qnKhOb", 5), "similar").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::RpcStatus);
}

#[test]
fn developer_applications_are_read_and_an_unknown_developer_has_none() {
    let page =
        parse_developer_apps(&developer_apps_rpc(&["com.example.one"], Some("NEXT"))).unwrap();
    assert_eq!(ids(&page), ["com.example.one"]);
    assert_eq!(page.next_page_token.unwrap().expose(), "NEXT");

    let page = parse_developer_apps(&empty_developer_apps_rpc()).unwrap();
    assert_eq!(page.items, Vec::new());
    assert!(page.next_page_token.is_none());

    for (body, kind) in [
        (rpc("MRTdke", json!([])), ErrorKind::UnexpectedResponse),
        (
            rpc("MRTdke", json!([[null, [["moved"]]]])),
            ErrorKind::UnexpectedResponse,
        ),
        (rejected_rpc("MRTdke", 5), ErrorKind::RpcStatus),
    ] {
        assert_eq!(parse_developer_apps(&body).unwrap_err().kind(), kind);
    }
}
