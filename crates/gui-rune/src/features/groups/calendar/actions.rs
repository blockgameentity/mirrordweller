//! What can be done with one event.

use rune::Tx;
use serde_json::Value;

use super::model;
use crate::features::groups::host::{self, str_of};
use crate::i18n;
use crate::state::State;

pub fn is_following(s: &State, event: &Value) -> bool {
    s.features.groups.calendar.following.contains(model::id(event))
}

pub fn follow(s: &mut State, event: &Value, on: bool) {
    let (group, id) = (model::group_id(event).to_owned(), model::id(event).to_owned());
    let (target, event_id) = (group, id.clone());
    let owner = s.features.groups.calendar.owner.clone();
    s.backend.call(
        "app__vrchat_tools_group_event_follow",
        move |host| async move {
            host::unwrap(host.vrchat_remote().follow_group_event(target, event_id, on).await)
        },
        move |s, result: Result<Value, String>, _| {
            let calendar = &mut s.features.groups.calendar;
            if calendar.owner != owner {
                return;
            }
            match result {
                Ok(_) if on => {
                    calendar.following.insert(id);
                }
                Ok(_) => {
                    calendar.following.remove(&id);
                }
                Err(error) => s.ui.toasts.error(format!(
                    "{}: {error}",
                    i18n::display("host.tools_dialogs.toast.failed_to_update_group_event_follow_state")
                )),
            }
        },
    );
}

/// The event's page on vrchat.com.
pub fn link(event: &Value) -> String {
    format!(
        "https://vrchat.com/home/group/{}/calendar/{}",
        model::group_id(event),
        model::id(event)
    )
}

pub fn copy_link(s: &mut State, event: &Value, tx: &mut Tx) {
    tx.copy(link(event));
    s.ui.toasts.success(i18n::display("dialog.group_calendar.event_card.copied_event_link"));
}

pub use crate::features::groupview::events::{Ics, ics};

/// The banner, else the group's own pictures.
pub fn image<'a>(event: &'a Value, profile: Option<&'a Value>) -> &'a str {
    let own = host::first(event, &["imageUrl", "thumbnailImageUrl"]);
    match profile {
        Some(profile) if own.is_empty() => host::first(profile, &["bannerUrl", "iconUrl"]),
        _ => own,
    }
}

/// Who may come, the category and how many are interested.
pub fn facts(event: &Value) -> Vec<String> {
    let human = |text: &str| {
        let mut words = text.replace(['_', '-'], " ");
        if let Some(initial) = words.get(..1) {
            let upper = initial.to_uppercase();
            words.replace_range(..1, &upper);
        }
        words
    };
    let access = match str_of(event, "accessType") {
        "public" => i18n::display("group_event_hover_card.access.public"),
        "group" => i18n::display("group_event_hover_card.access.group"),
        other => human(other),
    };
    let category = match str_of(event, "category") {
        "other" => String::new(),
        other => human(other),
    };
    let interested = event["interestedUserCount"].as_u64().map(|count| {
        i18n::display_with("group_event_hover_card.interested", &[("count", &count.to_string())])
    });
    [access, category, interested.unwrap_or_default()]
        .into_iter()
        .filter(|fact| !fact.is_empty())
        .collect()
}
