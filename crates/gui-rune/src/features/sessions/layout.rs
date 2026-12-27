//! The table's columns: which show, in what order, how wide, and how it sorts.
//! Stored in the shape React's table writes.

use crate::state::State;
use crate::ui::table_layout::kit::date_width;
use crate::ui::table_layout::menu::Columns;
use crate::ui::table_layout::{Format, Layout as Shared};

/// Newest first until sorted; what else React stored in the entry stays.
const FORMAT: Format = Format {
    columns: &["created_at", "type", "displayName", "detail", "action"],
    hideable: &["created_at", "type", "displayName", "detail", "action"],
    sortable: &["created_at", "type"],
    default_sort: Some(("created_at", true)),
    lead: Some("spacer"),
    complete_order: true,
    merge: true,
    page_size: true,
    reset_all: true,
    ..Format::DEFAULT
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Col {
    Date,
    Type,
    User,
    Detail,
    Action,
}

impl Col {
    pub const ALL: [Self; 5] = [Self::Date, Self::Type, Self::User, Self::Detail, Self::Action];

    /// React's column id, which the saved layout uses.
    pub fn id(self) -> &'static str {
        match self {
            Self::Date => "created_at",
            Self::Type => "type",
            Self::User => "displayName",
            Self::Detail => "detail",
            Self::Action => "action",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|column| column.id() == id)
    }

    pub fn label(self) -> String {
        crate::i18n::display(match self {
            Self::Date => "table.gameLog.date",
            Self::Type => "table.gameLog.type",
            Self::User => "table.gameLog.user",
            Self::Detail => "table.gameLog.detail",
            Self::Action => "table.gameLog.action",
        })
    }

    pub fn sortable(self) -> bool {
        matches!(self, Self::Date | Self::Type)
    }

    /// The width before anyone resizes it; the detail column takes the rest.
    pub fn default_width(self) -> f32 {
        match self {
            Self::Date => date_width(92.0, 10.0),
            Self::Type => {
                let keys = super::model::KINDS.map(|kind| format!("view.game_log.filters.{kind}"));
                crate::ui::table_layout::kit::width_for(108.0, keys.iter().map(String::as_str), 6.4, 22.0)
            }
            Self::User => 112.0,
            Self::Detail => 200.0,
            Self::Action => 64.0,
        }
    }

    /// The width in a narrow table, where world names and video titles come first.
    pub fn narrow_width(self) -> f32 {
        match self {
            Self::Date => date_width(84.0, 10.0),
            Self::Type => 44.0,
            Self::User => 104.0,
            _ => self.default_width(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub order: Vec<Col>,
    pub hidden: Vec<Col>,
    pub widths: Vec<(Col, f32)>,
    pub locked: bool,
    /// The sorted column and whether it descends.
    pub sort: (Col, bool),
    /// Zero until the preference or the saved layout chooses one.
    pub page_size: usize,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            order: Col::ALL.to_vec(),
            hidden: Vec::new(),
            widths: Vec::new(),
            locked: false,
            sort: (Col::Date, true),
            page_size: 0,
        }
    }
}

impl Layout {
    pub fn parse(stored: Option<&str>) -> Self {
        Self::from_shared(&Shared::parse(&FORMAT, stored))
    }

    /// The stored text, keeping whatever else React put in the same entry.
    pub fn serialize(&self, stored: Option<&str>) -> String {
        self.shared().write(&FORMAT, stored)
    }

    fn shared(&self) -> Shared {
        Shared {
            order: self.order.iter().map(|column| column.id().to_owned()).collect(),
            hidden: self.hidden.iter().map(|column| column.id().to_owned()).collect(),
            widths: self.widths.iter().map(|(it, width)| (it.id().to_owned(), *width)).collect(),
            sort: Some((self.sort.0.id().to_owned(), self.sort.1)),
            locked: self.locked,
            page_size: self.page_size,
        }
    }

    fn from_shared(layout: &Shared) -> Self {
        let sort = layout.sort.as_ref().and_then(|(id, desc)| Some((Col::parse(id)?, *desc)));
        Self {
            order: layout.whole_order(&FORMAT).iter().filter_map(|id| Col::parse(id)).collect(),
            hidden: layout.hidden.iter().filter_map(|id| Col::parse(id)).collect(),
            widths: layout
                .widths
                .iter()
                .filter_map(|(id, width)| Some((Col::parse(id)?, *width)))
                .collect(),
            locked: layout.locked,
            sort: sort.unwrap_or((Col::Date, true)),
            page_size: layout.page_size,
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Shared)) {
        let mut layout = self.shared();
        change(&mut layout);
        *self = Self::from_shared(&layout);
    }

    pub fn visible(&self) -> impl Iterator<Item = Col> + '_ {
        self.order.iter().copied().filter(|column| !self.hidden.contains(column))
    }

    pub fn width(&self, column: Col) -> Option<f32> {
        self.widths.iter().find(|(it, _)| *it == column).map(|(_, width)| *width)
    }

    /// What a column takes: the saved width, else its default. An unsized
    /// detail column takes what is left.
    pub fn width_in(&self, column: Col, narrow: bool) -> Option<f32> {
        let default = || if narrow { column.narrow_width() } else { column.default_width() };
        self.width(column).or_else(|| (column != Col::Detail).then(default))
    }

    /// The column that also takes the spare width: Detail, or with that hidden
    /// the last one that can be resized.
    pub fn stretch(&self) -> Option<Col> {
        let detail = self.visible().find(|column| *column == Col::Detail);
        detail.or_else(|| self.visible().filter(|column| *column != Col::Action).last())
    }

    pub fn set_width(&mut self, column: Col, width: f32) {
        self.change(|layout| layout.set_width(column.id(), width));
    }

    /// Shows or hides a column; the last one stays.
    #[cfg(test)]
    pub fn toggle(&mut self, column: Col) {
        self.change(|layout| layout.toggle(&FORMAT, column.id()));
    }

    pub fn move_to(&mut self, column: Col, target: Col) {
        self.change(|layout| layout.move_to(&FORMAT, column.id(), target.id()));
    }
}

/// The table as the shared column menu sees it.
#[derive(Debug, Clone, Copy)]
pub struct Menu;

impl Columns for Menu {
    fn format(self) -> &'static Format {
        &FORMAT
    }

    fn label(self, id: &str) -> String {
        Col::parse(id).map_or_else(|| id.to_owned(), Col::label)
    }

    fn layout(self, s: &State) -> Shared {
        s.features.sessions.prefs.layout.shared()
    }

    fn edit(self, s: &mut State, change: impl FnOnce(&mut Shared)) {
        let before = s.features.sessions.prefs.layout.sort;
        let mut next = s.features.sessions.prefs.layout.clone();
        next.change(change);
        if next.sort != before {
            super::control::set_sort(s, next.sort.0, next.sort.1);
        }
        super::control::change_layout(s, |layout| *layout = next);
        s.features.sessions.revision += 1;
    }

    fn close(self, s: &mut State) {
        s.features.sessions.menu = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reacts_saved_layout_is_read_and_written_back() {
        let stored = r#"{"columnOrder":["spacer","type","created_at"],"columnVisibility":{"detail":false},"sorting":[{"id":"type","desc":false}],"pageSize":50,"columnOrderLocked":true,"columnSizing":{"type":200}}"#;
        let layout = Layout::parse(Some(stored));
        assert_eq!(layout.order[..2], [Col::Type, Col::Date]);
        assert_eq!(layout.hidden, [Col::Detail]);
        assert_eq!((layout.sort, layout.page_size), ((Col::Type, false), 50));
        assert_eq!(layout.width(Col::Type), Some(200.0));
        assert_eq!(Layout::parse(Some(&layout.serialize(Some(stored)))), layout);
    }
}
