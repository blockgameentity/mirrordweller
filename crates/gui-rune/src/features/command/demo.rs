//! Made-up history and search answers, so the panel can be seen offline.

use super::model::{Item, Section, Target};
use crate::entitydialog::Kind;
use crate::quicksearch::{EntityType, HistoryEntry};
use crate::state::State;

fn id(prefix: &str, number: u32) -> String {
    format!("{prefix}_00000000-0000-4000-8000-{number:012}")
}

pub fn demo(s: &mut State) {
    let slice = &mut s.features.command;
    slice.history = [
        (EntityType::World, id("wrld", 1), "The Great Pug"),
        (EntityType::Friend, id("usr", 3), "Nim"),
        (EntityType::Group, id("grp", 1), "Night Owls"),
    ]
    .into_iter()
    .map(|(kind, id, name)| HistoryEntry { id, kind, name: name.to_owned(), ..Default::default() })
    .collect();

    let row = |kind, prefix, number, name: &str, detail: &str| {
        Item::new(Target::Entity(kind, id(prefix, number)), name).detail(detail)
    };
    slice.remote.groups = vec![
        (Section::OwnAvatars, vec![row(Kind::Avatar, "avtr", 1, "Night Fox", "private")]),
        (
            Section::FavoriteWorlds,
            vec![
                row(Kind::World, "wrld", 2, "Midnight Rooftop", "Sable"),
                row(Kind::World, "wrld", 4, "深夜の喫茶店 Night Café", "Oda"),
            ],
        ),
        (Section::JoinedGroups, vec![row(Kind::Group, "grp", 1, "Night Owls", "OWLS.0420")]),
    ];
}
