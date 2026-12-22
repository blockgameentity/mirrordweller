//! One entry as a sentence: what each part of it says and where it leads.

use super::super::avatar;
use super::super::kind::Kind;
use super::super::row::Row;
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
    Avatar(String),
    /// A status by its stored name, with the colour it wears.
    Status(String),
}

pub fn status_name(status: &str) -> String {
    match status {
        "join me" => i18n::t("ui.feed.status_join_me", "Join Me"),
        "active" => i18n::t("ui.feed.status_active", "Online"),
        "ask me" => i18n::t("ui.feed.status_ask_me", "Ask Me"),
        "busy" => i18n::t("ui.feed.status_busy", "Do Not Disturb"),
        _ => i18n::t("ui.feed.status_offline", "Offline"),
    }
}

/// Where a row happened, as the location column writes it.
pub fn place(s: &State, row: &Row, location: &str) -> String {
    let parsed = parse_location(location);
    let recorded = if location == row.location { row.world_name.trim() } else { "" };
    let world = if recorded.is_empty() || recorded == parsed.world_id {
        s.features
            .feed
            .worlds
            .get(&parsed.world_id)
            .map(|world| world.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| parsed.world_id.clone())
    } else {
        recorded.to_owned()
    };
    let group = if location == row.location { row.group_name.as_str() } else { "" };
    display_location(location, &world, group)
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
    let person = ("{name}", Part::Person);
    let location = row.shown_location();
    let place = || ("{world}", Part::Place(place(s, row, location)));
    match row.kind {
        Some(Kind::Gps) => fill(&i18n::t("ui.feed.joined", "{name} joined {world}"), &[person, place()]),
        Some(Kind::Online) if location.is_empty() => {
            fill(&i18n::t("ui.feed.came_online", "{name} came online"), &[person])
        }
        Some(Kind::Online) => fill(
            &i18n::t("ui.feed.came_online_in", "{name} came online in {world}"),
            &[person, place()],
        ),
        Some(Kind::Offline) if location.is_empty() => {
            fill(&i18n::t("ui.feed.went_offline", "{name} went offline"), &[person])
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
            &i18n::t("ui.feed.switched_avatar", "{name} switched to {avatar}"),
            &[
                person,
                ("{avatar}", Part::Avatar(avatar::label(s, &row.avatar_name, &row.image_url))),
            ],
        ),
        Some(Kind::Bio) => fill(&i18n::t("ui.feed.updated_bio", "{name} updated their bio"), &[person]),
        None => vec![Part::Person],
    }
}

/// The sentence as plain text, for the accessibility label.
pub fn spoken(parts: &[Part], person: &str) -> String {
    let words = parts.iter().map(|part| match part {
        Part::Words(text) | Part::Place(text) | Part::Avatar(text) => text.clone(),
        Part::Person => person.to_owned(),
        Part::Status(status) => status_name(status),
    });
    words.collect::<Vec<_>>().join(" ")
}

pub fn status_color(status: &str) -> rune::Color {
    ui::status_color(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_splits_where_its_markers_stand() {
        let parts = fill(
            "{world} got {name} now",
            &[("{name}", Part::Person), ("{world}", Part::Place("Pug".into()))],
        );
        assert_eq!(
            parts,
            [
                Part::Place("Pug".into()),
                Part::Words("got".into()),
                Part::Person,
                Part::Words("now".into())
            ]
        );
    }
}
