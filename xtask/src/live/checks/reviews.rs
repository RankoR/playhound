//! Checks of reviews.

use std::collections::HashSet;

use playhound::{AppDetails, AppId, Review, ReviewQuery, ReviewSort};

use super::Checks;
use crate::live::{
    asking::{Checked, ask, ask_lists, ask_most, ask_part, choose, needs},
    outcome::Break,
    rules,
    shares::{judge, records, too_few, too_small_share},
    subjects::{filled, is_paid, medium_rated, mixed, most_rated},
};

/// A word that many reviews have in every application, but far from all.
const KEYWORD: &str = "good";

impl Checks {
    pub(super) async fn reviews(
        &mut self,
        problems: &mut Vec<Break>,
        check: &str,
        round: usize,
    ) -> Checked {
        let free = |app: &AppDetails| !is_paid(app);
        let details = self.known()?;
        let app_id = &choose(check, &most_rated(details, free), 1, round)?[0]
            .overview
            .app_id;
        let query = ReviewQuery::new(app_id);
        let first = ask(check, self.client.reviews(query.clone()).await)?;
        let mut reviews = first.items;

        let second = match first.next_page_token {
            Some(token) => {
                let answer = self.client.reviews(query.clone().page_token(token)).await;
                ask_part(check, "next_page", problems, answer)?.map(|page| page.items)
            }
            None => Some(Vec::new()),
        };
        if let Some(second) = second {
            let seen = reviews.iter().map(|r| &r.id).collect::<HashSet<_>>();
            let new = second.iter().filter(|r| !seen.contains(&r.id)).count();
            let counts = (new, second.len());
            problems.extend(too_small_share(
                check,
                "next_page",
                "new reviews",
                counts,
                90,
            ));
            reviews.extend(second);
        }

        let answer = self.client.reviews(query.clone().score(1)).await;
        if let Some(page) = ask_part(check, "score_filter", problems, answer)? {
            let matching = page.items.iter().filter(|review| review.score == 1).count();
            let counts = (matching, page.items.len());
            problems.extend(too_small_share(
                check,
                "score_filter",
                "one star",
                counts,
                90,
            ));
        }
        let answer = self.client.reviews(query.keyword(KEYWORD)).await;
        if let Some(page) = ask_part(check, "keyword", problems, answer)? {
            // Without the filter, about one review in twenty has the word.
            let has_word = |review: &&Review| {
                let text = review.text.as_deref().unwrap_or_default();
                text.to_lowercase().contains(KEYWORD)
            };
            let matching = page.items.iter().filter(has_word).count();
            let counts = (matching, page.items.len());
            let wanted = "the keyword";
            problems.extend(too_small_share(check, "keyword_filter", wanted, counts, 50));
            let found = records(page.items);
            problems.extend(judge("reviews.keyword", &found, 1, rules::FOUND_REVIEWS));
        }

        let apps = choose(check, &medium_rated(details, free), 8, round)?;
        let others = ask_most(check, "error", problems, apps, async |app| {
            let app_id = &app.overview.app_id;
            let query = ReviewQuery::new(app_id).sort(ReviewSort::Helpfulness);
            Ok(with_app(app_id, self.client.reviews(query).await?.items))
        })
        .await?;
        let mut all = others.unwrap_or_default();
        all.push(with_app(app_id, reviews));
        let all = mixed(all);
        let judged = records(all.iter().map(|(_, review)| review));
        problems.extend(judge(check, &judged, 50, rules::REVIEWS));
        self.subjects.reviews = all;
        Ok(())
    }

    pub(super) async fn review(
        &self,
        problems: &mut Vec<Break>,
        check: &str,
        round: usize,
    ) -> Checked {
        let reviews = needs(filled(&self.subjects.reviews), "reviews")?;
        let reviews = choose(check, reviews, 3, round)?;
        let answers = ask_most(check, "error", problems, reviews, async |known| {
            let (app_id, known) = known;
            let review = self.client.review(app_id, &known.id).await?;
            Ok(known.id == review.id && known.user_name == review.user_name)
        });
        if let Some(answers) = answers.await? {
            let same = answers.iter().filter(|is_same| **is_same).count();
            let counts = (same, answers.len());
            let wanted = "the review of the list";
            problems.extend(too_small_share(check, "same", wanted, counts, 50));
        }
        Ok(())
    }

    pub(super) async fn review_history(
        &self,
        problems: &mut Vec<Break>,
        check: &str,
        round: usize,
    ) -> Checked {
        let reviews = needs(filled(&self.subjects.reviews), "reviews")?;
        let edited = reviews.iter().filter(|(_, review)| review.edited);
        let edited = choose(check, &edited.collect::<Vec<_>>(), 8, round)?;
        // Google has no history for some reviews. The answer is then an error or
        // only the current version, so errors count only when nothing else came.
        let mut errors = Vec::new();
        let answers = ask_lists(check, "error", &mut errors, (edited, 2), async |known| {
            let (app_id, review) = known;
            self.client.review_history(app_id, &review.id).await
        });
        let histories = answers.await?;
        if histories.is_empty() {
            problems.extend(errors);
            return Ok(());
        }
        let complete = histories.iter().filter(|versions| versions.len() > 1);
        problems.extend(too_few(check, "versions", complete.count(), 1));
        let versions = records(histories.into_iter().flatten());
        problems.extend(judge(check, &versions, 1, rules::REVIEW_VERSIONS));
        Ok(())
    }
}

fn with_app(app_id: &AppId, reviews: Vec<Review>) -> Vec<(AppId, Review)> {
    let reviews = reviews.into_iter();
    reviews.map(|review| (app_id.clone(), review)).collect()
}
