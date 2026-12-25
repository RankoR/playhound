//! Checks of the store as a whole.

use playhound::{Category, DeviceType, HomeQuery};

use super::Checks;
use crate::live::{
    asking::{Checked, ask, ask_part},
    outcome::Break,
    rules,
    shares::{judge, records, too_few},
};

impl Checks {
    pub(super) async fn categories(&self, problems: &mut Vec<Break>, check: &str) -> Checked {
        let listed = ask(check, self.client.categories().await)?;
        problems.extend(rules::category_breaks(check, &listed));
        Ok(())
    }

    pub(super) async fn home(&self, problems: &mut Vec<Break>, check: &str) -> Checked {
        // A page of rows for phones has at most ten, so eleven need a second page.
        for (name, device, min_rows) in
            [("phone", DeviceType::Phone, 11), ("tv", DeviceType::Tv, 1)]
        {
            let query = HomeQuery::new(Category::Application)
                .device(device)
                .limit(20);
            let check = format!("{check}.{name}");
            let answer = self.client.home(query).await;
            let Some(rows) = ask_part(&check, "error", problems, answer)? else {
                continue;
            };
            problems.extend(judge(&check, &records(&rows), min_rows, rules::HOME_ROWS));
            let apps = records(rows.into_iter().flat_map(|row| row.apps));
            problems.extend(judge(&check, &apps, 1, rules::CARDS));
        }
        Ok(())
    }

    /// The files get new names when Google builds them again, so a file is read
    /// right after its index.
    pub(super) async fn sitemap(&self, problems: &mut Vec<Break>, check: &str) -> Checked {
        let answer = self.client.sitemap_index().await;
        let Some(files) = ask_part(check, "index", problems, answer)? else {
            return Ok(());
        };
        let Some(file) = files.first() else {
            problems.extend(too_few(check, "index", 0, 1));
            return Ok(());
        };
        let answer = self.client.sitemap(file).await;
        if let Some(pages) = ask_part(check, "results", problems, answer)? {
            problems.extend(judge(check, &records(pages), 1, rules::SITEMAP));
        }
        Ok(())
    }
}
