//! Which rooms of the world are listed, what each one is known to be, and the
//! order and filters they are shown under.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use super::model::World;
use crate::location::parse_location;

/// One room.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub location: String,
    /// What the world's own list says is in it.
    pub listed: i64,
    pub ratio: Vec<(String, f64)>,
    /// Friends there, by user ID.
    pub friends: Vec<String>,
    pub current: bool,
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn ratio(value: Option<&Value>) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = value
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .map(|(code, share)| (base_language(code), share.as_f64().unwrap_or(0.0)))
                .filter(|(_, share)| *share > 0.0)
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}

#[must_use]
pub fn base_language(code: &str) -> String {
    code.trim_start_matches("language_").split('-').next().unwrap_or_default().to_ascii_lowercase()
}

/// `location` without the launch extras, so two spellings compare equal.
#[must_use]
pub fn key(location: &str) -> String {
    let parsed = parse_location(location);
    format!("{}:{}", parsed.world_id, parsed.instance_id)
}

fn listed(world: &World) -> Vec<Row> {
    let slim = world.raw.get("slimInstances").and_then(Value::as_array).filter(|list| !list.is_empty());
    let list = slim.or_else(|| world.raw.get("instances").and_then(Value::as_array));
    list.into_iter()
        .flatten()
        .filter_map(|entry| {
            let (id, count, languages) = match entry {
                Value::String(id) => (id.clone(), 0, None),
                Value::Array(parts) => (
                    parts.first()?.as_str()?.to_owned(),
                    parts.get(1).and_then(Value::as_i64).unwrap_or(0),
                    parts.get(2),
                ),
                other => {
                    let id = [text(other, "instanceId"), text(other, "id"), text(other, "location")]
                        .into_iter()
                        .find(|id| !id.is_empty())?;
                    let count = ["n_users", "userCount", "occupants"]
                        .iter()
                        .find_map(|key| other.get(*key).and_then(Value::as_i64))
                        .unwrap_or(0);
                    (id.to_owned(), count, other.get("languageRatio"))
                }
            };
            let location = if id.starts_with("wrld_") { id } else { format!("{}:{id}", world.id) };
            let instance_id = parse_location(&location).instance_id;
            (!instance_id.is_empty()).then(|| Row {
                location,
                listed: count,
                ratio: ratio(languages),
                ..Row::default()
            })
        })
        .collect()
}

/// The world's rooms, then the ones only friends give away, then the one the
/// panel was opened on. `friends` is `(user ID, location)` of who is online.
#[must_use]
pub fn rows(world: &World, friends: &[(String, String)], opened: &str, here: &str) -> Vec<Row> {
    let mut rows = listed(world);
    let mut by_key: HashMap<String, usize> =
        rows.iter().enumerate().map(|(at, row)| (key(&row.location), at)).collect();
    let extra = friends.iter().map(|(id, location)| (Some(id), location.as_str()));
    for (friend, location) in extra.chain(std::iter::once((None, opened))) {
        let parsed = parse_location(location);
        if parsed.world_id != world.id || parsed.instance_id.is_empty() {
            continue;
        }
        let at = *by_key.entry(key(location)).or_insert_with(|| {
            rows.push(Row {
                location: location.to_owned(),
                ..Row::default()
            });
            rows.len() - 1
        });
        if let Some(id) = friend {
            rows[at].friends.push(id.clone());
        }
    }
    if !here.is_empty() {
        let here = key(here);
        for row in &mut rows {
            row.current = key(&row.location) == here;
        }
    }
    rows
}

/// What VRChat says of one room, decoded for showing.
#[derive(Debug, Clone, Default)]
pub struct Detail {
    pub raw: Value,
}

impl Detail {
    #[must_use]
    pub fn text(&self, key: &str) -> &str {
        text(&self.raw, key)
    }

    #[must_use]
    pub fn number(&self, key: &str) -> Option<i64> {
        self.raw.get(key).and_then(Value::as_i64)
    }

    #[must_use]
    pub fn flag(&self, key: &str) -> bool {
        self.raw.get(key).and_then(Value::as_bool) == Some(true)
    }

    #[must_use]
    pub fn strings(&self, key: &str) -> Vec<String> {
        self.raw
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    }

    #[must_use]
    pub fn players(&self) -> Option<i64> {
        // VRChat leaves some of these at zero in a room full of people.
        ["n_users", "userCount", "occupants"].iter().filter_map(|key| self.number(key)).max()
    }

    #[must_use]
    pub fn closed(&self) -> bool {
        !self.text("closedAt").is_empty()
    }
}

/// The filters above the list.
#[derive(Debug, Clone, Default)]
pub struct Filters {
    pub with_friends: bool,
    pub hide_unavailable: bool,
    pub category: String,
    /// Every one of these.
    pub vibes: Vec<String>,
    /// Any one of these.
    pub languages: Vec<String>,
}

impl Filters {
    #[must_use]
    pub fn tagged(&self) -> bool {
        !self.category.is_empty() || !self.vibes.is_empty() || !self.languages.is_empty()
    }
}

/// The languages a room speaks, from its own list or the world's.
#[must_use]
pub fn languages(row: &Row, detail: Option<&Detail>) -> Vec<String> {
    let declared = detail.map(|detail| detail.strings("languagesIso639")).unwrap_or_default();
    let mut spoken: Vec<String> = if declared.is_empty() {
        row.ratio.iter().map(|(code, _)| code.clone()).collect()
    } else {
        declared.iter().map(|code| base_language(code)).collect()
    };
    // "Several languages" says nothing once they are named.
    if spoken.iter().any(|code| code != "mul") {
        spoken.retain(|code| code != "mul");
    }
    spoken
}

#[must_use]
pub fn occupants(row: &Row, detail: Option<&Detail>) -> i64 {
    detail.and_then(Detail::players).filter(|count| *count > 0).unwrap_or(row.listed)
}

#[must_use]
pub fn capacity(world: &World, detail: Option<&Detail>) -> i64 {
    detail.and_then(|detail| detail.number("capacity")).unwrap_or(world.capacity)
}

#[must_use]
pub fn passes(filters: &Filters, world: &World, row: &Row, detail: Option<&Detail>) -> bool {
    if filters.with_friends && row.friends.is_empty() {
        return false;
    }
    if filters.hide_unavailable {
        let full = capacity(world, detail);
        if detail.is_some_and(Detail::closed) || (full > 0 && occupants(row, detail) >= full) {
            return false;
        }
    }
    if !filters.category.is_empty() && detail.is_none_or(|d| d.text("categoryId") != filters.category) {
        return false;
    }
    let vibes = detail.map(|detail| detail.strings("vibeIds")).unwrap_or_default();
    if !filters.vibes.iter().all(|vibe| vibes.contains(vibe)) {
        return false;
    }
    let spoken = languages(row, detail);
    filters.languages.is_empty() || filters.languages.iter().any(|code| spoken.contains(code))
}

/// My room first, then by friends, open to me, my language and people.
pub fn sort(rows: &mut [Row], world: &World, details: &BTreeMap<String, Detail>, verified: bool, mine: &[String]) {
    rows.sort_by_key(|row| {
        let detail = details.get(&row.location);
        let blocked = (!verified && parse_location(&row.location).age_gate)
            || (world.capacity > 0 && row.listed >= world.capacity);
        let language = match row.ratio.first() {
            Some((top, _)) if mine.contains(top) => 2,
            _ => i32::from(row.ratio.iter().any(|(code, _)| mine.contains(code))),
        };
        (
            !row.current,
            std::cmp::Reverse(row.friends.len()),
            blocked,
            std::cmp::Reverse(language),
            std::cmp::Reverse(occupants(row, detail)),
        )
    });
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn world() -> World {
        World::parse(json!({
            "id": "wrld_a", "capacity": 10,
            "instances": [["1~region(us)", 3, {"eng": 1.0}], ["2~region(eu)", 8], ["3", 10]],
        }))
        .expect("a world")
    }

    #[test]
    fn friends_add_rooms_the_world_does_not_list_and_lead_the_order() {
        let friends = [("usr_f".to_owned(), "wrld_a:9~private(usr_x)".to_owned())];
        let mut found = rows(&world(), &friends, "", "");
        assert_eq!(found.len(), 4);
        sort(&mut found, &world(), &BTreeMap::new(), true, &["eng".to_owned()]);
        let order: Vec<&str> = found.iter().map(|row| row.location.rsplit(':').next().unwrap_or("").split('~').next().unwrap_or("")).collect();
        assert_eq!(order, ["9", "1", "2", "3"]);
    }

    #[test]
    fn full_rooms_are_hidden_on_request() {
        let filters = Filters { hide_unavailable: true, ..Filters::default() };
        let shown = rows(&world(), &[], "", "")
            .iter()
            .filter(|row| passes(&filters, &world(), row, None))
            .count();
        assert_eq!(shown, 2);
    }
}
