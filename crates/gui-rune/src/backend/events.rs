//! Runtime events, handed to the features on the UI thread.
//!
//! The payloads are the ones `BackendRuntimeEventPayloadMap` lists; a feature
//! decodes the events it cares about with [`Event::decode`].

use rune::{AppHandle, Tx};
use serde::de::DeserializeOwned;
use serde_json::Value;
use vrcx_0_application_core::RuntimeEventSink;

use crate::state::State;

/// One event as the runtime emitted it.
pub struct Event {
    pub name: String,
    pub payload: Value,
}

impl Event {
    /// The payload as `T`, or `None` (with a log line) when it does not fit.
    #[must_use]
    pub fn decode<T: DeserializeOwned>(&self) -> Option<T> {
        match T::deserialize(&self.payload) {
            Ok(value) => Some(value),
            Err(error) => {
                tracing::warn!(event = self.name, %error, "could not decode a runtime event");
                None
            }
        }
    }
}

/// Events no feature listens to.
const UNHEARD: [&str; 2] = ["realtimeEconomyBalance", "realtimeUserProjection"];

pub(super) struct Sink(pub AppHandle<State>);

impl RuntimeEventSink for Sink {
    fn emit(&self, event: &str, payload: Value) {
        // Every landing draws the window again.
        if UNHEARD.contains(&event) {
            return;
        }
        let event = Event { name: event.to_owned(), payload };
        self.0.update(move |s, tx| apply(s, &event, tx));
    }
}

/// Gives `event` to every feature that listens.
pub fn apply(s: &mut State, event: &Event, tx: &mut Tx) {
    crate::features::dispatch(s, event, tx);
}
