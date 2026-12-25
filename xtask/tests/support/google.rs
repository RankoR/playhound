//! A Google Play without a network, for the offline tests of the live check.
//!
//! It answers every request of the check with generic records. A test can change
//! single records and replace single answers.

use std::sync::atomic::{AtomicUsize, Ordering};

use playhound::{Category, Client, Result as StoreResult};
use playhound_xtask::live::rules::CATEGORIES;
use serde_json::{Value, json};

const URL: &str = "https://example.invalid/x";
/// Device types with ratings of their own, as numbers of a details call.
const RATED_DEVICES: [u64; 3] = [6, 4, 1];

/// Status and body, or an error of the connection. `None` never comes.
pub type Answer = Option<StoreResult<(u16, String)>>;

/// What a record is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind<'a> {
    /// Details from the call.
    Details,
    /// Details from the page of an application.
    Page,
    /// The card of this application in any list.
    Card(&'a str),
    /// A review, in a list or alone.
    Review,
    /// A review in a list for a keyword.
    FoundReview,
    /// A version in the history of a review.
    Version,
    /// Details for one device type.
    Device,
}

/// A store with the faults that a test wants.
pub struct Google<C, R> {
    /// Changes a record before it is sent.
    pub change: C,
    /// Returns another answer to a request, or `None` for the usual one. Gets the
    /// number of the request, which starts at 1, and its name: the path of a page
    /// or the ID of a call with its arguments.
    pub replace: R,
}

impl<C, R> Google<C, R>
where
    C: Fn(Kind<'_>, &mut Value) + Send + Sync + 'static,
    R: Fn(usize, &str) -> Option<Answer> + Send + Sync + 'static,
{
    /// Returns a client that asks this store.
    pub fn client(self) -> Client {
        let count = AtomicUsize::new(0);
        Client::with_answers(move |path, query, form| {
            let number = count.fetch_add(1, Ordering::Relaxed) + 1;
            let parameter = |name: &str| {
                let found = query.iter().find(|(known, _)| known == name);
                found.map_or("", |(_, value)| value.as_str())
            };
            let calls = form.map(parsed);
            let name = calls.as_ref().map_or_else(
                || path.to_owned(),
                |calls| format!("{} {}", text(&calls[0][0][0]), text(&calls[0][0][1])),
            );
            if let Some(answer) = (self.replace)(number, &name) {
                return answer;
            }
            Some(Ok(calls.map_or_else(
                || self.page(path, parameter("id")),
                |calls| (200, self.answers(&calls, parameter("gl"))),
            )))
        })
    }

    fn page(&self, path: &str, app_id: &str) -> (u16, String) {
        let body = match path {
            "/store/apps/details" if app_id.contains("missing") => return (404, String::new()),
            "/store/apps/details" => {
                let mut record = details(app_id);
                (self.change)(Kind::Page, &mut record);
                html("ds:5", &at(&[1, 2], record))
            }
            "/store/search" => {
                let results = section(22, &wrapped(self.cards("free", 0..20)), None);
                html("ds:4", &at(&[0, 1], json!([results])))
            }
            "/robots.txt" => "Sitemap: https://play.google.com/sitemaps/index.xml\n".into(),
            "/sitemaps/index.xml" => concat!(
                "<sitemapindex><sitemap><loc>https://play.google.com/sitemaps/a.xml.gz",
                "</loc></sitemap></sitemapindex>"
            )
            .into(),
            "/sitemaps/a.xml.gz" => concat!(
                "<urlset><url><loc>https://play.google.com/store/apps/details",
                "?id=com.example.app</loc></url></urlset>"
            )
            .into(),
            _ => panic!("no page at {path}"),
        };
        (200, body)
    }

    /// Answers all calls of one request.
    fn answers(&self, calls: &Value, country: &str) -> String {
        let answers = calls[0].as_array().unwrap().iter().map(|call| {
            let (id, arguments, tag) = (text(&call[0]), parsed(text(&call[1])), text(&call[3]));
            match self.answer(id, &arguments, country) {
                Some(data) => json!(["wrb.fr", id, data.to_string(), null, null, null, tag]),
                None => json!(["wrb.fr", id, null, null, null, [5], tag]),
            }
        });
        Value::from_iter(answers).to_string()
    }

    /// Returns `None` for an application that does not exist.
    fn answer(&self, id: &str, arguments: &Value, country: &str) -> Option<Value> {
        Some(match id {
            // Details of an application, an event, or a device type.
            "Ws7gDc" => return self.item(&arguments[5]),
            // A chart.
            "vyAe2" => {
                let chart = &arguments[0][2];
                let group = match (text(&chart[1]), text(&chart[2])) {
                    _ if country == "jp" => "foreign",
                    (_, "FAMILY") => "kids",
                    ("topselling_free", "APPLICATION") => "free",
                    ("topselling_free", "GAME") => "gamefree",
                    ("topselling_paid", "APPLICATION") => "paid",
                    ("topselling_paid", "GAME") => "gamepaid",
                    ("topgrossing", "APPLICATION") => "gross",
                    ("topgrossing", "GAME") => "gamegross",
                    _ => "other",
                };
                at(&[0, 1, 0, 28, 0], json!(wrapped(self.cards(group, 0..50))))
            }
            // A promotion.
            "WY8VIe" => {
                let name = text(&arguments[0][2][0][0]);
                let groups = [("pre_reg", "gamesoon"), ("watch_faces", "face")];
                let group = groups.iter().find(|(part, _)| name.contains(part));
                let group = group.map_or("promoted", |(_, group)| group);
                let page = section(21, &self.cards(group, 0..20), Some(group));
                at(&[1, 1, 0], page)
            }
            // The next page of a list.
            "qnKhOb" => {
                let page = match text(&arguments[0][3]) {
                    "search" => section(22, &wrapped(self.cards("free", 50..150)), None),
                    group => section(21, &self.cards(group, 50..120), None),
                };
                at(&[0], page)
            }
            // A search.
            "lGYRle" => {
                let is_for_paid = arguments[0][7][1] == 2;
                let group = if is_for_paid { "paid" } else { "free" };
                let page = section(22, &wrapped(self.cards(group, 0..50)), Some("search"));
                at(&[0, 1], json!([page]))
            }
            "IJ4APc" => json!([[[["music"]]]]),
            // Reviews.
            "UsvDTd" => self.reviews(&arguments[2], text(&arguments[3][0])),
            // A single review or its history.
            "oCPfdb" => {
                let id = text(&arguments[3]);
                let is_history = arguments[1][0] == 4;
                let (kind, count) = if is_history {
                    (Kind::Version, 2)
                } else {
                    (Kind::Review, 1)
                };
                json!([vec![self.review(kind, id); count]])
            }
            // Similar applications and others of the developer.
            "ag2B9c" => {
                let mut similar = section(21, &self.cards("similar", 0..50), Some("similar"));
                put(&mut similar, &[3, 1, 0, 0], json!("similar_apps_x"));
                let mut same = section(21, &self.cards("same", 0..5), None);
                put(&mut same, &[3, 1, 0, 0], json!("more_by_x"));
                at(&[1, 1], json!([similar, same]))
            }
            "MRTdke" => at(
                &[0, 1],
                json!([section(21, &self.cards("same", 0..8), None)]),
            ),
            "KT5WVe" => menu(),
            // Rows of the store, for phones and for others.
            "w3QCWb" | "di6f4" => {
                let mut row = section(21, &self.cards("row", 0..5), None);
                put(&mut row, &[21, 1, 0], json!("Example Row"));
                let more = json!("/store/apps/collection/x");
                put(&mut row, &[21, 1, 2, 4, 2], more);
                at(&[0, 1], json!(vec![row; 12]))
            }
            // IDs of events, then an event.
            "ZittHe" => {
                let link = at(&[7, 4, 2], json!("/store/apps/eventdetails/1"));
                at(&[1, 1, 0, 52, 0], json!([link]))
            }
            "yowZ5" => at(&[1, 1, 0, 52, 0], json!([story()])),
            "QegzEc" => at(&[0, 1, 0, 35, 4], event()),
            _ => panic!("no answer to the call {id}"),
        })
    }

    fn item(&self, item: &Value) -> Option<Value> {
        let id = text(&item[0][0]);
        if id.contains("missing") {
            return None;
        }
        // The profile of a developer.
        if item[0][1] == 8 {
            let site = at(&[5, 2], json!(URL));
            let texts = json!(["Example Developer"]);
            let about = json!([null, [null, "Example"]]);
            let profile = json!([[site], [image()], [image()], null, texts, about]);
            return Some(at(&[1, 12], profile));
        }
        let (kind, mut record) = if item[1].is_array() {
            let number = item[1][0][5][1].as_u64().unwrap();
            (Kind::Device, device(number))
        } else {
            (Kind::Details, details(id))
        };
        (self.change)(kind, &mut record);
        Some(at(&[1, 2], record))
    }

    fn cards(&self, group: &str, numbers: std::ops::Range<usize>) -> Vec<Value> {
        let card = |number| {
            let app_id = format!("com.example.{group}{number}");
            let mut card = card(&app_id);
            (self.change)(Kind::Card(&app_id), &mut card);
            card
        };
        numbers.map(card).collect()
    }

    fn reviews(&self, query: &Value, app_id: &str) -> Value {
        let filter = &query[4];
        let start = if query[2][2].is_string() { 100 } else { 0 };
        let kind = if filter[9].is_string() {
            Kind::FoundReview
        } else {
            Kind::Review
        };
        let ids = (start..start + 100).map(|number| format!("{app_id}|{number}"));
        let rows = ids.map(|id| self.review(kind, &id));
        let rows = rows.filter(|row| filter[1].is_null() || row[2] == filter[1]);
        json!([rows.collect::<Vec<_>>(), [null, "next"]])
    }

    fn review(&self, kind: Kind<'_>, id: &str) -> Value {
        let is_found = kind == Kind::FoundReview;
        let mut review = json!([
            id,
            ["Example User", image()],
            number(id.split('|').next_back().unwrap()) % 5 + 1,
            null,
            if is_found { "<b>Good</b> app" } else { "Text" },
            [1_700_000_000],
            5,
            ["Example Developer", "Thanks", [1_700_000_100]],
            null,
            null,
            "1.0"
        ]);
        put(
            &mut review,
            &[12, 0],
            json!([["q1", [1]], ["q2", null, [4]]]),
        );
        put(&mut review, &[14, 0], json!(true));
        put(&mut review, &[16], json!(1));
        (self.change)(kind, &mut review);
        review
    }
}

/// Puts a value at a path and makes the lists on the way.
pub fn put(record: &mut Value, path: &[usize], value: Value) {
    let Some((index, rest)) = path.split_first() else {
        *record = value;
        return;
    };
    if !record.is_array() {
        *record = json!([]);
    }
    let items = record.as_array_mut().unwrap();
    if items.len() <= *index {
        items.resize(index + 1, Value::Null);
    }
    put(&mut items[*index], rest, value);
}

fn at(path: &[usize], value: Value) -> Value {
    let mut record = Value::Null;
    put(&mut record, path, value);
    record
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn number(text: &str) -> usize {
    let digits = text.trim_start_matches(|c: char| !c.is_ascii_digit());
    digits.parse().unwrap_or_default()
}

fn html(key: &str, data: &Value) -> String {
    format!(
        "<script>AF_initDataCallback({{key: '{key}', hash: '1', data:{data}, \
         sideChannel: {{}}}});</script>"
    )
}

fn image() -> Value {
    json!([null, null, null, [null, null, URL]])
}

/// Another image, because the library removes a header image from the screenshots.
fn header() -> Value {
    json!([null, null, null, [null, null, format!("{URL}/header")]])
}

fn wrapped(cards: Vec<Value>) -> Vec<Value> {
    cards.into_iter().map(|card| json!([card])).collect()
}

fn section(field: usize, cards: &[Value], token: Option<&str>) -> Value {
    let mut section = at(&[field, 0], json!(cards));
    if let Some(token) = token {
        put(&mut section, &[field, 1, 3, 1], json!(token));
    }
    section
}

/// The price of an application. A few paid ones are on sale.
fn offer(app_id: &str) -> Value {
    if !app_id.contains("paid") {
        return at(&[1, 0], json!([0, "USD", ""]));
    }
    let mut offer = at(&[1, 0], json!([990_000, "USD", "$0.99"]));
    if number(app_id) < 5 {
        put(&mut offer, &[1, 1], json!([1_990_000, "USD", "$1.99"]));
        put(&mut offer, &[1, 3, 0], json!(50));
        put(&mut offer, &[14, 0, 0], json!(1_800_000_000));
    }
    offer
}

fn card(app_id: &str) -> Value {
    record([
        (&[0, 0], json!(app_id)),
        (&[1], image()),
        (&[2], json!([image()])),
        (&[3], json!("Example App")),
        (&[4], json!(["4.5", 4.5])),
        (&[5], json!("Tools")),
        (&[8], offer(app_id)),
        (&[12, 0, 0], image()),
        (&[13, 1], json!("Description")),
        (&[14], json!("Example Developer")),
        (&[15], json!("1,000+")),
        (&[22], header()),
        (&[24, 0], json!("Everyone")),
        (&[29, 0], json!("$0.99 - $9.99 per item")),
        (&[33], json!([1])),
    ])
}

/// Makes a record from its paths and values.
fn record<const N: usize>(fields: [(&[usize], Value); N]) -> Value {
    let mut record = json!([]);
    for (path, value) in fields {
        put(&mut record, path, value);
    }
    record
}

fn put_rating(record: &mut Value, count: usize) {
    put(record, &[51, 0], json!(["4.5", 4.5]));
    let stars = json!([null, [null, 1], [null, 2], [null, 3], [null, 4], [null, 5]]);
    put(record, &[51, 1], stars);
    put(record, &[51, 2, 1], json!(count));
    put(record, &[51, 3, 1], json!(500));
}

fn device(device: u64) -> Value {
    let widgets = json!([[3, null, [null, "Widgets"]]]);
    let mut record = record([(&[78, 0], json!([image()])), (&[181, 0], widgets)]);
    // The others get the ratings of phones and a mark.
    let is_rated = RATED_DEVICES.contains(&device);
    let rated = if is_rated { device } else { 6 };
    put_rating(&mut record, 1000 + usize::try_from(rated).unwrap());
    if !is_rated {
        put(&mut record, &[51, 5, 2], json!([6]));
    }
    record
}

#[allow(clippy::too_many_lines, reason = "it is one table")]
fn details(app_id: &str) -> Value {
    let is_game = app_id.contains("game");
    let (genre, genre_id) = if is_game {
        ("Word", "GAME_WORD")
    } else {
        ("Tools", "TOOLS")
    };
    let developer = 1000 + number(app_id) % 12;
    let status = if app_id.contains("soon") { 1 } else { 2 };
    let declared = json!([1, [[1, 2], null, null, [null, null, null, 1], null, [1]]]);
    let declared = at(&[2], json!([[declared]]));
    let permissions = json!([
        [["Location", null, [[null, "precise location"]], ["location"]]],
        [["Other", null, [[null, "other"]], ["other"]]],
        [[null, "without a group"]]
    ]);
    let legal_address = json!(["Example Street 2"]);
    let link = at(&[4, 2], json!("/store/apps/category/GAME_WORD"));
    let mut details = record([
        (&[0, 0], json!(format!("Example App {app_id}"))),
        (
            &[9],
            json!([
                "Everyone",
                null,
                [null, "Violence"],
                [null, "Users Interact"]
            ]),
        ),
        (&[10, 0], json!("Jan 1, 2020")),
        (&[13], json!(["1,000+", 1000, 1500])),
        (&[18], json!([status])),
        (&[19, 0], json!("$0.99 - $9.99 per item")),
        (&[48], json!([1])),
        (&[57, 0, 0, 0, 0], offer(app_id)),
        (&[58], json!(["top free", null, "#2"])),
        (&[68, 0], json!("Example Developer")),
        (
            &[68, 1, 4, 2],
            json!(format!("/store/apps/dev?id={developer}")),
        ),
        (&[68, 2], json!(developer.to_string())),
        (&[69, 0, 5, 2], json!(URL)),
        (&[69, 1, 0], json!("a@example.invalid")),
        (&[69, 2, 0], json!("Example Street 1")),
        (&[69, 3], json!("+1 1")),
        (
            &[69, 4],
            json!(["Example", ["a@example.invalid"], legal_address, "+1 2"]),
        ),
        (
            &[71, 0],
            json!([[
                [["AAAAAAAAAAAAAAAAAAAAAAAAAAA"]],
                [["AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"]]
            ]]),
        ),
        (&[72, 0, 1], json!("Description")),
        (&[73, 0, 1], json!("Summary")),
        (&[74, 2], permissions),
        (&[78, 0], json!([image()])),
        (&[79, 0, 0], json!([genre, null, genre_id])),
        (&[84, 4], json!([["US"], ["DE"]])),
        (&[93], json!([null, app_id.contains("face")])),
        (&[94], json!([1])),
        (&[95, 0], image()),
        (&[96, 0], header()),
        (&[99, 0, 5, 2], json!(URL)),
        (&[100, 0, 0], image()),
        (
            &[111],
            json!([1, null, "Ages 6-8", null, null, null, null, [[3]]]),
        ),
        (&[116], json!([["Ages", []], [["Fun", ["good"]]]])),
        (
            &[118],
            json!([[
                "Word",
                [null, null, null, null, link[4]],
                "GAME_WORD",
                "/m/1"
            ]]),
        ),
        (&[140, 0, 0, 0], json!("1.0")),
        (&[140, 1, 0, 0, 0], json!(35)),
        (&[140, 1, 1, 0, 0], json!([24, "7.0"])),
        (&[144, 1, 1], json!("Fixes")),
        (&[145, 0, 1, 0], json!(1_700_000_000)),
        (&[154, 0], json!([null, null, 1])),
        (
            &[160, 0],
            json!([true, [declared], [true, true, [[null, null, URL]]]]),
        ),
        (&[186, 0], json!([["OS:", "Windows"]])),
    ]);
    put_rating(&mut details, 100_000 - number(app_id));
    if app_id.contains("foreign") {
        let translated = json!([[[null, "Translated"]], "Japanese", "English"]);
        put(&mut details, &[12], translated);
    }
    details
}

fn menu() -> Value {
    let link = |id: &str| json!([null, [format!("/store/apps/category/{id}"), "Name"]]);
    let links = |is_game: bool| {
        let ids = CATEGORIES.iter().map(Category::as_str);
        let ids = ids.filter(|id| !["GAME", "FAMILY"].contains(id));
        let ids = ids.filter(|id| id.starts_with("GAME_") == is_game);
        ids.map(&link).collect::<Vec<_>>()
    };
    let mut games = link("GAME");
    put(&mut games, &[3], json!(links(true)));
    let apps = at(&[3], json!(links(false)));
    at(
        &[0, 1],
        json!([[2, null, null, [games, link("FAMILY"), apps]]]),
    )
}

fn event() -> Value {
    let times = json!([[1_800_000_000], [1_800_000_100]]);
    json!([
        null,
        ["Title", "Description"],
        [null, [times]],
        ["Event", [1]],
        [image()]
    ])
}

fn story() -> Value {
    record([
        (&[2, 1], json!("Title")),
        (&[3, 1], json!("Subtitle")),
        (&[4], image()),
        (&[6], json!("Label")),
        (&[7, 4, 2], json!("/store/apps/editorial?id=1")),
    ])
}
