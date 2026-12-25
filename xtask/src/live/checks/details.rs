//! Checks of application details from the call and from the page.

use playhound::{
    AppDetails, AppId, AppOverview, AppsRequest, Error, Locale, Promotion, Result as StoreResult,
};

use super::{Checks, foreign_locale};
use crate::live::{
    asking::{BATCH, Checked, Stop, ask, ask_details, ask_pages, choose, needs, stop},
    outcome::Break,
    pages, rules,
    shares::{Rule, judge, records},
    subjects::{filled, group},
};

/// Google reserves `com.example`, so no application can ever have this ID.
const MISSING_APP: &str = "com.example.missing.application";

impl Checks {
    async fn details(
        &self,
        check: &str,
        app_ids: &[AppId],
        locale: &Locale,
    ) -> Checked<(Vec<AppDetails>, Option<Break>)> {
        ask_details(check, app_ids, async |batch: &[AppId]| {
            let request = AppsRequest::new(batch).locale(locale.clone());
            self.client.apps(request).await
        })
        .await
    }

    pub(super) async fn apps(&mut self, check: &str) -> Checked {
        let app_ids = self.subjects.charts.app_ids();
        // The check of the charts reports it when they are gone.
        needs((app_ids.len() >= BATCH).then_some(()), "list")?;
        self.subjects.details_work = false;
        let (details, fallback) = self.details(check, &app_ids, &Locale::default()).await?;
        self.subjects.details_work = fallback.is_none();
        let details = self.subjects.details.insert(details);
        if let Some(fallback) = fallback {
            // Fields that the page lacks are no news then.
            return Ok(vec![fallback]);
        }

        let charts = &self.subjects.charts;
        let mut problems = judge(check, &records(&*details), 1, rules::DETAILS);
        let paid = details
            .iter()
            .filter(|app| charts.is_in_paid(&app.overview.app_id));
        let games = details
            .iter()
            .filter(|app| charts.is_in_games(&app.overview.app_id));
        // A chart that is missing is no fault of the details.
        for (records, rules) in [
            (records(paid), rules::PAID_DETAILS),
            (records(games), rules::GAME_DETAILS),
        ] {
            if !records.is_empty() {
                problems.extend(judge(check, &records, 1, rules));
            }
        }
        Ok(problems)
    }

    /// Checks fields that few applications have, on applications that have them.
    async fn group(
        &self,
        check: &str,
        source: &'static str,
        apps: Option<&[AppOverview]>,
        locale: &Locale,
        rules: &[Rule],
    ) -> Checked {
        needs(self.subjects.details_work.then_some(()), "apps")?;
        let app_ids = choose(check, &group(needs(apps, source)?), BATCH, 0)?;
        let (details, fallback) = self.details(check, &app_ids, locale).await?;
        Ok(fallback.map_or_else(
            || judge(check, &records(details), 1, rules),
            |fallback| vec![fallback],
        ))
    }

    pub(super) async fn apps_sale(&self, check: &str) -> Checked {
        let apps = self.subjects.charts.on_sale();
        let (apps, locale) = (apps.as_deref(), Locale::default());
        self.group(check, "list", apps, &locale, rules::SALES).await
    }

    pub(super) async fn apps_kids(&self, check: &str) -> Checked {
        let apps = filled(&self.subjects.charts.kids);
        self.group(check, "list", apps, &Locale::default(), rules::KIDS)
            .await
    }

    pub(super) async fn apps_translated(&self, check: &str) -> Checked {
        let apps = filled(&self.subjects.charts.foreign);
        self.group(check, "list", apps, &foreign_locale(), rules::TRANSLATED)
            .await
    }

    pub(super) async fn apps_pre_registration(&self, check: &str) -> Checked {
        let promotion = Promotion::PreRegistrationGames;
        self.promoted(check, &promotion, rules::PRE_REGISTRATION)
            .await
    }

    pub(super) async fn apps_watch_faces(&self, check: &str) -> Checked {
        self.promoted(check, &Promotion::WatchFaces, rules::WATCH_FACES)
            .await
    }

    pub(super) async fn apps_pc_games(&self, check: &str) -> Checked {
        self.promoted(check, &Promotion::PcGames, rules::PC_GAMES)
            .await
    }

    async fn promoted(&self, check: &str, promotion: &Promotion, rules: &[Rule]) -> Checked {
        let apps = self.subjects.promotion(promotion);
        self.group(check, "promotion", apps, &Locale::default(), rules)
            .await
    }

    pub(super) async fn app(&self, check: &str, round: usize) -> Checked {
        let app = &choose(check, self.known()?, 1, round)?[0];
        let app = ask(check, self.client.app(app.overview.app_id.as_str()).await)?;
        let mut problems = judge(check, &records([app]), 1, rules::ONE_APP);
        problems.extend(missing_app(check, self.client.app(MISSING_APP).await)?);
        Ok(problems)
    }

    pub(super) async fn app_page(&self, check: &str, round: usize) -> Checked {
        needs(self.subjects.details_work.then_some(()), "apps")?;
        let mut problems = Vec::new();
        let from = (self.known()?, &self.subjects.charts, round);
        let pairs = ask_pages(check, &mut problems, from, async |app_id: &AppId| {
            self.client.app_from_page(app_id.as_str()).await
        });
        let pairs = pairs.await?;
        problems.extend(pages::compare(check, &pairs));
        let answer = self.client.app_from_page(MISSING_APP).await;
        problems.extend(missing_app(check, answer)?);
        Ok(problems)
    }
}

/// Wants the error for a missing application.
fn missing_app(check: &str, answer: StoreResult<AppDetails>) -> Checked<Option<Break>> {
    let found = match answer {
        Err(Error::AppNotFound { .. }) => return Ok(None),
        Ok(_) => "an application".to_owned(),
        Err(error) => match stop(check, "missing", &error) {
            Stop::Break(problem) => problem.found,
            obstacle @ Stop::Obstacle(_) => return Err(obstacle),
        },
    };
    Ok(Some(Break::new(check, "missing", "`AppNotFound`", found)))
}
