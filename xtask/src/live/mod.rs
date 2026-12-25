//! Checks the library against the real Google Play.
//!
//! The check sends requests one after the other with long pauses, takes its
//! applications from the charts of the day, and judges shares of many records.
//! Only a problem that is still there after a pause is reported.

pub mod asking;
pub mod checks;
pub mod outcome;
pub mod pages;
pub mod report;
pub mod rounds;
pub mod rules;
pub mod shares;
pub mod subjects;
pub mod warnings;

use std::{fs, path::Path, time::Duration};

use playhound::{Client, RetryPolicy};
use tracing_subscriber::layer::SubscriberExt;

use checks::Checks;
use warnings::Warnings;

/// Time between two requests.
const REQUEST_INTERVAL: Duration = Duration::from_secs(10);

/// Runs all checks, writes the report, and returns the exit status.
///
/// # Errors
///
/// Returns an error when the program itself fails, for example when it cannot
/// write the report.
pub fn run(report: &Path) -> Result<u8, String> {
    let warnings = Warnings::default();
    let subscriber = tracing_subscriber::registry().with(warnings.clone());
    tracing::subscriber::set_global_default(subscriber)
        .map_err(|error| format!("cannot collect warnings: {error}"))?;
    let client = Client::builder()
        .request_interval(REQUEST_INTERVAL)
        .request_timeout(Duration::from_secs(120))
        .connect_timeout(Duration::from_secs(30))
        .retry_policy(
            RetryPolicy::exponential(2)
                .base_delay(Duration::from_secs(60))
                .max_delay(Duration::from_secs(5 * 60)),
        )
        .build()
        .map_err(|error| format!("cannot create the client: {error}"))?;
    let outcome = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("cannot start the runtime: {error}"))?
        .block_on(rounds::run(
            &checks::names(),
            &mut Checks::new(client, warnings),
        ));
    fs::write(report, report::render(&outcome))
        .map_err(|error| format!("cannot write {}: {error}", report.display()))?;
    Ok(outcome.exit_code())
}
