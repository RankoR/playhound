//! Applications of the day. Fixed ones would disappear from Google Play one day.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashSet},
};

use playhound::{AppDetails, AppId, AppOverview, Promotion, Review};

use super::shares::{has_value, records};

/// Applications from each chart.
const PER_CHART: usize = 35;
/// Applications of a group that is loaded for a few rare fields. The details of
/// so many fit in one request.
const PER_GROUP: usize = 50;

/// Charts that the other checks take their applications from. A chart that could
/// not be loaded is empty.
#[derive(Default)]
pub struct Charts {
    /// Top free applications and top free games.
    pub free: [Vec<AppOverview>; 2],
    /// Top paid applications and top paid games.
    pub paid: [Vec<AppOverview>; 2],
    /// Applications and games with the most sales.
    pub grossing: [Vec<AppOverview>; 2],
    /// Chart for children from six to eight.
    pub kids: Vec<AppOverview>,
    /// Chart of another country.
    pub foreign: Vec<AppOverview>,
}

impl Charts {
    /// Returns different applications of all main charts.
    #[must_use]
    pub fn app_ids(&self) -> Vec<AppId> {
        distinct(
            [&self.free, &self.paid, &self.grossing]
                .into_iter()
                .flatten()
                .flat_map(|chart| chart.iter().take(PER_CHART)),
        )
    }

    /// Reports whether a chart of paid applications has the application.
    #[must_use]
    pub fn is_in_paid(&self, app_id: &AppId) -> bool {
        contains(self.paid.iter().flatten(), app_id)
    }

    /// Reports whether a chart of games has the application.
    #[must_use]
    pub fn is_in_games(&self, app_id: &AppId) -> bool {
        let [_, free] = &self.free;
        let [_, paid] = &self.paid;
        let [_, grossing] = &self.grossing;
        contains([free, paid, grossing].into_iter().flatten(), app_id)
    }

    /// Returns paid applications with a price reduction, or `None` without a chart
    /// of paid applications.
    #[must_use]
    pub fn on_sale(&self) -> Option<Vec<AppOverview>> {
        let mut cards = self.paid.concat();
        if cards.is_empty() {
            return None;
        }
        cards.retain(|app| app.sale.is_some());
        Some(cards)
    }
}

/// Data that one check leaves for others.
#[derive(Default)]
pub struct Subjects {
    /// Charts of the check `list`.
    pub charts: Charts,
    /// Applications of each promotion of the check `promotion`.
    pub promotions: BTreeMap<String, Vec<AppOverview>>,
    /// Details of the check `apps`.
    pub details: Option<Vec<AppDetails>>,
    /// The details call works. Without it, every request for details would read
    /// one page for each application.
    pub details_work: bool,
    /// Results of the check `search`.
    pub search: Option<Vec<AppOverview>>,
    /// Reviews of the check `reviews`, each with its application.
    pub reviews: Vec<(AppId, Review)>,
}

impl Subjects {
    /// Returns the applications of a promotion, or `None` when there are none.
    #[must_use]
    pub fn promotion(&self, promotion: &Promotion) -> Option<&[AppOverview]> {
        self.promotions
            .get(promotion.as_str())
            .and_then(|apps| filled(apps))
    }
}

/// Returns the first applications of a list.
#[must_use]
pub fn group(apps: &[AppOverview]) -> Vec<AppId> {
    distinct(apps.iter().take(PER_GROUP))
}

fn contains<'a>(mut apps: impl Iterator<Item = &'a AppOverview>, app_id: &AppId) -> bool {
    apps.any(|app| app.app_id == *app_id)
}

fn distinct<'a>(apps: impl Iterator<Item = &'a AppOverview>) -> Vec<AppId> {
    let mut seen = HashSet::new();
    apps.map(|app| app.app_id.clone())
        .filter(|app_id| seen.insert(app_id.clone()))
        .collect()
}

/// Reports whether an application costs money.
#[must_use]
pub fn is_paid(app: &AppDetails) -> bool {
    app.overview.is_free == Some(false)
}

/// Reports whether an application is a game.
#[must_use]
pub fn is_game(app: &AppDetails) -> bool {
    app.genre_id
        .as_ref()
        .is_some_and(|genre| genre.starts_with("GAME"))
}

/// Returns a list that has entries.
#[must_use]
pub fn filled<T>(list: &[T]) -> Option<&[T]> {
    (!list.is_empty()).then_some(list)
}

/// Returns the subjects of a round, which is 0 for the first. Each round takes
/// the next ones and starts again at the end of the list, so that a few odd
/// applications cannot confirm a break.
#[must_use]
pub fn pick<T: Clone>(all: &[T], count: usize, round: usize) -> Vec<T> {
    let start = (round * count).checked_rem(all.len()).unwrap_or_default();
    let next = all.iter().cycle().skip(start);
    next.take(count.min(all.len())).cloned().collect()
}

/// Returns applications, those with the most ratings first. They have the most
/// data around them.
pub fn most_rated(details: &[AppDetails], keep: impl Fn(&AppDetails) -> bool) -> Vec<&AppDetails> {
    let mut apps = details.iter().filter(|app| keep(app)).collect::<Vec<_>>();
    apps.sort_by_key(|app| Reverse(app.ratings));
    apps
}

/// Returns applications by ratings, but starts in the middle. Developers of the
/// biggest ones seldom answer reviews.
pub fn medium_rated(
    details: &[AppDetails],
    keep: impl Fn(&AppDetails) -> bool,
) -> Vec<&AppDetails> {
    let mut apps = most_rated(details, keep);
    let middle = apps.len() / 2;
    apps.rotate_left(middle);
    apps
}

/// Returns applications, those with a value in the most fields first.
pub fn fullest(details: &[AppDetails], keep: impl Fn(&AppDetails) -> bool) -> Vec<&AppDetails> {
    let mut apps = details.iter().filter(|app| keep(app)).collect::<Vec<_>>();
    apps.sort_by_cached_key(|app| {
        let record = records([app]).remove(0);
        let fields = record.as_object().into_iter().flat_map(|o| o.values());
        Reverse(fields.filter(|value| has_value(value)).count())
    });
    apps
}

/// Returns applications whose developer has another one here.
#[must_use]
pub fn siblings(details: &[AppDetails]) -> Vec<&AppDetails> {
    let id = |app: &AppDetails| app.overview.developer_id.clone();
    let is_sibling = |app: &AppDetails| {
        id(app).is_some() && details.iter().filter(|other| id(other) == id(app)).count() > 1
    };
    most_rated(details, is_sibling)
}

/// Returns the IDs of developers, those with the most applications here first.
/// They have many more in the store.
pub fn developers(details: &[AppDetails], keep: impl Fn(&AppDetails) -> bool) -> Vec<&str> {
    let mut counts = BTreeMap::<&str, usize>::new();
    for app in details.iter().filter(|app| keep(app)) {
        if let Some(id) = app.overview.developer_id.as_deref() {
            *counts.entry(id).or_default() += 1;
        }
    }
    let mut ids = counts.into_iter().collect::<Vec<_>>();
    ids.sort_by_key(|(_, count)| Reverse(*count));
    ids.into_iter().map(|(id, _)| id).collect()
}

/// Mixes lists: first the first entry of each, then the second ones, and so on.
#[must_use]
pub fn mixed<T>(lists: Vec<Vec<T>>) -> Vec<T> {
    let entries = lists
        .into_iter()
        .flat_map(|list| list.into_iter().enumerate());
    let mut entries = entries.collect::<Vec<_>>();
    entries.sort_by_key(|(index, _)| *index);
    entries.into_iter().map(|(_, entry)| entry).collect()
}
