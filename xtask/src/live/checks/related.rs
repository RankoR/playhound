//! Checks of what belongs to one application or developer.

use playhound::{AppCluster, AppDetails, AppRequest, DeveloperAppsQuery, Locale, SimilarQuery};

use super::Checks;
use crate::live::{
    asking::{Checked, ask_lists, ask_most, choose, part},
    rules,
    shares::{judge, records, too_few},
    subjects::{developers, is_game, most_rated, siblings},
};

impl Checks {
    pub(super) async fn similar(&self, check: &str, round: usize) -> Checked {
        let details = self.known()?;
        let mut problems = Vec::new();
        // Both groups are in the same answer, so different applications tell more.
        let apps = most_rated(details, |app| !is_game(app));
        // The first answer holds at most 50 applications.
        let next_page = 51;
        let apps = (choose(check, &apps, 6, round)?, next_page);
        let lists = ask_lists(check, "error", &mut problems, apps, async |app| {
            let query = SimilarQuery::new(&app.overview.app_id).limit(60);
            self.client.similar(query).await
        })
        .await?;
        let longest = lists.iter().map(Vec::len).max().unwrap_or_default();
        problems.extend(too_few(check, "next_page", longest, next_page));
        let cards = records(lists.into_iter().flatten());
        problems.extend(judge(check, &cards, 1, rules::CARDS));

        // An application without a sibling has an empty group.
        let apps = choose(check, &siblings(details), 6, round);
        let Some(apps) = part(&mut problems, apps)? else {
            return Ok(problems);
        };
        let name = "same_developer";
        let lists = ask_lists(check, name, &mut problems, (apps, 1), async |app| {
            let query = SimilarQuery::new(&app.overview.app_id).cluster(AppCluster::SameDeveloper);
            self.client.similar(query).await
        })
        .await?;
        problems.extend(too_few(check, name, lists.concat().len(), 1));
        Ok(problems)
    }

    pub(super) async fn developer(&self, check: &str, round: usize) -> Checked {
        // Only these developers have a profile.
        let branded = |app: &AppDetails| {
            app.developer_url
                .as_ref()
                .is_some_and(|url| url.path() == "/store/apps/dev")
        };
        let ids = choose(check, &developers(self.known()?, branded), 8, round)?;
        let mut problems = Vec::new();
        let profiles = ask_most(check, "error", &mut problems, ids, async |id| {
            self.client.developer(id).await
        });
        let Some(profiles) = profiles.await? else {
            return Ok(problems);
        };
        let profiles = records(profiles.into_iter().flatten());
        problems.extend(judge(check, &profiles, 1, rules::DEVELOPERS));
        Ok(problems)
    }

    pub(super) async fn developer_apps(&self, check: &str, round: usize) -> Checked {
        // These developers have several applications, and one or two cards can lack
        // a field that is there in most others.
        let min = 5;
        let ids = choose(check, &developers(self.known()?, |_| true), 6, round)?;
        let ids = (ids, min);
        let mut problems = Vec::new();
        let lists = ask_lists(check, "error", &mut problems, ids, async |id| {
            let query = DeveloperAppsQuery::new(id);
            self.client.developer_apps(query).await
        })
        .await?;
        let longest = lists.iter().map(Vec::len).max().unwrap_or_default();
        problems.extend(too_few(check, "length", longest, min));
        let cards = records(lists.into_iter().flatten());
        problems.extend(judge(check, &cards, 1, rules::CARDS));
        Ok(problems)
    }

    pub(super) async fn events(&self, check: &str, round: usize) -> Checked {
        let games = most_rated(self.known()?, is_game);
        let games = (choose(check, &games, 8, round)?, 1);
        let mut problems = Vec::new();
        let lists = ask_lists(check, "error", &mut problems, games, async |app| {
            self.client.events(app.overview.app_id.as_str()).await
        })
        .await?;
        let events = records(lists.into_iter().flatten());
        problems.extend(judge(check, &events, 1, rules::EVENTS));
        Ok(problems)
    }

    pub(super) async fn stories(&self, check: &str, round: usize) -> Checked {
        let apps = most_rated(self.known()?, |_| true);
        let apps = choose(check, &apps, 8, round)?;
        // The editors choose for each country, and some have next to no stories.
        let australia = Locale::new("en", "au").expect("constant locale");
        let places = [Locale::default(), australia];
        let requests = places.iter().flat_map(|locale| {
            let request =
                |app: &&AppDetails| AppRequest::new(&app.overview.app_id).locale(locale.clone());
            apps.iter().map(request).collect::<Vec<_>>()
        });
        let requests = (requests.collect(), 1);
        let mut problems = Vec::new();
        let lists = ask_lists(check, "error", &mut problems, requests, async |request| {
            self.client.stories(request).await
        })
        .await?;
        let stories = records(lists.into_iter().flatten());
        problems.extend(judge(check, &stories, 1, rules::STORIES));
        Ok(problems)
    }

    pub(super) async fn device_details(&self, check: &str, round: usize) -> Checked {
        let apps = most_rated(self.known()?, |app| !is_game(app));
        let apps = (choose(check, &apps, 6, round)?, 1);
        let mut problems = Vec::new();
        let lists = ask_lists(check, "error", &mut problems, apps, async |app| {
            let request = AppRequest::new(&app.overview.app_id);
            self.client.device_details(request).await
        })
        .await?;
        let devices = records(lists.into_iter().flatten());
        problems.extend(judge(check, &devices, 1, rules::DEVICES));
        Ok(problems)
    }
}
