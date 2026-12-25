use serde_json::json;
use url::Url;

use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{
        empty_app_row_rpc, rejected_rpc, rpc, rpc_calls, set_path, stories_rpc, story,
    },
};

#[test]
fn the_call_names_the_application() {
    let app_id = AppId::new("com.example.app").unwrap();
    let wire = stories_request(&app_id, &Locale::new("pt", "br").unwrap());
    assert!(wire.query.contains(&("hl".into(), "pt".into())));
    assert_eq!(
        rpc_calls(&wire),
        [(
            "yowZ5".to_owned(),
            json!([[null, [[3, [10]], null, null, [184]], ["com.example.app", 7]]])
        )]
    );
}

#[test]
fn reads_all_fields_of_a_story() {
    let stories = parse_stories(&stories_rpc(vec![story("mc_example")])).unwrap();
    assert_eq!(
        stories,
        [EditorialStory {
            id: "mc_example".into(),
            url: Url::parse("https://play.google.com/store/apps/editorial?id=mc_example").unwrap(),
            title: "Example & title".into(),
            subtitle: Some("Example subtitle".into()),
            label: Some("Example label".into()),
            image_url: Some(Url::parse("https://example.invalid/story.png").unwrap()),
        }]
    );
}

#[test]
fn a_story_without_optional_fields_is_still_read() {
    let link = "/store/apps/editorial?id=mc_example";
    let entry =
        json!([{"3": [null, "Example"], "8": [null, null, null, null, [null, null, link]]}]);
    let stories = parse_stories(&stories_rpc(vec![entry])).unwrap();
    assert_eq!(stories[0].title, "Example");
    assert_eq!(stories[0].subtitle, None);
    assert_eq!(stories[0].label, None);
    assert_eq!(stories[0].image_url, None);
}

#[test]
fn an_application_without_stories_has_an_empty_list() {
    let stories = parse_stories(&empty_app_row_rpc("yowZ5")).unwrap();
    assert_eq!(stories, Vec::new());
}

#[test]
fn unreadable_stories_are_skipped_until_none_is_left() {
    for link in [
        "/store/apps/editorial",
        "/store/apps/details?id=com.example.app",
    ] {
        let mut moved = story("mc_example");
        set_path(&mut moved, &[7, 4, 2], json!(link));
        let body = stories_rpc(vec![moved.clone(), story("mc_example")]);
        assert_eq!(parse_stories(&body).unwrap().len(), 1);
        let error = parse_stories(&stories_rpc(vec![moved])).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
}

#[test]
fn unknown_shapes_and_rejections_are_errors() {
    for inner in [json!([]), json!([null, [null, [["moved"]]]])] {
        let error = parse_stories(&rpc("yowZ5", inner)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    }
    let error = parse_stories(&rejected_rpc("yowZ5", 5)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::RpcStatus);
}
