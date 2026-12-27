//! What each moderation table remembers, under `group-moderation:<tab>`.

use rune_kit::TableColumn;

use super::{Tab, grid_menu};
use crate::state::State;
use crate::ui::table_layout::Format;
use crate::ui::table_layout::kit::{self, Kept, Persisted};

pub fn storage_key(tab: Tab) -> String {
    format!("vrcx-0:table:group-moderation:{}", tab.key())
}

/// Select and actions keep the edges; other things React stored stay.
const BASE: Format = Format {
    first: &["select"],
    last: &["actions"],
    complete_order: true,
    merge: true,
    ..Format::DEFAULT
};

const USER_HIDEABLE: &[&str] = &["user", "status", "date"];

/// The members are sorted by VRChat, so their headers do not sort.
const MEMBERS: Format = Format {
    columns: &["select", "user", "detail", "status", "date", "actions"],
    hideable: USER_HIDEABLE,
    ..BASE
};
const BANS: Format = Format { sortable: USER_HIDEABLE, ..MEMBERS };
/// They all have the state their tab is named after, and no roles yet.
const PENDING: Format = Format {
    columns: &["user", "date", "actions"],
    hideable: &["user", "date"],
    sortable: &["user", "date"],
    ..BASE
};
const LOGS: Format = Format {
    columns: &["created", "type", "actor", "description", "data"],
    hideable: &["created", "type", "actor", "data"],
    sortable: &["created", "type", "actor"],
    ..BASE
};

impl Persisted for Tab {
    fn name(self) -> &'static str {
        "moderation"
    }

    fn table_key(self) -> String {
        format!("moderation-table-{}", self.key())
    }

    fn storage(self) -> String {
        storage_key(self)
    }

    fn format(self) -> &'static Format {
        match self {
            Tab::Members => &MEMBERS,
            Tab::Bans => &BANS,
            Tab::Logs => &LOGS,
            _ => &PENDING,
        }
    }

    fn label(self, id: &str) -> String {
        grid_menu::label(self, id)
    }

    fn kept(self, s: &State) -> &Kept<Self> {
        &s.features.groups.moderate.grids.0[self as usize]
    }

    fn kept_mut(self, s: &mut State) -> &mut Kept<Self> {
        &mut s.features.groups.moderate.grids.0[self as usize]
    }

    fn cycles(self) -> bool {
        true
    }
}

/// One table per tab.
#[derive(Debug, Clone)]
pub struct Grids(pub [Kept<Tab>; 6]);

impl Default for Grids {
    fn default() -> Self {
        Self(Tab::ALL.map(Kept::new))
    }
}

/// `column` with a header that sorts, where the tab's does.
pub fn sortable(tab: Tab, id: &str, column: TableColumn) -> TableColumn {
    if tab.format().sortable.contains(&id) { column.sortable() } else { column }
}

/// Reads the six layouts once. Nothing is written for a tab before this.
pub fn load(s: &mut State) {
    s.backend.blocking(
        "storage_get",
        |host| Ok::<_, String>(Tab::ALL.map(|tab| host.storage_get(&storage_key(tab)))),
        |s, result: Result<[Option<String>; 6], String>, _| {
            let Ok(stored) = result else { return };
            for (tab, raw) in Tab::ALL.into_iter().zip(stored) {
                kit::apply(tab, s, raw.as_deref());
            }
        },
    );
}
