//! Checks of charts, promotions, and searches, which give lists of cards.

use std::collections::HashSet;

use playhound::{
    AgeRange, AppOverview, Category, Client, Collection, ListQuery, PriceFilter, Promotion,
    PromotionQuery, SearchQuery,
};

use super::{Checks, foreign_locale};
use crate::live::{
    asking::{Checked, ask, ask_part, needs},
    outcome::Break,
    rules,
    shares::{judge, records, too_few, too_small_share},
};

/// A common word, so that a search finds many applications in every country.
pub(super) const SEARCH_TERM: &str = "music";

/// Entries that a chart has in every country.
const LONG_CHART: usize = 20;
/// Entries of a chart of paid applications. Some countries have only four.
const SHORT_CHART: usize = 1;

/// Loads a chart. An empty result is reported and leaves the old one.
async fn load_chart(
    client: &Client,
    (check, problem, min): (&str, &str, usize),
    problems: &mut Vec<Break>,
    query: ListQuery,
    chart: &mut Vec<AppOverview>,
) -> Checked<()> {
    let answer = client.list(query).await;
    if let Some(apps) = ask_part(check, problem, problems, answer)? {
        problems.extend(too_few(check, problem, apps.len(), min));
        if !apps.is_empty() {
            *chart = apps;
        }
    }
    Ok(())
}

impl Checks {
    pub(super) async fn list(&mut self, problems: &mut Vec<Break>, check: &str) -> Checked {
        let client = &self.client;
        // The other checks get the charts only when all requests had an answer.
        // With a part of them they would pass or fail for the wrong reason.
        let mut charts = self.subjects.charts.clone();
        for (index, category) in [Category::Application, Category::Game]
            .into_iter()
            .enumerate()
        {
            // A chart takes one request whatever its length. Only a long one
            // surely has applications on sale.
            for (collection, limit, min, pair) in [
                (Collection::TopFree, 50, LONG_CHART, &mut charts.free),
                (Collection::TopPaid, 200, SHORT_CHART, &mut charts.paid),
                (
                    Collection::TopGrossing,
                    50,
                    LONG_CHART,
                    &mut charts.grossing,
                ),
            ] {
                let name = format!("{category}.{collection}");
                let query = ListQuery::new(collection, category.clone()).limit(limit);
                let chart = &mut pair[index];
                load_chart(client, (check, &name, min), problems, query, chart).await?;
            }
        }
        // Before the other requests, which can stop the check.
        let cards = [&charts.free, &charts.paid, &charts.grossing];
        let cards = records(cards.into_iter().flatten().flatten());
        problems.extend(judge(check, &cards, 1, rules::CARDS));
        problems.extend(judge(check, &cards, 1, rules::CHART_CARDS));
        let paid = records(charts.paid.iter().flatten());
        problems.extend(judge(check, &paid, 1, rules::PAID_CARDS));
        if let Some(cards) = charts.on_sale() {
            // How many applications are on sale depends on the season.
            problems.extend(too_few(check, "sale", cards.len(), 1));
            if !cards.is_empty() {
                problems.extend(judge(check, &records(cards), 1, rules::SALES));
            }
        }

        let query = ListQuery::new(Collection::TopFree, Category::Family).age(AgeRange::SixToEight);
        let chart = &mut charts.kids;
        load_chart(client, (check, "age", LONG_CHART), problems, query, chart).await?;
        let query =
            ListQuery::new(Collection::TopFree, Category::Application).locale(foreign_locale());
        let chart = &mut charts.foreign;
        load_chart(
            client,
            (check, "country", LONG_CHART),
            problems,
            query,
            chart,
        )
        .await?;
        for collection in [Collection::TopNewFree, Collection::Trending] {
            let name = format!("{}.{collection}", Category::Application);
            let query = ListQuery::new(collection, Category::Application);
            let unused = &mut Vec::new();
            load_chart(client, (check, &name, LONG_CHART), problems, query, unused).await?;
        }

        self.subjects.charts = charts;
        Ok(())
    }

    pub(super) async fn promotion(&mut self, problems: &mut Vec<Break>, check: &str) -> Checked {
        let mut cards = Vec::new();
        for promotion in rules::PROMOTIONS {
            // One of them is long enough to show that a next page works. A page has
            // 20 applications.
            let is_long = *promotion == Promotion::PreRegistrationGames;
            let (limit, min) = if is_long { (50, 21) } else { (20, 1) };
            let name = promotion.as_str();
            let query = PromotionQuery::new(promotion.clone()).limit(limit);
            let answer = self.client.promotion(query).await;
            let Some(apps) = ask_part(check, name, problems, answer)? else {
                continue;
            };
            problems.extend(too_few(check, name, apps.len(), min));
            // Nobody can rate or buy a game that is not published yet.
            if !is_long {
                cards.extend(records(&apps));
            }
            self.subjects.promotions.insert(name.to_owned(), apps);
        }
        problems.extend(judge(check, &cards, 1, rules::CARDS));
        Ok(())
    }

    pub(super) async fn search(&mut self, problems: &mut Vec<Break>, check: &str) -> Checked {
        let query = SearchQuery::new(SEARCH_TERM).limit(120);
        let apps = ask(check, self.client.search(query).await)?;
        // More than one page of results has to be there.
        problems.extend(judge(check, &records(&apps), 61, rules::CARDS));
        self.subjects.search = Some(apps);

        let problem = "price_filter";
        let query = SearchQuery::new(SEARCH_TERM).price(PriceFilter::Paid);
        let answer = self.client.search(query).await;
        if let Some(paid) = ask_part(check, problem, problems, answer)? {
            let matching = paid.iter().filter(|app| app.is_free == Some(false)).count();
            let counts = (matching, paid.len());
            problems.extend(too_small_share(
                check,
                problem,
                "paid applications",
                counts,
                80,
            ));
        }
        Ok(())
    }

    pub(super) async fn search_page(&self, problems: &mut Vec<Break>, check: &str) -> Checked {
        let call = needs(self.subjects.search.as_ref(), "search")?;
        let query = SearchQuery::new(SEARCH_TERM).limit(20);
        let page = ask(check, self.client.search_from_page(query).await)?;
        problems.extend(judge(check, &records(&page), 5, rules::CARDS));
        let known = call.iter().map(|app| &app.app_id).collect::<HashSet<_>>();
        let shared = page
            .iter()
            .filter(|app| known.contains(&app.app_id))
            .count();
        problems.extend(too_small_share(
            check,
            "overlap",
            "results of the search call",
            (shared, page.len()),
            50,
        ));
        Ok(())
    }

    pub(super) async fn suggestions(&self, problems: &mut Vec<Break>, check: &str) -> Checked {
        let terms = ask(check, self.client.suggestions(SEARCH_TERM).await)?;
        problems.extend(too_few(check, "results", terms.len(), 1));
        Ok(())
    }
}
