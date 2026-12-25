use super::Operation;
use crate::{AppEvent, AppId, Locale, Result, protocol, transport::HttpRequest};

enum Stage {
    /// The list, which has the event IDs but neither dates nor descriptions.
    List,
    /// The list again. Google now and then sends an empty list for an
    /// application that has events, so one empty answer proves nothing.
    ListAgain,
    /// The details of the listed events, all in one request.
    Details(Vec<String>),
    Done(Vec<AppEvent>),
}

/// Lists the events of an application and reads the details of each.
pub(crate) struct EventsOperation {
    app_id: AppId,
    locale: Locale,
    stage: Stage,
}

impl EventsOperation {
    pub(crate) fn new(app_id: AppId, locale: Locale) -> Self {
        Self {
            app_id,
            locale,
            stage: Stage::List,
        }
    }
}

impl Operation for EventsOperation {
    type Output = Vec<AppEvent>;

    fn next_request(&self) -> Option<HttpRequest> {
        match &self.stage {
            Stage::List | Stage::ListAgain => {
                Some(protocol::event_list_request(&self.app_id, &self.locale))
            }
            Stage::Details(event_ids) => Some(protocol::events_request(event_ids, &self.locale)),
            Stage::Done(_) => None,
        }
    }

    fn accept(&mut self, outcome: Result<String>) -> Result<()> {
        self.stage = match &self.stage {
            Stage::List | Stage::ListAgain => {
                let event_ids = protocol::parse_event_list(&outcome?)?;
                if !event_ids.is_empty() {
                    Stage::Details(event_ids)
                } else if matches!(self.stage, Stage::List) {
                    Stage::ListAgain
                } else {
                    Stage::Done(Vec::new())
                }
            }
            Stage::Details(event_ids) => Stage::Done(protocol::parse_events(&outcome?, event_ids)?),
            Stage::Done(_) => return Ok(()),
        };
        Ok(())
    }

    fn finish(self) -> Vec<AppEvent> {
        match self.stage {
            Stage::Done(events) => events,
            Stage::List | Stage::ListAgain | Stage::Details(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/operation_events.rs"]
mod tests;
