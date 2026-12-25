use reqwest::Method;
use serde_json::{Value, json};

use super::home_rpc_id;
use crate::{
    AgeRange, AppId, DeviceType, HomeQuery, ListQuery, Locale, PageToken, PriceFilter, ReviewQuery,
    ReviewSentiment, SearchQuery, SuggestionQuery, transport::HttpRequest,
};

const RPC_PATH: &str = "/_/PlayStoreUi/data/batchexecute";

fn locale_query(locale: &Locale) -> Vec<(String, String)> {
    vec![
        ("hl".into(), locale.language.as_str().into()),
        ("gl".into(), locale.country.as_str().into()),
    ]
}

/// Numbers of the record fields that [`super::app`] reads. An unknown number
/// makes the storefront refuse the whole call.
const APP_FIELDS: &[u16] = &[
    1, 10, 11, 13, 14, 19, 20, 49, 52, 58, 59, 69, 70, 72, 73, 74, 75, 79, 80, 85, 94, 95, 96, 97,
    100, 101, 112, 117, 119, 141, 145, 146, 155, 161, 169, 187,
];

pub(crate) fn apps_request(app_ids: &[AppId], locale: &Locale) -> HttpRequest {
    let options = app_options();
    // An item is an ID with its type; 7 is an Android application.
    let calls = app_ids
        .iter()
        .map(|app_id| {
            json!([
                null,
                null,
                [APP_FIELDS],
                options,
                null,
                [[app_id.as_str(), 7]]
            ])
        })
        .collect::<Vec<_>>();
    rpc_batch_request("Ws7gDc", &calls, locale)
}

/// Options of a details call. Without the one at index 22, Google Play rejects the whole call for
/// field 145, the recent changes. Without the one at index 7, it leaves out field 75, the
/// permissions, and reports no error.
pub(super) fn app_options() -> Value {
    let mut options = vec![Value::Null; 23];
    options[7] = json!([null, 2]);
    options[22] = json!([1]);
    json!([options])
}

pub(crate) fn app_html_request(app_id: &AppId, locale: &Locale) -> HttpRequest {
    let mut query = locale_query(locale);
    query.push(("id".into(), app_id.to_string()));
    HttpRequest {
        method: Method::GET,
        path: "/store/apps/details".into(),
        query,
        form: None,
    }
}

const fn price_wire_value(price: PriceFilter) -> u8 {
    match price {
        PriceFilter::All => 0,
        PriceFilter::Free => 1,
        PriceFilter::Paid => 2,
    }
}

/// Paging and content of one search page: 50 results, the storefront maximum,
/// and 12, the component with the result cards.
fn search_page_spec() -> Value {
    json!([[8, [50, 50]], null, null, [12]])
}

pub(crate) fn search_request(query: &SearchQuery, locale: &Locale) -> HttpRequest {
    // In order: page, term, applications only, no child filter, complete result
    // list with the price filter, spelling correction. The outer `[1]` selects
    // the current card format, which carries a price on every page.
    let inner = json!([
        [
            [],
            search_page_spec(),
            [query.term],
            4,
            [null, 1],
            null,
            null,
            [2, price_wire_value(query.price)],
            [1]
        ],
        [1]
    ]);
    rpc_request("lGYRle", &inner, locale, Vec::new())
}

pub(crate) fn search_html_request(query_value: &SearchQuery, locale: &Locale) -> HttpRequest {
    let mut query = locale_query(locale);
    query.extend([
        ("q".into(), query_value.term.clone()),
        ("c".into(), "apps".into()),
        (
            "price".into(),
            price_wire_value(query_value.price).to_string(),
        ),
    ]);
    HttpRequest {
        method: Method::GET,
        path: "/store/search".into(),
        query,
        form: None,
    }
}

pub(crate) fn search_page_request(token: &str, locale: &Locale) -> HttpRequest {
    let inner = json!([[null, search_page_spec(), null, token], [1]]);
    rpc_request("qnKhOb", &inner, locale, Vec::new())
}

/// Paging and content of a cluster of applications: 50 results on the first
/// page, which is the most Google accepts, and 100 on the next ones. The components
/// hold similar applications (1) and applications of a developer (8).
fn cluster_page_spec() -> Value {
    json!([[3, [50, 100]], null, null, [1, 8]])
}

pub(crate) fn similar_request(app_id: &AppId, locale: &Locale) -> HttpRequest {
    // The outer `[1]` selects the current card format, as in a search.
    let inner = json!([[null, [app_id.as_str(), 7], null, cluster_page_spec()], [1]]);
    rpc_request("ag2B9c", &inner, locale, Vec::new())
}

pub(crate) fn developer_apps_request(developer_id: &str, locale: &Locale) -> HttpRequest {
    // An item is an ID with its type; 8 is a developer.
    let inner = json!([
        null,
        null,
        [null, cluster_page_spec(), null, [developer_id, 8]],
        null,
        [1]
    ]);
    rpc_request("MRTdke", &inner, locale, Vec::new())
}

/// Numbers of the record fields that [`super::developer`] reads.
const DEVELOPER_FIELDS: [u16; 5] = [1, 2, 3, 5, 6];

pub(crate) fn developer_request(developer_id: &str, locale: &Locale) -> HttpRequest {
    let inner = json!([
        null,
        null,
        [DEVELOPER_FIELDS],
        null,
        null,
        [[developer_id, 8]]
    ]);
    rpc_request("Ws7gDc", &inner, locale, Vec::new())
}

pub(crate) fn cluster_page_request(token: &str, locale: &Locale) -> HttpRequest {
    let inner = json!([[null, cluster_page_spec(), null, token], [1]]);
    rpc_request("qnKhOb", &inner, locale, Vec::new())
}

pub(crate) fn list_request(request: &ListQuery, locale: &Locale) -> HttpRequest {
    let mut chart = vec![
        json!(2),
        json!(request.collection.as_str()),
        json!(request.category.as_str()),
    ];
    chart.extend(request.age.map(|age| json!(age.wire_value())));
    // 113 is the chart-list component; without it the answer is empty.
    let inner = json!([[null, [[8, [20, request.limit]], null, null, [113]], chart]]);
    rpc_request("vyAe2", &inner, locale, Vec::new())
}

pub(crate) fn review_request(
    request: &ReviewQuery,
    app_id: &AppId,
    locale: &Locale,
) -> HttpRequest {
    let inner = json!([
        null,
        null,
        [
            2,
            request.sort.wire_value(),
            [
                request.page_size,
                null,
                request.page_token.as_ref().map(crate::PageToken::expose)
            ],
            null,
            review_filters(request)
        ],
        [app_id.as_str(), 7]
    ]);
    rpc_request("UsvDTd", &inner, locale, Vec::new())
}

/// Asks for one review by its ID, whatever its language is.
pub(crate) fn single_review_request(
    app_id: &AppId,
    review_id: &str,
    locale: &Locale,
) -> HttpRequest {
    let inner = json!([null, [2, null, [1]], [app_id.as_str(), 7], review_id]);
    rpc_request("oCPfdb", &inner, locale, Vec::new())
}

/// Asks for all versions of one review. Google needs the page size, 20, but
/// sends longer histories in one answer too.
pub(crate) fn review_history_request(
    app_id: &AppId,
    review_id: &str,
    locale: &Locale,
) -> HttpRequest {
    let inner = json!([null, [4, null, [20]], [app_id.as_str(), 7], review_id]);
    rpc_request("oCPfdb", &inner, locale, Vec::new())
}

/// Builds the filter message. A continuation needs it too: the page token holds
/// only the order and the position.
fn review_filters(request: &ReviewQuery) -> Value {
    json!([
        null,
        request.score,
        request.device_codename,
        request.app_version_code,
        null,
        null,
        request.sentiment.map(|sentiment| match sentiment {
            ReviewSentiment::Positive => 1,
            ReviewSentiment::Critical => 2,
        }),
        null,
        request.device_type.map(device_filter_value),
        request.keyword
    ])
}

/// Number of a device type in the review filter. Review rows and the details
/// call number the same types differently.
const fn device_filter_value(device_type: DeviceType) -> u8 {
    match device_type {
        DeviceType::Phone => 2,
        DeviceType::Tablet => 3,
        DeviceType::Watch => 4,
        DeviceType::Chromebook => 5,
        DeviceType::Tv => 6,
        DeviceType::Car => 7,
        DeviceType::Pc => 8,
        DeviceType::Xr => 9,
    }
}

pub(crate) fn suggestion_request(request: &SuggestionQuery, locale: &Locale) -> HttpRequest {
    let inner = json!([[null, [request.term], [10], [2], 4]]);
    rpc_request(
        "IJ4APc",
        &inner,
        locale,
        vec![
            ("bl".into(), "boq_playuiserver_20190903.08_p0".into()),
            ("authuser".into(), "0".into()),
            ("soc-app".into(), "121".into()),
            ("soc-platform".into(), "1".into()),
            ("soc-device".into(), "1".into()),
            ("rt".into(), "c".into()),
        ],
    )
}

/// Requests a file for crawlers. These files are the same for every locale.
pub(crate) fn sitemap_request(path: &str) -> HttpRequest {
    HttpRequest {
        method: Method::GET,
        path: path.into(),
        query: Vec::new(),
        form: None,
    }
}

pub(crate) fn categories_request(locale: &Locale) -> HttpRequest {
    rpc_request("KT5WVe", &json!([]), locale, Vec::new())
}

/// Number of a device type in the home call for devices, or `None` for a phone,
/// which has a call of its own.
const fn home_device_value(device: DeviceType) -> Option<u8> {
    match device {
        DeviceType::Phone => None,
        DeviceType::Tv => Some(1),
        DeviceType::Watch => Some(2),
        DeviceType::Car => Some(3),
        DeviceType::Tablet => Some(4),
        DeviceType::Chromebook => Some(5),
        DeviceType::Xr => Some(8),
        DeviceType::Pc => Some(9),
    }
}

pub(crate) fn home_request(
    request: &HomeQuery,
    token: Option<&PageToken>,
    locale: &Locale,
) -> HttpRequest {
    // 50 is the most applications that a row can have here. Google decides how
    // many rows a page has. Component 1 is a plain row of applications.
    let mut paging = json!([8, [50, 50]]);
    if let (Some(token), Some(paging)) = (token, paging.as_array_mut()) {
        paging.extend([Value::Null, json!(token.expose())]);
    }
    let page = json!([paging, null, null, [1]]);
    let category = request.category.as_str();
    let target = match home_device_value(request.device) {
        None => json!([
            null,
            2,
            category,
            request.age.map(AgeRange::wire_value),
            page,
            null,
            2
        ]),
        // The PC store has only games, and its call takes no category.
        Some(number) if request.device == DeviceType::Pc => {
            json!([[null, null, null, null, null, []], page, number])
        }
        Some(number) => json!([null, page, null, number, category]),
    };
    // The last number names the page that asks. It does not change the answer.
    rpc_request(
        home_rpc_id(request.device),
        &json!([target, [1, 1]]),
        locale,
        Vec::new(),
    )
}

pub(super) fn rpc_request(
    rpc_id: &str,
    inner: &Value,
    locale: &Locale,
    extra_query: Vec<(String, String)>,
) -> HttpRequest {
    let mut request =
        rpc_envelope_request(rpc_id, vec![rpc_call(rpc_id, inner, "generic")], locale);
    request.query.extend(extra_query);
    request
}

/// Sends several calls of one RPC in one request, each tagged with its position.
pub(super) fn rpc_batch_request(rpc_id: &str, calls: &[Value], locale: &Locale) -> HttpRequest {
    let calls = calls
        .iter()
        .enumerate()
        .map(|(position, inner)| rpc_call(rpc_id, inner, &position.to_string()))
        .collect();
    rpc_envelope_request(rpc_id, calls, locale)
}

fn rpc_call(rpc_id: &str, inner: &Value, tag: &str) -> Value {
    let inner = serde_json::to_string(inner).expect("value serialization");
    json!([rpc_id, inner, null, tag])
}

fn rpc_envelope_request(rpc_id: &str, calls: Vec<Value>, locale: &Locale) -> HttpRequest {
    let mut query = locale_query(locale);
    query.push(("rpcids".into(), rpc_id.into()));
    HttpRequest {
        method: Method::POST,
        path: RPC_PATH.into(),
        query,
        form: Some(vec![(
            "f.req".into(),
            serde_json::to_string(&[calls]).expect("value serialization"),
        )]),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/protocol_wire.rs"]
mod tests;
