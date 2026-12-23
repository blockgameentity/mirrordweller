//! The user's own visits to the group's instances, from the game log: the
//! "visited" mark, last visit and each instance's history.

use chrono::{DateTime, Utc};
use rune::{El, col, text};
use rune_kit::{ButtonVariant, Kit};
use serde_json::Value;

use super::editor::{self, shell};
use super::model::{date, str_of};
use super::widgets::{button, note, scrolling};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Visit {
    pub location: String,
    /// When the user joined, as the game log wrote it.
    pub at: String,
    pub minutes: i64,
}

/// What names one instance, whatever else the location says.
fn key(location: &str) -> (String, String) {
    let parsed = parse_location(location);
    (parsed.world_id, parsed.instance_name)
}

pub fn read(rows: &[Value]) -> Vec<Visit> {
    let mut visits: Vec<Visit> = rows
        .iter()
        .map(|row| Visit {
            location: str_of(row, "location").to_owned(),
            at: match str_of(row, "created_at") {
                "" => str_of(row, "createdAt"),
                at => at,
            }
            .to_owned(),
            minutes: row["time"].as_i64().unwrap_or(0) / 60_000,
        })
        .collect();
    visits.sort_by(|a, b| b.at.cmp(&a.at));
    visits
}

pub fn load(s: &mut State) {
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    s.backend.blocking(
        "game_log_previous_instances_by_group_id",
        move |host| host.local_data().previous_instances_by_group_id(id),
        move |s, result, _| {
            if s.features.groupview.generation != generation {
                return;
            }
            let Ok(rows) = result else {
                return;
            };
            let rows = serde_json::to_value(rows).unwrap_or_default();
            s.features.groupview.visits = read(rows.as_array().map(Vec::as_slice).unwrap_or_default());
        },
    );
}

/// "Visited 12 min ago", for three hours after joining; `here` is not marked.
pub fn badge(visits: &[Visit], location: &str, here: &str, now: DateTime<Utc>) -> Option<String> {
    let wanted = key(location);
    if wanted == key(here) {
        return None;
    }
    let last = visits.iter().find(|visit| key(&visit.location) == wanted)?;
    let minutes = (now - DateTime::parse_from_rfc3339(&last.at).ok()?.with_timezone(&Utc)).num_minutes();
    match minutes.max(0) {
        minutes if minutes > 180 => None,
        minutes if minutes < 60 => Some(i18n::plural("side_panel.visited_minutes_ago", minutes.max(1) as usize)),
        minutes => Some(i18n::plural("side_panel.visited_hours_ago", (minutes / 60) as usize)),
    }
}

pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>, location: &str) {
    let gv = &s.features.groupview;
    let wanted = key(location);
    let mine: Vec<&Visit> = gv.visits.iter().filter(|visit| key(&visit.location) == wanted).collect();
    let mut list = col().w_full().gap(6.0);
    for visit in &mine {
        let stayed = i18n::t("ui.groupview.minutes_stayed", "{count} min").replace("{count}", &visit.minutes.to_string());
        let line = format!("{} · {stayed}", date(&visit.at));
        list = list.child(text(line).font(k.ty.ui).color(k.c.text_base));
    }
    if mine.is_empty() {
        list = list.child(note(k, &i18n::t("ui.groupview.never_visited", "You have not been in this instance")));
    }
    let all = button(
        k,
        "visits-all",
        &i18n::t("ui.groupview.all_visits", "All visits to this group"),
        ButtonVariant::Neutral,
        |s, tx| {
            let id = s.features.groupview.id.clone();
            let name = str_of(&s.features.groupview.profile, "name").to_owned();
            editor::close(s);
            crate::features::invites::previous_instances(s, Kind::Group, &id, &name, tx);
        },
    );
    let body = col().key("visits-dialog").w_full().shrink().min_h(0.0).gap(12.0).child(scrolling("visits", list)).child(all);
    let title = i18n::display("dialog.previous_instances.header");
    let name = parse_location(location).instance_name;
    shell(k, layer, "group-visits", &title, &format!("#{name}"), 420.0, body);
}
