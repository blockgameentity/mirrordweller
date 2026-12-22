//! The table's saved layout: which columns, in what order, sorted how.

use serde_json::{Value, json};

use crate::tablelayout;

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
        let value: Value = stored.and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
        let ids: Vec<String> = Col::ALL.iter().map(|col| col.id().to_owned()).collect();
        let mut order: Vec<Col> =
            tablelayout::sanitize_column_order(value.get("columnOrder"), &ids, &ids)
                .iter()
                .filter_map(|id| Col::parse(id))
                .collect();
        for col in Col::ALL {
            if !order.contains(&col) {
                order.push(col);
            }
        }
        let hidden = tablelayout::sanitize_column_visibility(value.get("columnVisibility"), &ids)
            .into_iter()
            .filter(|(_, visible)| !visible)
            .filter_map(|(id, _)| Col::parse(&id))
            .collect();
        let widths = tablelayout::sanitize_column_sizing(value.get("columnSizing"), &ids)
            .into_iter()
            .filter_map(|(id, width)| Some((Col::parse(&id)?, width as f32)))
            .collect();
        let sort = value
            .get("sorting")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find_map(|entry| {
                let col = Col::parse(entry.get("id")?.as_str()?)?;
                let desc = entry.get("desc").and_then(Value::as_bool).unwrap_or(false);
                col.sortable().then_some((col, desc))
            });
        Self {
            order,
            hidden,
            widths,
            sort,
            locked: value.get("columnOrderLocked").and_then(Value::as_bool).unwrap_or(false),
            page_size: value.get("pageSize").and_then(Value::as_u64).unwrap_or(0) as usize,
        }
    }

    pub fn serialize(&self) -> String {
        let order: Vec<&str> =
            std::iter::once("expander").chain(self.order.iter().map(|col| col.id())).collect();
        let visibility: serde_json::Map<String, Value> = Col::ALL
            .iter()
            .map(|col| (col.id().to_owned(), json!(!self.hidden.contains(col))))
            .collect();
        let sizing: serde_json::Map<String, Value> = self
            .widths
            .iter()
            .map(|(col, width)| (col.id().to_owned(), json!(width.round() as i64)))
            .collect();
        let sorting: Vec<Value> =
            self.sort.iter().map(|(col, desc)| json!({ "id": col.id(), "desc": desc })).collect();
        json!({
            "columnOrder": order,
            "columnVisibility": visibility,
            "columnSizing": sizing,
            "columnOrderLocked": self.locked,
            "sorting": sorting,
            "pageSize": self.page_size,
        })
        .to_string()
    }

    pub fn visible(&self) -> impl Iterator<Item = Col> + '_ {
        self.order.iter().copied().filter(|col| !self.hidden.contains(col))
    }

    pub fn toggle(&mut self, col: Col) {
        match self.hidden.iter().position(|entry| *entry == col) {
            Some(index) => {
                self.hidden.remove(index);
            }
            // A table with no columns cannot be brought back from its header.
            None if self.visible().count() > 1 => self.hidden.push(col),
            None => {}
        }
    }

    /// Moves a column one place left (`-1`) or right (`1`).
    pub fn shift(&mut self, col: Col, by: isize) {
        let Some(from) = self.order.iter().position(|entry| *entry == col) else {
            return;
        };
        let to = from.saturating_add_signed(by).min(self.order.len() - 1);
        self.order.swap(from, to);
    }

    pub fn move_to(&mut self, col: Col, target: Col) {
        let index = |wanted| self.order.iter().position(|entry| *entry == wanted);
        if let (Some(from), Some(to)) = (index(col), index(target)) {
            self.order.remove(from);
            self.order.insert(to, col);
        }
    }

    pub fn set_width(&mut self, col: Col, width: f32) {
        match self.widths.iter_mut().find(|(entry, _)| *entry == col) {
            Some(entry) => entry.1 = width,
            None => self.widths.push((col, width)),
        }
    }

    pub fn width(&self, col: Col) -> Option<f32> {
        self.widths.iter().find(|(entry, _)| *entry == col).map(|(_, width)| *width)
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
