//! Collects the warnings of the library.
//!
//! A warning tells that the library used a fallback or left something out. The
//! result looks normal then, so the warning is the only sign.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Debug,
    sync::{Arc, Mutex, PoisonError},
};

use tracing::{
    Event, Level, Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{Layer, layer::Context};

use super::outcome::{Break, is_refusal};

/// Warnings with the same message about single records that are normal. Google
/// sends an odd record now and then.
const MAX_ODD_RECORDS: usize = 2;
/// Starts of the messages that come once for an answer, even when more of its
/// records are bad.
const ONCE_PER_ANSWER: [&str; 3] = ["skipping stories", "skipping events", "skipping featured"];
/// Applications of one check for which Google may refuse the details.
const MAX_REFUSED_APPS: usize = 5;

/// What an event says. The other fields can hold IDs, so nobody may read them.
#[derive(Default)]
struct Fields {
    operation: String,
    message: String,
    /// Only for [`is_refused_client`]. It can hold an ID too.
    error: String,
    /// Only to count an application once. It never leaves this module.
    app_id: Option<String>,
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.record_debug(field, &format_args!("{value}"));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        match field.name() {
            "operation" => self.operation = format!("{value:?}"),
            "message" => self.message = format!("{value:?}"),
            "error" => self.error = format!("{value:?}"),
            "app_id" => self.app_id = Some(format!("{value:?}")),
            _ => {}
        }
    }
}

/// Reports whether an error is an answer to the client, so that it says nothing
/// about the call. The event has only its text.
fn is_refused_client(error: &str) -> bool {
    error
        .strip_prefix("HTTP request failed with status ")
        .and_then(|status| status.parse().ok())
        .is_some_and(is_refusal)
}

/// Warnings with the same operation and message.
#[derive(Clone, Debug, Default)]
struct Warning {
    operation: String,
    message: String,
    count: usize,
    /// How many of them came from an answer to the call and not to the client.
    broken_calls: usize,
    /// Applications that were left out. The same one can be in several lists.
    skipped: BTreeSet<String>,
}

impl Warning {
    fn is_fallback(&self) -> bool {
        self.message.starts_with("falling back")
    }

    fn to_break(&self, check: &str) -> Break {
        let problem = if self.is_fallback() {
            "fallback"
        } else {
            &self.message
        };
        let found = format!("{} × {}: {}", self.count, self.operation, self.message);
        Break::new(check, problem, "no warning", found)
    }
}

/// A `tracing` layer that counts warnings.
#[derive(Clone, Debug, Default)]
pub struct Warnings(Arc<Mutex<BTreeMap<(String, String), Warning>>>);

impl Warnings {
    /// Returns the warnings since the last call.
    #[must_use]
    pub fn take(&self) -> Seen {
        let seen = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        Seen(seen.into_values().collect())
    }
}

/// Warnings during one check.
#[derive(Clone, Debug, Default)]
pub struct Seen(Vec<Warning>);

impl Seen {
    /// Returns the breaks behind the warnings.
    ///
    /// Google can refuse the details of a single application. The checks named
    /// `apps…` load many and judge the share that came from pages instead.
    #[must_use]
    pub fn breaks(&self, check: &str) -> Vec<Break> {
        let is_break = |warning: &&Warning| {
            if warning.is_fallback() {
                return !loads_many(check);
            }
            let starts_with = |start: &&str| warning.message.starts_with(*start);
            let is_about_record = ["skipping", "leaving"].iter().any(starts_with)
                && !ONCE_PER_ANSWER.iter().any(starts_with);
            !is_about_record || warning.count > MAX_ODD_RECORDS
        };
        let breaks = self.0.iter().filter(is_break);
        breaks.map(|warning| warning.to_break(check)).collect()
    }

    /// Returns a break when Google refused a call and not the client. That is
    /// certain, whatever happened to the pages that the library read then.
    #[must_use]
    pub fn broken_call(&self, check: &str) -> Option<Break> {
        let is_broken = |warning: &&Warning| {
            // This message is about one application, the others about all.
            let is_single = warning.message == "falling back to the details page";
            let max = if is_single && loads_many(check) {
                MAX_REFUSED_APPS
            } else {
                0
            };
            warning.is_fallback() && warning.broken_calls > max
        };
        let warning = self.0.iter().find(is_broken)?;
        Some(warning.to_break(check))
    }
}

fn loads_many(check: &str) -> bool {
    check.starts_with("apps")
}

impl<S: Subscriber> Layer<S> for Warnings {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let metadata = event.metadata();
        if *metadata.level() != Level::WARN || !metadata.target().starts_with("playhound") {
            return;
        }
        let mut fields = Fields::default();
        event.record(&mut fields);
        if fields.message == "retrying request" {
            return;
        }
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (fields.operation.clone(), fields.message.clone());
        let warning = seen.entry(key).or_insert_with(|| Warning {
            operation: fields.operation,
            message: fields.message,
            ..Warning::default()
        });
        if let Some(app_id) = fields.app_id
            && !warning.is_fallback()
            && !warning.skipped.insert(app_id)
        {
            return;
        }
        warning.count += 1;
        warning.broken_calls += usize::from(!is_refused_client(&fields.error));
    }
}
