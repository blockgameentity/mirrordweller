//! Made-up rows for looking at the page offline.

use rune::TextEdit;

use super::{Import, Row};
use crate::favorites::Kind;
use crate::state::State;
use crate::store::FavoriteGroup;

pub fn demo(s: &mut State) {
    let id = |n: u32| format!("wrld_00000000-0000-4000-8000-{n:012}");
    let rows = [
        ("Midnight Rooftop", "Mochi"),
        ("The Great Pug", "owlboy"),
        ("Rest and Sleep, a world with a very long name indeed", "Kestrel"),
    ];
    s.features.tools.import = Import {
        kind: Kind::World,
        input: TextEdit::new(format!("{}\n{}\n{}\n{}\n{}", id(1), id(2), id(3), id(4), id(5))),
        rows: rows
            .iter()
            .zip(1..)
            .map(|((name, author), n)| Row {
                id: id(n),
                name: (*name).to_owned(),
                detail: (*author).to_owned(),
                image: String::new(),
            })
            .collect(),
        errors: format!("WorldId: {}\nThis world is private.\n\n", id(9)),
        local_groups: vec![(1, "Chill".to_owned()), (2, "Games".to_owned())],
        ..Import::default()
    };
    if s.store.favorites.world_groups.is_empty() {
        s.store.favorites.world_groups = [("worlds1", "Favorites", 12), ("worlds2", "Full group", 100)]
            .into_iter()
            .map(|(name, display, count)| FavoriteGroup {
                key: format!("world:{name}"),
                name: name.to_owned(),
                display_name: display.to_owned(),
                count,
                capacity: 100,
            })
            .collect();
    }
}
