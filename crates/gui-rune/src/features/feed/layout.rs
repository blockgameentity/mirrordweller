//! The table's saved layout: which columns, in what order, sorted how.

use crate::state::State;
use crate::ui::table_layout::menu::Columns;
use crate::ui::table_layout::{Format, Layout};

/// Sorted only while searching; the web table wrote an expander column first.
const FORMAT: Format = Format {
    columns: &["created_at", "displayName", "type", "detail"],
    hideable: &["created_at", "displayName", "type", "detail"],
    sortable: &["created_at", "displayName", "type"],
    lead: Some("expander"),
    all_visibility: true,
    whole_widths: true,
    complete_order: true,
    page_size: true,
    reset_all: true,
    ..Format::DEFAULT
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Col {
    Date,
    Person,
    Type,
    Detail,
}

impl Col {
    pub const ALL: [Self; 4] = [Self::Date, Self::Person, Self::Type, Self::Detail];

    /// React's column id, which the saved layout uses.
    pub fn id(self) -> &'static str {
        match self {
            Self::Date => "created_at",
            Self::Person => "displayName",
            Self::Type => "type",
            Self::Detail => "detail",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|col| col.id() == id)
    }

    pub fn label(self) -> String {
        crate::i18n::display(match self {
            Self::Date => "table.feed.date",
            Self::Person => "table.feed.user",
            Self::Type => "table.feed.type",
            Self::Detail => "table.feed.detail",
        })
    }

    pub fn sortable(self) -> bool {
        self != Self::Detail
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableLayout {
    pub order: Vec<Col>,
    pub hidden: Vec<Col>,
    pub widths: Vec<(Col, f32)>,
    /// The sorted column and whether it runs downwards.
    pub sort: Option<(Col, bool)>,
    pub locked: bool,
    pub page_size: usize,
}

impl Default for TableLayout {
    fn default() -> Self {
        Self {
            order: Col::ALL.to_vec(),
            hidden: Vec::new(),
            widths: Vec::new(),
            sort: None,
            locked: false,
            page_size: 0,
        }
    }
}

impl TableLayout {
    pub fn parse(stored: Option<&str>) -> Self {
        Self::from_shared(&Layout::parse(&FORMAT, stored))
    }

    pub fn serialize(&self) -> String {
        self.shared().write(&FORMAT, None)
    }

    fn shared(&self) -> Layout {
        Layout {
            order: self.order.iter().map(|col| col.id().to_owned()).collect(),
            hidden: self.hidden.iter().map(|col| col.id().to_owned()).collect(),
            widths: self.widths.iter().map(|(col, width)| (col.id().to_owned(), *width)).collect(),
            sort: self.sort.map(|(col, desc)| (col.id().to_owned(), desc)),
            locked: self.locked,
            page_size: self.page_size,
        }
    }

    fn from_shared(layout: &Layout) -> Self {
        Self {
            order: layout.whole_order(&FORMAT).iter().filter_map(|id| Col::parse(id)).collect(),
            hidden: layout.hidden.iter().filter_map(|id| Col::parse(id)).collect(),
            widths: layout
                .widths
                .iter()
                .filter_map(|(id, width)| Some((Col::parse(id)?, *width)))
                .collect(),
            sort: layout.sort.as_ref().and_then(|(id, desc)| Some((Col::parse(id)?, *desc))),
            locked: layout.locked,
            page_size: layout.page_size,
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Layout)) {
        let mut layout = self.shared();
        change(&mut layout);
        *self = Self::from_shared(&layout);
    }

    pub fn visible(&self) -> impl Iterator<Item = Col> + '_ {
        self.order.iter().copied().filter(|col| !self.hidden.contains(col))
    }

    #[cfg(test)]
    pub fn toggle(&mut self, col: Col) {
        self.change(|layout| layout.toggle(&FORMAT, col.id()));
    }

    pub fn move_to(&mut self, col: Col, target: Col) {
        self.change(|layout| layout.move_to(&FORMAT, col.id(), target.id()));
    }

    pub fn set_width(&mut self, col: Col, width: f32) {
        self.change(|layout| layout.set_width(col.id(), width));
    }

    pub fn width(&self, col: Col) -> Option<f32> {
        self.widths.iter().find(|(entry, _)| *entry == col).map(|(_, width)| *width)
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

    fn layout(self, s: &State) -> Layout {
        s.features.feed.prefs.table.shared()
    }

    fn edit(self, s: &mut State, change: impl FnOnce(&mut Layout)) {
        let feed = &mut s.features.feed;
        let before = feed.prefs.table.sort;
        feed.prefs.table.change(change);
        if feed.prefs.table.sort != before {
            feed.table_page = 0;
        }
        super::prefs::save_table(s);
    }

    fn close(self, s: &mut State) {
        s.features.feed.menu = None;
    }

    fn sorts(self, s: &State, id: &str) -> bool {
        s.features.feed.main.query.is_search() && FORMAT.sortable.contains(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reacts_saved_layout_is_read_and_written_back() {
        let stored = r#"{"columnOrder":["expander","type","created_at"],"columnVisibility":{"detail":false},"sorting":[{"id":"type","desc":true}],"pageSize":50,"columnOrderLocked":true}"#;
        let layout = TableLayout::parse(Some(stored));
        assert_eq!(layout.order, [Col::Type, Col::Date, Col::Person, Col::Detail]);
        assert_eq!(layout.hidden, [Col::Detail]);
        assert_eq!(layout.sort, Some((Col::Type, true)));
        assert_eq!(TableLayout::parse(Some(&layout.serialize())), layout);
    }

    #[test]
    fn the_last_visible_column_stays() {
        let mut layout = TableLayout::default();
        for col in Col::ALL {
            layout.toggle(col);
        }
        assert_eq!(layout.visible().count(), 1);
    }
}
