//! From what is typed to the groups on screen. Pure: everything it reads is
//! already in memory, so it runs on each keystroke.

use std::collections::HashSet;

use super::direct;
use super::friends;
use super::matching::{Folded, mid_word, score, score_with};
use super::model::{Group, Item, Section, Target};
use super::Slice;
use crate::entitydialog::Kind;
use crate::state::State;

const ENTITY_LIMIT: usize = 8;
const PAGE_LIMIT: usize = 6;
const SETTING_LIMIT: usize = 5;
const ACTION_LIMIT: usize = 5;
const SUGGESTED_LIMIT: usize = 4;
/// Settings and the local notes need two characters to say anything.
const DETAIL_MIN: usize = 2;

/// Up to this many letters are found in the middle of too many words to say anything.
const SHORT: usize = 3;

struct Ranked {
    group: Group,
    best: u32,
    /// Of each item, where the group is a list of matches.
    scores: Vec<u32>,
}

/// Leaves out what has a short word somewhere in the middle of another, when something was
/// found that starts with it.
fn thin(ranked: &mut Vec<Ranked>, needle: &Folded) {
    if needle.len() > SHORT || !ranked.iter().any(|r| r.scores.iter().any(|score| !mid_word(*score))) {
        return;
    }
    for each in ranked.iter_mut() {
        let mut scores = each.scores.iter();
        each.group.items.retain(|_| scores.next().is_none_or(|score| !mid_word(*score)));
    }
    ranked.retain(|each| !each.group.items.is_empty());
}

/// Favorite worlds come before those merely seen once, however well these match.
fn kept_first(ranked: &mut [Ranked]) {
    let kept = ranked.iter().find(|r| r.group.section == Section::FavoriteWorlds).map(|r| r.best);
    if let Some(seen) = ranked.iter_mut().find(|r| r.group.section == Section::Worlds) {
        seen.best = seen.best.min(kept.unwrap_or(seen.best));
    }
}

/// The best `limit` of `scored`, ties by name.
fn top(section: Section, mut scored: Vec<(u32, Item)>, limit: usize) -> Option<Ranked> {
    scored.sort_by(|(a, x), (b, y)| {
        b.cmp(a).then_with(|| x.name.to_lowercase().cmp(&y.name.to_lowercase()))
    });
    scored.truncate(limit);
    let best = scored.first()?.0;
    let (scores, items) = scored.into_iter().unzip();
    Some(Ranked { group: Group { section, items }, best, scores })
}

fn fixed(section: Section, items: Vec<Item>) -> Option<Group> {
    (!items.is_empty()).then_some(Group { section, items })
}

/// The groups for what is in the box.
#[must_use]
pub fn build(s: &State) -> Vec<Group> {
    let slice = &s.features.command;
    let typed = slice.query.text.trim();
    if typed.is_empty() {
        return overview(s, slice);
    }
    let needle = Folded::new(typed);
    let found = direct::parse(typed);
    let mut ranked: Vec<Ranked> = Vec::new();
    let direct_row = |target: direct::Target| {
        let name = crate::i18n::display("side_panel.search_open_direct");
        Item::new(Target::Direct(target), name).detail(typed)
    };
    if let Some(found) = &found {
        let section = if found.sure { Section::Direct } else { Section::Search };
        let mut item = direct_row(found.target.clone());
        if !found.sure {
            item.name = guess_name(&found.target);
        }
        ranked.push(Ranked { group: Group { section, items: vec![item] }, best: 0, scores: Vec::new() });
    }

    let detail = needle.len() >= DETAIL_MIN;
    ranked.extend(top(Section::Friends, friends::search(s, &needle, detail), ENTITY_LIMIT));
    ranked_catalog(slice, &needle, detail, &mut ranked);
    ranked_remote(slice, &needle, &mut ranked);
    thin(&mut ranked, &needle);
    kept_first(&mut ranked);

    // Whoever was asked for by address needs no guessing list under it.
    let search = Item::new(
        Target::Discover(typed.to_owned()),
        crate::i18n::t("ui.command.discover", "Search VRChat for \u{201c}{query}\u{201d}")
            .replace("{query}", typed),
    );
    match ranked.iter_mut().find(|r| r.group.section == Section::Search) {
        Some(last) => last.group.items.push(search),
        None => ranked.push(Ranked {
            group: Group { section: Section::Search, items: vec![search] },
            best: 0,
            scores: Vec::new(),
        }),
    }
    ranked.sort_by(|a, b| {
        let key = |r: &Ranked| (r.group.section.pinned(), std::cmp::Reverse(r.best / 100));
        key(a).cmp(&key(b)).then_with(|| order(a.group.section).cmp(&order(b.group.section)))
    });
    ranked.into_iter().map(|r| r.group).collect()

}

fn order(section: Section) -> usize {
    section as usize
}

fn guess_name(target: &direct::Target) -> String {
    match target {
        direct::Target::User(_) => {
            crate::i18n::t("ui.command.try_user", "Open as an old user ID")
        }
        _ => crate::i18n::t("ui.command.try_code", "Open as an instance code"),
    }
}

fn ranked_catalog(slice: &Slice, needle: &Folded, detail: bool, out: &mut Vec<Ranked>) {
    for (section, limit) in [
        (Section::Pages, PAGE_LIMIT),
        (Section::Actions, ACTION_LIMIT),
        (Section::Settings, SETTING_LIMIT),
    ] {
        if section == Section::Settings && !detail {
            continue;
        }
        let scored = slice
            .catalog
            .iter()
            .filter(|entry| entry.0.group == section)
            .filter_map(|(entry, name, words)| {
                Some((score_with(needle, name, words)?, entry.item.clone()))
            })
            .collect();
        out.extend(top(section, scored, limit));
    }
}

/// What the host found: favourites, worlds, avatars and groups. An answer for
/// an earlier query stays on screen for the rows that still match.
fn ranked_remote(slice: &Slice, needle: &Folded, out: &mut Vec<Ranked>) {
    let mut seen_groups: HashSet<&str> = HashSet::new();
    for (section, items) in &slice.remote.groups {
        let scored: Vec<(u32, Item)> = items
            .iter()
            .filter_map(|item| {
                let score = score(needle, &Folded::new(&item.name))?;
                if let Target::Entity(Kind::Group, id) = &item.target {
                    seen_groups.insert(id);
                }
                Some((score, item.clone()))
            })
            .collect();
        if *section != Section::JoinedGroups {
            out.extend(top(*section, scored, ENTITY_LIMIT));
        }
    }
    let mut joined: Vec<(u32, Item)> = slice
        .remote
        .groups
        .iter()
        .filter(|(section, _)| *section == Section::JoinedGroups)
        .flat_map(|(_, items)| items)
        .filter_map(|item| Some((score(needle, &Folded::new(&item.name))?, item.clone())))
        .collect();
    if needle.len() >= DETAIL_MIN {
        // Groups with an instance open now, which the lists above may not know.
        for item in &slice.instances {
            let Target::Entity(_, id) = &item.target else { continue };
            if seen_groups.contains(id.as_str()) {
                continue;
            }
            if let Some(score) = score(needle, &Folded::new(&item.name)) {
                joined.push((score, item.clone()));
            }
        }
    }
    out.extend(top(Section::JoinedGroups, joined, ENTITY_LIMIT));
}

/// Nothing typed: what is on the clipboard, what was opened lately, who can be
/// joined and the things most often wanted.
fn overview(s: &State, slice: &Slice) -> Vec<Group> {
    let mut groups = Vec::new();
    if let Some((text, target)) = &slice.clipboard {
        let name = crate::i18n::display("side_panel.search_open_direct");
        let item = Item::new(Target::Direct(target.clone()), name).detail(text.clone());
        groups.push(Group { section: Section::Clipboard, items: vec![item] });
    }

    let recent: Vec<Item> = slice.history.iter().map(|entry| friends::recent(s, entry)).collect();
    let seen: Vec<Target> = recent.iter().map(|item| item.target.clone()).collect();
    groups.extend(fixed(Section::Recent, recent));
    let mut suggested = friends::joinable(s, SUGGESTED_LIMIT + seen.len());
    suggested.retain(|item| !seen.contains(&item.target));
    suggested.truncate(SUGGESTED_LIMIT);
    groups.extend(fixed(Section::Suggested, suggested));
    let wanted = ["command:status", "command:theme", "command:refresh", "command:lock"];
    let actions = wanted
        .iter()
        .filter_map(|wanted| {
            slice.catalog.iter().find(|(entry, ..)| key_of(&entry.item.target) == *wanted)
        })
        .map(|(entry, ..)| entry.item.clone())
        .collect();
    groups.extend(fixed(Section::Actions, actions));
    groups
}

fn key_of(target: &Target) -> &'static str {
    use super::model::Command;
    match target {
        Target::Command(Command::Status) => "command:status",
        Target::Command(Command::RefreshFriends) => "command:refresh",
        Target::Command(Command::Lock) => "command:lock",
        _ => "",
    }
}
