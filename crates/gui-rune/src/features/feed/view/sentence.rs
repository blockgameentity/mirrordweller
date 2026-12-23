//! One entry as a sentence: what each part of it says and where it leads.

use super::super::avatar;
use super::super::kind::Kind;
use super::super::places;
use super::marks;
use super::super::row::Row;
use crate::accesstype::AccessType;
use crate::location::{display_location, parse_location};
use crate::state::State;
use crate::{i18n, ui};

/// A stretch of a sentence.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Words(String),
    Person,
    /// The place: opens its world.
    Place(String),
    /// Which instance of it, said quietly.
    Instance(String),
    Avatar(String),
    /// A status by its stored name, with the colour it wears.
    Status(String),
}

pub fn status_name(status: &str) -> String {
    match status {
        "join me" => i18n::display("dialog.user.status.join_me"),
        "active" => i18n::display("dialog.user.status.online"),
        "ask me" => i18n::display("dialog.user.status.ask_me"),
        "busy" => i18n::display("dialog.user.status.busy"),
        _ => i18n::display("dialog.user.status.offline"),
    }
}

/// The world a row happened in, or what stands in for one.
pub fn place(s: &State, row: &Row, location: &str) -> String {
    if marks::restricted(s, location) {
        return i18n::display("dialog.user.info.instance_age_restricted");
    }
    let parsed = parse_location(location);
    if parsed.is_offline || parsed.is_private || parsed.is_traveling {
        return display_location(location, "", "");
    }
    places::world(s, row, location).unwrap_or_else(|| i18n::t("ui.feed.a_world", "a world"))
}

/// Which instance, as Now writes it: "Friends+ · #12345", then the group.
pub fn instance(s: &State, row: &Row, location: &str) -> String {
    let parsed = parse_location(location);
    if parsed.instance_id.is_empty() || marks::restricted(s, location) {
        return String::new();
    }
    let access = AccessType::parse(&parsed.access_type_name).map(|kind| kind.label().to_owned());
    let number = (!parsed.instance_name.is_empty()).then(|| format!("#{}", parsed.instance_name));
    [access, number, places::group(s, row, location)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// Splits a template at its `{…}` markers into the parts they stand for.
fn fill(template: &str, values: &[(&str, Part)]) -> Vec<Part> {
    let mut out = Vec::new();
    let mut rest = template;
    while !rest.is_empty() {
        let next = values
            .iter()
            .filter_map(|(marker, part)| rest.find(marker).map(|at| (at, *marker, part)))
            .min_by_key(|(at, ..)| *at);
        let Some((at, marker, part)) = next else {
            out.push(Part::Words(rest.trim().to_owned()));
            break;
        };
        let before = rest[..at].trim();
        if !before.is_empty() {
            out.push(Part::Words(before.to_owned()));
        }
        out.push(part.clone());
        rest = &rest[at + marker.len()..];
    }
    out.retain(|part| !matches!(part, Part::Words(words) if words.is_empty()));
    out
}

pub fn parts(s: &State, row: &Row) -> Vec<Part> {
    let mut out = wording(s, row);
    if let Some(at) = out.iter().position(|part| matches!(part, Part::Place(_))) {
        let quiet = instance(s, row, row.shown_location());
        if !quiet.is_empty() {
            out.insert(at + 1, Part::Instance(quiet));
        }
    }
    out
}

fn wording(s: &State, row: &Row) -> Vec<Part> {
    let person = ("{name}", Part::Person);
    let location = row.shown_location();
    let place = || ("{world}", Part::Place(place(s, row, location)));
    match row.kind {
        Some(Kind::Gps) => fill(&i18n::t("ui.feed.joined", "{name} joined {world}"), &[person, place()]),
        Some(Kind::Online) if location.is_empty() => {
            fill(&i18n::display("notifications.sentence.online"), &[person])
        }
        Some(Kind::Online) => fill(
            &i18n::t("ui.feed.came_online_in", "{name} came online in {world}"),
            &[person, place()],
        ),
        Some(Kind::Offline) if location.is_empty() => {
            fill(&i18n::display("notifications.sentence.offline"), &[person])
        }
        Some(Kind::Offline) => fill(
            &i18n::t("ui.feed.went_offline_from", "{name} went offline from {world}"),
            &[person, place()],
        ),
        Some(Kind::Status) if row.status != row.previous_status && !row.previous_status.is_empty() => {
            fill(
                &i18n::t("ui.feed.changed_status", "{name} changed status from {from} to {to}"),
                &[
                    person,
                    ("{from}", Part::Status(row.previous_status.clone())),
                    ("{to}", Part::Status(row.status.clone())),
                ],
            )
        }
        Some(Kind::Status) if row.status_description.is_empty() => fill(
            &i18n::t("ui.feed.cleared_status", "{name} cleared their status message"),
            &[person],
        ),
        Some(Kind::Status) => fill(
            &i18n::t("ui.feed.set_status", "{name} set their status to {text}"),
            &[person, ("{text}", Part::Words(format!("“{}”", row.status_description)))],
        ),
        Some(Kind::Avatar) => fill(
            &i18n::display("notifications.sentence.avatar_change"),
            &[
                person,
                ("{avatar}", Part::Avatar(avatar::label(s, &row.avatar_name, &row.image_url))),
            ],
        ),
        Some(Kind::Bio) => fill(&i18n::display("notifications.sentence.bio"), &[person]),
        None => vec![Part::Person],
    }
}

/// The sentence as plain text, for the accessibility label.
pub fn spoken(parts: &[Part], person: &str) -> String {
    let words = parts.iter().map(|part| match part {
        Part::Words(text)
        | Part::Place(text)
        | Part::Instance(text)
        | Part::Avatar(text) => text.clone(),
        Part::Person => person.to_owned(),
        Part::Status(status) => status_name(status),
    });
    words.collect::<Vec<_>>().join(" ")
}

pub fn status_color(status: &str) -> rune::Color {
    ui::status_color(status)
}

#[cfg(test)]
#[path = "sentence_tests.rs"]
mod tests;
