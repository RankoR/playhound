use serde_json::json;

use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{categories_rpc, menu_link, rejected_rpc, rpc},
};

fn info(category: Category, name: &str, parent: Option<Category>) -> CategoryInfo {
    CategoryInfo {
        category,
        name: name.into(),
        parent,
    }
}

#[test]
fn reads_categories_with_their_parent_and_skips_other_links() {
    assert_eq!(
        parse_categories(&categories_rpc()).unwrap(),
        [
            info(Category::ArtAndDesign, "Art & Design", None),
            info(Category::custom("FUTURE_CATEGORY").unwrap(), "Future", None),
            info(Category::Game, "Games", None),
            info(Category::GameAction, "Action", Some(Category::Game)),
            info(Category::Family, "Kids", None),
            info(
                Category::FamilyPretend,
                "Pretend Play",
                Some(Category::Family)
            ),
        ]
    );
}

#[test]
fn a_category_without_a_name_does_not_break_the_list() {
    let entries = json!([
        [6, ["/store/apps/category/TOOLS"]],
        [6, ["/store/apps/category/", "No ID"]],
        [6, null],
        menu_link("/store/apps/category/WEATHER", "Weather"),
    ]);
    let menu = json!([[null, [[2, null, "Categories", [[5, null, null, entries]]]]]]);
    assert_eq!(
        parse_categories(&rpc("KT5WVe", menu)).unwrap(),
        [info(Category::Weather, "Weather", None)]
    );
}

#[test]
fn a_menu_without_categories_is_an_error() {
    for menu in [
        json!([]),
        json!([[null, []]]),
        json!([[null, [[1, ["/store/apps", "Home"]]]]]),
        json!([[
            null,
            [[2, null, "Categories", [[5, null, null, [["moved"]]]]]]
        ]]),
    ] {
        let error = parse_categories(&rpc("KT5WVe", menu)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
    let error = parse_categories(&rejected_rpc("KT5WVe", 5)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::RpcStatus);
}
