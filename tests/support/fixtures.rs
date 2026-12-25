use serde_json::{Value, json};

pub(crate) fn set_path(root: &mut Value, path: &[usize], value: Value) {
    let mut current = root;
    for (position, index) in path.iter().copied().enumerate() {
        if !current.is_array() {
            *current = Value::Array(Vec::new());
        }
        let array = current.as_array_mut().expect("array created above");
        while array.len() <= index {
            array.push(Value::Null);
        }
        if position + 1 == path.len() {
            array[index] = value;
            return;
        }
        if array[index].is_null() {
            array[index] = Value::Array(Vec::new());
        }
        current = &mut array[index];
    }
}

/// Folds every field after the first `keep` into one trailing object, the way
/// the storefront writes sparse messages.
pub(crate) fn fold_tail(message: &Value, keep: usize) -> Value {
    let items = message.as_array().expect("message array");
    let mut folded = items[..keep].to_vec();
    let tail = items
        .iter()
        .enumerate()
        .skip(keep)
        .filter(|(_, value)| !value.is_null())
        .map(|(index, value)| ((index + 1).to_string(), value.clone()))
        .collect();
    folded.push(Value::Object(tail));
    Value::Array(folded)
}

pub(crate) fn app_root() -> Value {
    let mut root = json!([]);
    set_path(&mut root, &[0, 0], json!("Example App"));
    set_path(&mut root, &[72, 0, 1], json!("Line one<br>Line two"));
    set_path(&mut root, &[73, 0, 1], json!("Example summary"));
    set_path(&mut root, &[13, 0], json!("1,000+"));
    set_path(&mut root, &[13, 1], json!(1000));
    set_path(&mut root, &[13, 2], json!(5000));
    set_path(&mut root, &[51, 0, 0], json!("4.5"));
    set_path(&mut root, &[51, 0, 1], json!(4.5));
    set_path(
        &mut root,
        &[51, 1],
        json!([null, ["1", 1], ["2", 2], ["3", 3], ["4", 4], ["5", 5]]),
    );
    set_path(&mut root, &[51, 2, 1], json!(1234));
    set_path(&mut root, &[51, 3, 1], json!(321));
    set_path(&mut root, &[57, 0, 0, 0, 0, 1, 0, 0], json!(1_990_000));
    set_path(&mut root, &[57, 0, 0, 0, 0, 1, 0, 1], json!("USD"));
    set_path(&mut root, &[57, 0, 0, 0, 0, 1, 0, 2], json!("$1.99"));
    set_path(&mut root, &[18, 0], json!(2));
    set_path(&mut root, &[19, 0], json!("$0.99 - $9.99 per item"));
    set_path(&mut root, &[48, 0], json!("Contains ads"));
    set_path(&mut root, &[94, 0, 0, 0, 0], json!("playpass_family"));
    set_path(&mut root, &[140, 1], json!([[[36]], [[[24, "7.0"]]]]));
    let countries = json!([["DE", "Germany"], ["US", "United States"]]);
    set_path(&mut root, &[84, 4], countries);
    set_path(&mut root, &[93], json!([null, false]));
    set_path(&mut root, &[154, 0], json!([null, null, [1, true]]));
    set_path(
        &mut root,
        &[186, 0],
        json!([["Memory:", "8 GB"], [null, "Example processor "]]),
    );
    set_path(&mut root, &[140, 0, 0, 0], json!("1.0.0"));
    set_path(&mut root, &[68, 0], json!("Example Developer"));
    set_path(
        &mut root,
        &[68, 1, 4, 2],
        json!("/store/apps/developer?id=Example+Developer"),
    );
    set_path(&mut root, &[68, 2], json!("1000000000000000001"));
    set_path(&mut root, &[69, 1, 0], json!("developer@example.invalid"));
    set_path(&mut root, &[69, 0, 5, 2], json!("https://example.invalid"));
    set_path(&mut root, &[69, 2, 0], json!("Example address"));
    set_path(&mut root, &[69, 3], json!("+10000000001"));
    set_path(
        &mut root,
        &[69, 4],
        json!([
            "Example Corp",
            ["legal@example.invalid"],
            ["1 Example Way\nExample City"],
            "+10000000002"
        ]),
    );
    set_path(
        &mut root,
        &[99, 0, 5, 2],
        json!("https://example.invalid/privacy"),
    );
    set_path(&mut root, &[79, 0, 0, 0], json!("Tools"));
    set_path(&mut root, &[79, 0, 0, 2], json!("TOOLS"));
    set_path(
        &mut root,
        &[95, 0, 3, 2],
        json!("https://example.invalid/icon.png"),
    );
    set_path(
        &mut root,
        &[96, 0, 3, 2],
        json!("https://example.invalid/header.png"),
    );
    set_path(
        &mut root,
        &[78, 0],
        json!([[
            null,
            null,
            null,
            [null, null, "https://example.invalid/shot.png"]
        ]]),
    );
    set_path(
        &mut root,
        &[100, 0, 0, 3, 2],
        json!("https://example.invalid/video.mp4"),
    );
    set_path(&mut root, &[9, 0], json!("Everyone"));
    set_path(&mut root, &[10, 0], json!("January 1, 2020"));
    set_path(&mut root, &[145, 0, 1, 0], json!(1_600_000_000));
    set_path(&mut root, &[144, 1, 1], json!("Example changes"));
    set_path(&mut root, &[160, 0], data_safety_declaration());
    set_path(&mut root, &[74, 2], permission_groups());
    set_path(&mut root, &[71, 0], json!([signing_certificate()]));
    set_listing_labels(&mut root);
    root
}

/// Chart position, content rating, tags, and approval by teachers.
fn set_listing_labels(root: &mut Value) {
    let link = |path: &str| json!([null, null, null, null, [null, null, path]]);
    set_path(root, &[9, 2, 1], json!("Violence, Blood"));
    set_path(root, &[9, 3, 1], json!("Users Interact"));
    set_path(root, &[58], json!(["top free tools", [], "#12"]));
    set_path(
        root,
        &[111],
        json!([
            2,
            "6-12",
            "Ages 6-12",
            "Approved by teachers for: Ages 6-12",
            null,
            null,
            1,
            [[3, link("/example")], [4, link("/example")]]
        ]),
    );
    set_path(
        root,
        &[116],
        json!([
            ["Appropriate for", ["Ages 6-12"]],
            null,
            ["Learning", ["Numbers", "Letters"]],
            [["Content may vary", ["Made by users"]]]
        ]),
    );
    set_path(
        root,
        &[118],
        json!([
            [[[
                "Puzzle",
                link("/store/apps/category/GAME_PUZZLE"),
                "GAME_PUZZLE",
                "/m/example1"
            ]]],
            [[
                "Match 3",
                link("/store/search?q=Match+3+games&c=apps"),
                null,
                "/genome/example2"
            ]]
        ]),
    );
    set_path(root, &[168], json!([[1]]));
}

/// Digests of an invented certificate: 19 zero bytes with `ff`, and 32 times `ab`.
pub(crate) fn signing_certificate() -> Value {
    json!([
        [["AAAAAAAAAAAAAAAAAAAAAAAAAP8"]],
        [["q6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6s"]]
    ])
}

/// Known groups, the group for other permissions, and permissions without a group.
pub(crate) fn permission_groups() -> Value {
    json!([
        [[
            "Location",
            null,
            [[null, "approximate location"], [null, "precise location"]],
            ["location_on"]
        ]],
        [["Other", null, [[null, "full network access"]], ["quiz"]]],
        [[null, "receive data from Internet"]]
    ])
}

/// Every section fills one field, and the number of that field is the category.
pub(crate) fn data_safety_declaration() -> Value {
    let required = json!([null, null, null, 2, null, false]);
    let optional = json!([null, null, null, 1, null, false]);
    json!([
        true,
        [
            [
                null,
                null,
                [[[1, [[1, 5], null, null, optional]], [1, [[2], null, null, null, null, []]]]]
            ],
            [{"13": [[[2, [[4], null, null, required]]]]}]
        ],
        [
            true,
            false,
            [
                [null, null, "https://example.invalid/delete-account"],
                [null, null, ""],
                false,
                false
            ]
        ]
    ])
}

pub(crate) fn app_html_from_root(root: Value) -> String {
    let ds5 = json!([null, [null, null, root]]);
    html_data("ds:5", &ds5)
}

pub(crate) fn app_html() -> String {
    app_html_from_root(app_root())
}

/// Answers to a batch of details calls: the position of the call with either a
/// record or the status code of a rejection.
pub(crate) fn apps_rpc(answers: impl IntoIterator<Item = (usize, Result<Value, u32>)>) -> String {
    let rows = answers
        .into_iter()
        .map(|(position, answer)| {
            let tag = position.to_string();
            match answer {
                Ok(root) => {
                    let body = json!([null, [null, null, root]]).to_string();
                    json!(["wrb.fr", "Ws7gDc", body, null, null, null, tag])
                }
                Err(code) => json!(["wrb.fr", "Ws7gDc", null, null, null, [code], tag]),
            }
        })
        .collect();
    Value::Array(rows).to_string()
}

/// The answer to a details call for one application.
pub(crate) fn app_rpc() -> String {
    apps_rpc([(0, Ok(app_root()))])
}

pub(crate) fn current_search_html(token: Option<&str>) -> String {
    current_search_html_in_section(token, 0)
}

pub(crate) fn current_search_html_after_featured_section() -> String {
    current_search_html_in_section(None, 1)
}

pub(crate) fn current_search_card(app_id: &str, title: &str, description: &str) -> Value {
    let mut card = json!([]);
    set_path(&mut card, &[0, 0], json!(app_id));
    set_path(&mut card, &[3], json!(title));
    set_path(
        &mut card,
        &[1, 3, 2],
        json!("https://example.invalid/current-icon.png"),
    );
    set_path(&mut card, &[4, 0], json!("4.2"));
    set_path(&mut card, &[4, 1], json!(4.2));
    set_path(&mut card, &[8, 1, 0, 0], json!(0));
    set_path(&mut card, &[8, 1, 0, 1], json!("USD"));
    set_path(&mut card, &[13, 1], json!(description));
    set_path(&mut card, &[14], json!("Example Developer"));
    set_path(
        &mut card,
        &[2],
        json!([
            image("https://example.invalid/shot-1.png"),
            image("https://example.invalid/shot-2.png")
        ]),
    );
    set_path(&mut card, &[5], json!("Tools"));
    set_path(
        &mut card,
        &[12, 0, 0, 3, 2],
        json!("https://example.invalid/video"),
    );
    set_path(&mut card, &[15], json!("1,000+"));
    set_path(&mut card, &[29, 0], json!("$0.99 - $9.99 per item"));
    set_path(
        &mut card,
        &[22],
        image("https://example.invalid/header.png"),
    );
    set_path(&mut card, &[24, 0], json!("Everyone"));
    card
}

pub(crate) fn image(url: &str) -> Value {
    json!([null, 2, [1080, 1920], [null, null, url]])
}

pub(crate) fn current_search_hero_html(
    hero_id: &str,
    include_id_map: bool,
    card_id: &str,
    continuation_token: Option<&str>,
    tracking_token: Option<&str>,
) -> String {
    let mut details = json!([]);
    set_path(&mut details, &[0, 0], json!("Example Hero App"));
    set_path(
        &mut details,
        &[95, 0, 3, 2],
        json!("https://example.invalid/hero-icon.png"),
    );
    set_path(&mut details, &[68, 0], json!("Hero Developer"));
    set_path(
        &mut details,
        &[68, 1, 4, 2],
        json!("/store/apps/developer?id=Hero+Developer&hl=en"),
    );
    set_path(&mut details, &[68, 2], json!("1000000000000000002"));
    set_path(&mut details, &[51, 0, 0], json!("4.7"));
    set_path(&mut details, &[51, 0, 1], json!(4.7));
    set_path(&mut details, &[57, 0, 0, 0, 0, 1, 0, 0], json!(4_990_000));
    set_path(&mut details, &[57, 0, 0, 0, 0, 1, 0, 1], json!("USD"));
    set_path(&mut details, &[57, 0, 0, 0, 0, 1, 0, 2], json!("$4.99"));
    set_path(
        &mut details,
        &[72, 0, 1],
        json!("Fast &amp; simple, in full"),
    );
    set_path(&mut details, &[73, 0, 1], json!("Fast &amp; simple"));

    let mut hero = json!([]);
    set_path(&mut hero, &[16, 2], details);
    // The ID is a folded field; the details link is only the second choice.
    let mut linked_id = hero_id;
    if include_id_map {
        set_path(&mut hero, &[16, 3], json!({ "12": [[hero_id, 7]] }));
        linked_id = "com.example.link";
    }
    set_path(
        &mut hero,
        &[17, 0, 0, 4, 2],
        json!(format!("/store/apps/details?id={linked_id}")),
    );

    let card = current_search_card(card_id, "Current Search App", "Cards &amp; more<br>Line");
    let mut ds4 = json!([]);
    set_path(&mut ds4, &[0, 1, 0, 23], hero);
    set_path(&mut ds4, &[0, 1, 1, 22, 0], json!([[card]]));
    if let Some(token) = continuation_token {
        set_path(&mut ds4, &[0, 1, 1, 22, 1, 3, 1], json!(token));
    }
    if let Some(token) = tracking_token {
        set_path(&mut ds4, &[1, 0], json!(token));
    }
    html_data("ds:4", &ds4)
}

pub(crate) fn current_empty_search_with_nav_ds1_html() -> String {
    let mut ds4 = json!([]);
    set_path(
        &mut ds4,
        &[0, 1, 0, 25],
        json!([[[[null, "No results for example"], null, 1]]]),
    );
    let ds1 = json!([["Library & devices", "Payments & subscriptions"]]);
    format!(
        "<html><script>AF_initDataCallback({{key: 'ds:1', hash: 'fixture', data:{}, sideChannel: {{}}}});</script><script>AF_initDataCallback({{key: 'ds:4', hash: 'fixture', data:{}, sideChannel: {{}}}});</script></html>",
        serde_json::to_string(&ds1).expect("fixture JSON"),
        serde_json::to_string(&ds4).expect("fixture JSON"),
    )
}

pub(crate) fn current_unknown_ds4_html() -> String {
    let mut ds4 = json!([]);
    set_path(&mut ds4, &[0, 1, 0, 99], json!(["unknown"]));
    html_data("ds:4", &ds4)
}

fn current_search_html_in_section(token: Option<&str>, section: usize) -> String {
    let card = current_search_card(
        "com.example.current",
        "Current Search App",
        "Current example description",
    );
    let mut ds4 = json!([]);
    if section > 0 {
        set_path(&mut ds4, &[0, 1, 0, 23, 0], json!("featured section"));
    }
    set_path(&mut ds4, &[0, 1, section, 22, 0], json!([[card]]));
    if let Some(token) = token {
        set_path(&mut ds4, &[1, 0], json!(token));
    }
    html_data("ds:4", &ds4)
}

/// A result card the way sections list it.
pub(crate) fn search_card(app_id: &str, title: &str) -> Value {
    json!([current_search_card(app_id, title, "Example description")])
}

fn search_section(cards: Vec<Value>, token: Option<&str>) -> Value {
    let mut section = json!([]);
    set_path(&mut section, &[22, 0], Value::Array(cards));
    if let Some(token) = token {
        set_path(&mut section, &[22, 1, 3, 1], json!(token));
    }
    section
}

/// The answer of the search call.
pub(crate) fn search_rpc(cards: Vec<Value>, token: Option<&str>) -> String {
    rpc(
        "lGYRle",
        json!([[null, [search_section(cards, token)]], ["TRACKING"]]),
    )
}

/// The answer of the search call for a term without results.
pub(crate) fn empty_search_rpc() -> String {
    rpc(
        "lGYRle",
        json!([[null, null, null, [], false, ["TRACKING"]], ["TRACKING"]]),
    )
}

/// The answer of a search continuation call.
pub(crate) fn search_page_rpc(cards: Vec<Value>, token: Option<&str>) -> String {
    rpc("qnKhOb", json!([search_section(cards, token)]))
}

/// A cluster of applications with its internal name and "see all" link.
///
/// Its cards have no wrapper, unlike those of a search section.
pub(crate) fn cluster(
    name: Option<&str>,
    link: &str,
    app_ids: &[&str],
    token: Option<&str>,
) -> Value {
    let cards = app_ids
        .iter()
        .map(|app_id| current_search_card(app_id, "Example App", "Example description"))
        .collect();
    let mut section = json!([]);
    set_path(&mut section, &[21, 0], Value::Array(cards));
    set_path(&mut section, &[21, 1, 0], json!("Localized title"));
    set_path(&mut section, &[21, 1, 2, 4, 2], json!(link));
    if let Some(name) = name {
        set_path(&mut section, &[3, 1, 0, 0], json!(name));
    }
    if let Some(token) = token {
        set_path(&mut section, &[21, 1, 3, 1], json!(token));
    }
    section
}

/// A cluster of similar applications.
pub(crate) fn similar_cluster(app_ids: &[&str], token: Option<&str>) -> Value {
    let link = "/store/apps/collection/cluster?gsr=EXAMPLE";
    cluster(Some("similar_apps_APPLICATION"), link, app_ids, token)
}

/// The answer of the similar-applications call.
pub(crate) fn similar_rpc(clusters: Vec<Value>) -> String {
    rpc(
        "ag2B9c",
        json!([null, [null, clusters, null, ["TRACKING"]]]),
    )
}

/// The answer of the application-list call for a developer.
pub(crate) fn developer_apps_rpc(app_ids: &[&str], token: Option<&str>) -> String {
    rpc(
        "MRTdke",
        json!([[null, [cluster(None, "", app_ids, token)]]]),
    )
}

/// The answer of the application-list call for a developer that Google does not know.
pub(crate) fn empty_developer_apps_rpc() -> String {
    rpc(
        "MRTdke",
        json!([[null, null, null, [], false, ["TRACKING"]]]),
    )
}

/// The record of a developer with a branded page.
pub(crate) fn developer_record() -> Value {
    json!([
        [[
            null,
            null,
            null,
            null,
            null,
            [null, null, "https://example.invalid/"]
        ]],
        [image("https://example.invalid/header.png")],
        [image("https://example.invalid/icon.png")],
        null,
        ["Example Developer"],
        [null, [null, "Apps &amp; games<br>for everyone"]]
    ])
}

/// The answer of the profile call for a developer.
pub(crate) fn developer_rpc(record: &Value) -> String {
    let body = json!([null, [{ "12": [["1000000000000000001", 8]], "13": record }]]);
    rpc("Ws7gDc", body)
}

/// The answer of a continuation call for a cluster.
pub(crate) fn cluster_page_rpc(app_ids: &[&str], token: Option<&str>) -> String {
    rpc("qnKhOb", json!([cluster(None, "", app_ids, token)]))
}

/// A call that the storefront rejected with a status code.
pub(crate) fn rejected_rpc(id: &str, code: u32) -> String {
    json!([["wrb.fr", id, null, null, null, [code], "generic"]]).to_string()
}

pub(crate) fn list_rpc() -> String {
    let mut app = json!([]);
    set_path(&mut app, &[0, 0], json!("com.example.listed"));
    set_path(&mut app, &[3], json!("Listed App"));
    set_path(
        &mut app,
        &[1, 3, 2],
        json!("https://example.invalid/list-icon.png"),
    );
    set_path(&mut app, &[4, 0], json!("4.0"));
    set_path(&mut app, &[4, 1], json!(4.0));
    set_path(&mut app, &[8, 1, 0, 0], json!(0));
    set_path(&mut app, &[8, 1, 0, 1], json!("USD"));
    set_path(
        &mut app,
        &[13, 1],
        json!("Listed &amp; great<br><b>App</b>"),
    );
    set_path(&mut app, &[14], json!("Listed Developer"));
    let mut inner = json!([]);
    set_path(&mut inner, &[0, 1, 0, 28, 0], json!([[app]]));
    rpc("vyAe2", inner)
}

pub(crate) fn reviews_rpc() -> String {
    let mut review = json!([]);
    set_path(&mut review, &[0], json!("review-1"));
    set_path(&mut review, &[1, 0], json!("Example User"));
    set_path(
        &mut review,
        &[1, 1, 3, 2],
        json!("https://example.invalid/user.png"),
    );
    set_path(&mut review, &[2], json!(5));
    set_path(&mut review, &[3], json!("Example title"));
    set_path(&mut review, &[4], json!("Example review"));
    set_path(&mut review, &[5, 0], json!(1_600_000_000));
    set_path(&mut review, &[6], json!(7));
    set_path(&mut review, &[7, 0], json!("Example Developer"));
    set_path(&mut review, &[7, 1], json!("Example reply"));
    set_path(&mut review, &[7, 2, 0], json!(1_600_000_001));
    set_path(&mut review, &[10], json!("1.0.0"));
    set_path(
        &mut review,
        &[12, 0],
        json!([["vaf_example", [1]], ["vaf_example_scale", null, [4]]]),
    );
    set_path(&mut review, &[14], json!([true, false]));
    set_path(&mut review, &[16], json!(2));
    rpc("UsvDTd", json!([[review], [null, "NEXT_REVIEW_TOKEN"]]))
}

/// The answer to a call for one review or for its history, with the rows given.
pub(crate) fn review_rpc(rows: &Value) -> String {
    rpc("oCPfdb", json!([rows]))
}

/// A row of a single review, or of a history, where the ID can be missing.
pub(crate) fn review_row(score: u8, text: &str, seconds: Option<i64>) -> Value {
    let mut row = json!(["example-id", ["Example User"], score, null, text]);
    set_path(&mut row, &[5], json!([]));
    if let Some(seconds) = seconds {
        set_path(&mut row, &[5], json!([seconds, 0]));
    }
    set_path(&mut row, &[6], json!(0));
    set_path(&mut row, &[10], json!("1.0.0"));
    set_path(&mut row, &[16], json!(1));
    row
}

pub(crate) fn suggestions_rpc() -> String {
    rpc("IJ4APc", json!([[[["example app"], ["example game"]]]]))
}

pub(crate) fn rpc(id: &str, inner: Value) -> String {
    let body = serde_json::to_string(&inner).expect("fixture JSON");
    serde_json::to_string(&json!([["wrb.fr", id, body, null]])).expect("fixture envelope")
}

/// An item of the store menu that links to a page.
pub(crate) fn menu_link(path: &str, name: &str) -> Value {
    json!([6, [path, name, null, null, null, false], name])
}

/// The store menu with the category group between other groups.
pub(crate) fn categories_rpc() -> String {
    let applications = json!([
        menu_link("/store/apps/category/ART_AND_DESIGN", "Art & Design"),
        menu_link("/store/apps/category/FUTURE_CATEGORY", "Future"),
        menu_link("/store/appstores", "Other stores"),
    ]);
    let games = json!([menu_link("/store/apps/category/GAME_ACTION", "Action")]);
    let kids = json!([
        menu_link("/store/apps/category/FAMILY?age=AGE_RANGE1", "Ages up to 5"),
        menu_link("/store/apps/category/FAMILY_PRETEND", "Pretend Play"),
    ]);
    let sections = json!([
        [5, null, null, applications, "no-heading"],
        [5, ["/store/apps/category/GAME", "Games"], "Games", games],
        [5, ["/store/apps/category/FAMILY", "Kids"], "Kids", kids],
    ]);
    rpc(
        "KT5WVe",
        json!([[
            null,
            [
                [1, ["/store/apps", "Home"]],
                [2, null, "Categories", sections],
                [8, null, null, [[4, ["/settings", "Settings"], ""]]]
            ],
            true
        ]]),
    )
}

/// A row of a store page. Its cards are not wrapped, unlike those of charts.
pub(crate) fn home_row(title: &str, app_ids: &[&str]) -> Value {
    let cards = app_ids
        .iter()
        .map(|app_id| current_search_card(app_id, "Home App", "Example description"))
        .collect();
    let mut section = json!([]);
    set_path(&mut section, &[21, 0], Value::Array(cards));
    set_path(&mut section, &[21, 1, 0], json!(title));
    set_path(
        &mut section,
        &[21, 1, 2, 4, 2],
        json!("/store/apps/collection/cluster?gsr=EXAMPLE"),
    );
    section
}

/// The section of a store page that links the charts.
pub(crate) fn home_chart_block() -> Value {
    let mut section = json!([]);
    set_path(&mut section, &[27, 3], json!("Top charts"));
    section
}

/// One page of rows of a store page.
pub(crate) fn home_rpc(rpc_id: &str, sections: Vec<Value>, token: Option<&str>) -> String {
    rpc(
        rpc_id,
        json!([[null, sections, null, [null, token], false, ["TRACKING"]]]),
    )
}

/// A `robots.txt` that names one sitemap index for each given name.
pub(crate) fn robots_txt(indexes: &[&str]) -> String {
    let mut text = String::from("User-agent: *\nDisallow: /_\nAllow: /store/\n\n");
    for name in indexes {
        text.push_str("Sitemap: https://play.google.com/sitemaps/");
        text.push_str(name);
        text.push('\n');
    }
    text
}

/// A sitemap index that lists the given addresses.
pub(crate) fn sitemap_index_xml(urls: &[&str]) -> String {
    let items = urls
        .iter()
        .map(|url| format!("<sitemap><loc>{url}</loc></sitemap>"))
        .collect::<Vec<_>>()
        .concat();
    format!(
        "<?xml version='1.0' encoding='UTF-8'?><sitemapindex xmlns='http://www.sitemaps.org/schemas/sitemap/0.9'>{items}</sitemapindex>"
    )
}

/// A sitemap file that lists the given pages, each with language links.
pub(crate) fn sitemap_xml(urls: &[&str]) -> String {
    let items = urls
        .iter()
        .map(|url| {
            format!(
                "<url><loc>{url}</loc><xhtml:link rel='alternate' hreflang='en-us' href='{url}'/><xhtml:link rel='alternate' hreflang='de-de' href='{url}'/></url>"
            )
        })
        .collect::<Vec<_>>()
        .concat();
    format!(
        "<?xml version='1.0' encoding='UTF-8'?><urlset xmlns='http://www.sitemaps.org/schemas/sitemap/0.9' xmlns:xhtml='http://www.w3.org/1999/xhtml'>{items}</urlset>"
    )
}

/// Decodes the calls of a batchexecute request into `(rpc id, arguments)`.
pub(crate) fn rpc_calls(request: &crate::transport::HttpRequest) -> Vec<(String, Value)> {
    let form = request.form.as_ref().expect("RPC form");
    let envelope: Value = serde_json::from_str(&form[0].1).expect("RPC envelope");
    envelope[0]
        .as_array()
        .expect("RPC rows")
        .iter()
        .map(|row| {
            let arguments = row[1].as_str().expect("RPC arguments");
            (
                row[0].as_str().expect("RPC id").to_owned(),
                serde_json::from_str(arguments).expect("RPC argument JSON"),
            )
        })
        .collect()
}

pub(crate) fn html_data(key: &str, value: &Value) -> String {
    format!(
        "<html><script>AF_initDataCallback({{key: '{key}', hash: 'fixture', data:{}, sideChannel: {{}}}});</script></html>",
        serde_json::to_string(value).expect("fixture JSON")
    )
}

/// A section with an application list in the plain layout, whose cards have no wrapper.
fn plain_section(cards: Vec<Value>, token: Option<&str>) -> Value {
    let cards = cards.into_iter().map(|mut card| card[0].take()).collect();
    let mut section = json!([]);
    set_path(&mut section, &[21, 0], Value::Array(cards));
    if let Some(token) = token {
        set_path(&mut section, &[21, 1, 3, 1], json!(token));
    }
    section
}

/// The first page of a promotion in the plain layout.
pub(crate) fn promotion_rpc(cards: Vec<Value>, token: Option<&str>) -> String {
    rpc(
        "WY8VIe",
        json!([null, [null, [plain_section(cards, token)]]]),
    )
}

/// The first page of a promotion in the layout with screenshots.
pub(crate) fn screenshot_promotion_rpc(cards: Vec<Value>, token: Option<&str>) -> String {
    rpc(
        "WY8VIe",
        json!([null, [null, [search_section(cards, token)]]]),
    )
}

/// The answer for a promotion that Google does not know.
pub(crate) fn empty_promotion_rpc() -> String {
    rpc(
        "WY8VIe",
        json!([null, [null, null, null, [], false, ["TRACKING"]]]),
    )
}

/// A continuation page of a promotion in the plain layout.
pub(crate) fn promotion_page_rpc(cards: Vec<Value>, token: Option<&str>) -> String {
    rpc("qnKhOb", json!([plain_section(cards, token)]))
}

/// The answer of a call for a row of an application page, such as its events.
fn app_row_rpc(id: &str, entries: Vec<Value>) -> String {
    rpc(
        id,
        json!([null, [null, [[{"4": ["TRACKING"], "53": [entries, "Row"]}]]]]),
    )
}

/// The answer of a call for a row of an application page that is not there.
pub(crate) fn empty_app_row_rpc(id: &str) -> String {
    rpc(
        id,
        json!([null, [null, null, null, [], false, ["TRACKING"]]]),
    )
}

/// The event list of an application, with a link to each event.
pub(crate) fn event_list_rpc(event_ids: &[&str]) -> String {
    let entries = event_ids
        .iter()
        .map(|id| {
            let mut entry = json!([]);
            set_path(&mut entry, &[2, 1], json!("Example event"));
            let link = format!("/store/apps/eventdetails/{id}");
            set_path(&mut entry, &[7, 4, 2], json!(link));
            entry
        })
        .collect();
    app_row_rpc("ZittHe", entries)
}

/// The details of an event. `kind` is the field that tells its kind.
pub(crate) fn event(event_id: &str, title: &str, kind: Value) -> Value {
    let mut event = json!([]);
    set_path(&mut event, &[0, 0], json!(event_id));
    set_path(&mut event, &[1, 0], json!(title));
    set_path(&mut event, &[1, 1], json!("Example <3 description"));
    set_path(&mut event, &[2, 1, 0, 0, 0], json!(1_600_000_000));
    set_path(&mut event, &[2, 1, 0, 1, 0], json!(1_600_003_600));
    set_path(&mut event, &[3], json!(["Example kind", kind]));
    set_path(
        &mut event,
        &[4, 0],
        image("https://example.invalid/event.png"),
    );
    json!([[null, [[{"36": [null, null, null, null, event]}]]]])
}

/// The answer for an event that does not exist.
pub(crate) fn missing_event() -> Value {
    let mut page = json!([]);
    set_path(
        &mut page,
        &[1, 4, 2],
        json!("/store/apps/eventdetails/notfound"),
    );
    page
}

/// Answers to a batch of event calls, in order: a payload or a status code.
pub(crate) fn events_rpc(answers: impl IntoIterator<Item = Result<Value, u32>>) -> String {
    let rows = answers
        .into_iter()
        .enumerate()
        .map(|(position, answer)| {
            let tag = position.to_string();
            match answer {
                Ok(data) => {
                    json!(["wrb.fr", "QegzEc", data.to_string(), null, null, null, tag])
                }
                Err(code) => json!(["wrb.fr", "QegzEc", null, null, null, [code], tag]),
            }
        })
        .collect();
    Value::Array(rows).to_string()
}

/// One entry of the story list.
pub(crate) fn story(id: &str) -> Value {
    let mut story = json!([]);
    set_path(&mut story, &[2, 1], json!("Example &amp; title"));
    set_path(&mut story, &[3, 1], json!("Example subtitle"));
    set_path(&mut story, &[4], image("https://example.invalid/story.png"));
    set_path(&mut story, &[6], json!("Example label"));
    let link = format!("/store/apps/editorial?id={id}");
    set_path(&mut story, &[7, 4, 2], json!(link));
    story
}

/// The stories that feature an application.
pub(crate) fn stories_rpc(stories: Vec<Value>) -> String {
    app_row_rpc("yowZ5", stories)
}
