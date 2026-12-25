//! Tests for the choice of the applications that the checks use.

use playhound::{AppDetails, AppId, AppOverview, Promotion};
use playhound_xtask::live::subjects::{
    Charts, Subjects, developers, fullest, group, medium_rated, mixed, most_rated, pick, siblings,
};
use serde_json::json;

fn card(name: &str, on_sale: bool) -> AppOverview {
    let money = json!({"micros": 1, "currency": "USD", "formatted": "$1"});
    serde_json::from_value(json!({
        "app_id": format!("com.example.{name}"),
        "title": "Example App",
        "store_url": "https://example.invalid/x",
        "sale": on_sale.then(|| json!({"original_price": money}))
    }))
    .unwrap()
}

fn cards(prefix: &str, count: usize) -> Vec<AppOverview> {
    (0..count)
        .map(|index| card(&format!("{prefix}{index}"), false))
        .collect()
}

fn details(name: &str, ratings: u64, version: Option<&str>) -> AppDetails {
    let mut record = serde_json::to_value(card(name, false)).unwrap();
    record["comments"] = json!([]);
    record["ratings"] = json!(ratings);
    record["version"] = json!(version);
    serde_json::from_value(record).unwrap()
}

fn names(apps: &[&AppDetails]) -> String {
    apps.iter()
        .map(|app| {
            app.overview
                .app_id
                .as_str()
                .trim_start_matches("com.example.")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn an_application_in_two_charts_counts_once() {
    let charts = Charts {
        free: [cards("a", 3), cards("g", 2)],
        grossing: [cards("a", 4), Vec::new()],
        ..Charts::default()
    };
    assert_eq!(charts.app_ids().len(), 6);
}

#[test]
fn long_charts_do_not_push_out_the_others() {
    let charts = Charts {
        free: [cards("a", 200), cards("g", 200)],
        ..Charts::default()
    };
    let ids = charts.app_ids();
    let games = ids.iter().filter(|id| charts.is_in_games(id)).count();
    assert_eq!(games * 2, ids.len());
    // The library fetches 50 applications with one request.
    assert_eq!(group(&cards("a", 200)).len(), 50);
}

#[test]
fn the_charts_tell_paid_applications_and_sales() {
    let charts = Charts {
        free: [cards("a", 1), Vec::new()],
        paid: [vec![card("p", false), card("s", true)], Vec::new()],
        ..Charts::default()
    };
    let id = |name: &str| AppId::new(format!("com.example.{name}")).unwrap();
    assert!(charts.is_in_paid(&id("p")));
    assert!(!charts.is_in_paid(&id("a0")));
    assert!(!charts.is_in_games(&id("p")));
    assert_eq!(group(&charts.on_sale().unwrap()), [id("s")]);
    // Without a chart nobody knows whether there is a sale.
    assert!(Charts::default().on_sale().is_none());
    let regular = Charts {
        paid: [vec![card("p", false)], Vec::new()],
        ..Charts::default()
    };
    assert_eq!(regular.on_sale(), Some(Vec::new()));
}

#[test]
fn a_promotion_without_applications_is_no_data() {
    let mut subjects = Subjects::default();
    assert_eq!(subjects.promotion(&Promotion::PcGames), None);
    for count in [0, 2] {
        subjects
            .promotions
            .insert(Promotion::PcGames.to_string(), cards("a", count));
        let found = subjects.promotion(&Promotion::PcGames).map(<[_]>::len);
        assert_eq!(found, (count > 0).then_some(count));
    }
}

#[test]
fn applications_are_chosen_by_ratings_and_by_fields() {
    let apps = [
        details("b", 20, None),
        details("a", 10, Some("1.0")),
        details("e", 50, None),
        details("c", 30, None),
        details("d", 40, None),
    ];
    let all = |_: &AppDetails| true;
    assert_eq!(names(&most_rated(&apps, all)), "e d c b a");
    assert_eq!(names(&medium_rated(&apps, all)), "c b a e d");
    assert_eq!(names(&fullest(&apps, all)), "a b e c d");
    let small = |app: &AppDetails| app.ratings < Some(30);
    assert_eq!(names(&most_rated(&apps, small)), "b a");
}

#[test]
fn each_round_takes_the_next_subjects() {
    let all = [1, 2, 3, 4, 5];
    assert_eq!(pick(&all, 2, 0), [1, 2]);
    assert_eq!(pick(&all, 2, 1), [3, 4]);
    assert_eq!(pick(&all, 2, 2), [5, 1]);
    // There are no others.
    assert_eq!(pick(&all, 9, 0), all);
    assert_eq!(pick(&all[..1], 1, 2), [1]);
    assert_eq!(pick(&all[..0], 3, 1), all[..0]);
}

#[test]
fn applications_are_grouped_by_developer() {
    let by = |name: &str, ratings, developer: Option<&str>| {
        let mut app = details(name, ratings, None);
        app.overview.developer_id = developer.map(Into::into);
        app
    };
    let apps = [
        by("a", 10, Some("1")),
        by("b", 20, Some("2")),
        by("c", 30, Some("2")),
        by("d", 40, None),
        by("e", 50, None),
    ];
    assert_eq!(names(&siblings(&apps)), "c b");
    assert_eq!(developers(&apps, |_| true), ["2", "1"]);
    let small = |app: &AppDetails| app.ratings < Some(20);
    assert_eq!(developers(&apps, small), ["1"]);
}

#[test]
fn the_reviews_of_all_applications_take_turns() {
    let lists = vec![vec!["a1", "a2", "a3"], Vec::new(), vec!["b1"]];
    assert_eq!(mixed(lists), ["a1", "b1", "a2", "a3"]);
}
