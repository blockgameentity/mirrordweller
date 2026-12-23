//! A table's saved layout: which columns show, their order and widths, the
//! sorting and the order lock, read and written in the shape React's tables
//! store. [`kit`] keeps it for a `rune-kit` table; [`menu`] is the column menu.

pub mod kit;
pub mod menu;
#[cfg(test)]
mod tests;

use serde_json::{Map, Value, json};

/// How one table's columns behave and how its stored entry is written.
pub struct Format {
    /// Every column, in the declared order.
    pub columns: &'static [&'static str],
    pub hideable: &'static [&'static str],
    pub sortable: &'static [&'static str],
    /// Columns that keep the left and the right edge.
    pub first: &'static [&'static str],
    pub last: &'static [&'static str],
    /// The sorting when nothing else was chosen; `None` is the order received.
    pub default_sort: Option<(&'static str, bool)>,
    /// Columns that are hidden until someone shows them.
    pub default_hidden: &'static [&'static str],
    /// Ids the web build once used: (column, old id).
    pub aliases: &'static [(&'static str, &'static str)],
    /// A column only the web table has, written before the others.
    pub lead: Option<&'static str>,
    /// Writes a flag for every hideable column, not only the hidden ones.
    pub all_visibility: bool,
    /// Writes widths as integers rather than floats.
    pub whole_widths: bool,
    /// Whether the column order can be locked (and the lock is written).
    pub lockable: bool,
    /// Writes the order with every column, pinned ones at their edges.
    pub complete_order: bool,
    /// Keeps what else is in the stored entry.
    pub merge: bool,
    pub page_size: bool,
    /// Resetting also clears the sorting and the lock.
    pub reset_all: bool,
}

impl Format {
    pub const DEFAULT: Self = Self {
        columns: &[],
        hideable: &[],
        sortable: &[],
        first: &[],
        last: &[],
        default_sort: None,
        default_hidden: &[],
        aliases: &[],
        lead: None,
        all_visibility: false,
        whole_widths: false,
        lockable: true,
        complete_order: false,
        merge: false,
        page_size: false,
        reset_all: false,
    };

    #[must_use]
    pub fn movable(&self, id: &str) -> bool {
        !self.first.contains(&id) && !self.last.contains(&id)
    }

    fn known(&self, id: &str) -> Option<&'static str> {
        self.columns.iter().copied().find(|known| *known == id)
    }

    /// `wanted` made whole: pinned columns at the edges, nothing lost.
    #[must_use]
    pub fn whole_order<'a>(&self, wanted: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let mut middle: Vec<&str> = Vec::new();
        for id in wanted.into_iter().chain(self.columns.iter().copied()) {
            if self.known(id).is_some() && self.movable(id) && !middle.contains(&id) {
                middle.push(id);
            }
        }
        let pinned = |edge: &'static [&'static str]| edge.iter().copied();
        pinned(self.first).chain(middle).chain(pinned(self.last)).map(str::to_owned).collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    /// Empty while nobody has ordered the columns.
    pub order: Vec<String>,
    pub hidden: Vec<String>,
    pub widths: Vec<(String, f32)>,
    /// The sorted column and whether it descends.
    pub sort: Option<(String, bool)>,
    pub locked: bool,
    /// Zero until the preference or the saved entry chooses one.
    pub page_size: usize,
}

impl Layout {
    #[must_use]
    pub fn fresh(format: &Format) -> Self {
        Self {
            hidden: format.default_hidden.iter().map(|id| (*id).to_owned()).collect(),
            sort: format.default_sort.map(|(id, desc)| (id.to_owned(), desc)),
            ..Self::default()
        }
    }

    /// Reads a stored entry; anything unknown or missing keeps its default.
    #[must_use]
    pub fn parse(format: &Format, stored: Option<&str>) -> Self {
        let value: Value = stored.and_then(|raw| serde_json::from_str(raw).ok()).unwrap_or_default();
        let mut layout = Self::fresh(format);
        let saved = value["columnOrder"].as_array().into_iter().flatten().filter_map(Value::as_str);
        let saved: Vec<&str> = saved.filter(|id| format.known(id).is_some()).collect();
        if !saved.is_empty() {
            layout.order = format.whole_order(saved);
        }
        for id in format.hideable.iter().copied() {
            let old = format.aliases.iter().filter(|(column, _)| *column == id).map(|(_, old)| *old);
            let shown = std::iter::once(id)
                .chain(old)
                .find_map(|id| value["columnVisibility"][id].as_bool());
            if let Some(shown) = shown {
                layout.set_hidden(id, !shown);
            }
        }
        for id in format.columns.iter().copied() {
            let width = &value["columnSizing"][id];
            let width = width.as_f64().or_else(|| width.as_str()?.trim().parse().ok());
            if let Some(width) = width.filter(|width| width.is_finite() && *width > 0.0) {
                layout.set_width(id, width as f32);
            }
        }
        let sort = value["sorting"].as_array().into_iter().flatten().find_map(|entry| {
            let id = entry["id"].as_str().filter(|id| format.sortable.contains(id))?;
            Some((id.to_owned(), entry["desc"].as_bool() == Some(true)))
        });
        if sort.is_some() {
            layout.sort = sort;
        }
        layout.locked = format.lockable && value["columnOrderLocked"].as_bool() == Some(true);
        let size = &value["pageSize"];
        let size = size.as_u64().or_else(|| size.as_str()?.parse().ok());
        layout.page_size = size.map_or(0, |size| size as usize);
        layout
    }

    /// The text to store. `stored` is what is there now, for tables that keep
    /// the rest of the entry.
    #[must_use]
    pub fn write(&self, format: &Format, stored: Option<&str>) -> String {
        let mut value: Value = stored
            .filter(|_| format.merge)
            .and_then(|raw| serde_json::from_str(raw).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}));
        let order = if format.complete_order { self.whole_order(format) } else { self.order.clone() };
        let order: Vec<&str> =
            format.lead.into_iter().chain(order.iter().map(String::as_str)).collect();
        let visibility: Map<String, Value> = format
            .hideable
            .iter()
            .filter(|id| format.all_visibility || self.is_hidden(id))
            .map(|id| ((*id).to_owned(), Value::Bool(!self.is_hidden(id))))
            .collect();
        let sizing: Map<String, Value> = self
            .widths
            .iter()
            .map(|(id, width)| {
                let width = width.round();
                let width = if format.whole_widths { json!(width as i64) } else { json!(width) };
                (id.clone(), width)
            })
            .collect();
        let sorting: Vec<Value> =
            self.sort.iter().map(|(id, desc)| json!({ "id": id, "desc": desc })).collect();
        value["columnOrder"] = json!(order);
        value["columnVisibility"] = Value::Object(visibility);
        value["columnSizing"] = Value::Object(sizing);
        value["sorting"] = json!(sorting);
        if format.lockable {
            value["columnOrderLocked"] = json!(self.locked);
        }
        // Merged entries keep their page size while none was chosen.
        if format.page_size && (self.page_size > 0 || !format.merge) {
            value["pageSize"] = json!(self.page_size);
        }
        value.to_string()
    }

    #[must_use]
    pub fn whole_order(&self, format: &Format) -> Vec<String> {
        format.whole_order(self.order.iter().map(String::as_str))
    }

    #[must_use]
    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.iter().any(|hidden| hidden == id)
    }

    /// The shown columns, left to right.
    #[must_use]
    pub fn visible(&self, format: &Format) -> Vec<String> {
        self.whole_order(format).into_iter().filter(|id| !self.is_hidden(id)).collect()
    }

    fn set_hidden(&mut self, id: &str, hidden: bool) {
        match (hidden, self.hidden.iter().position(|it| it == id)) {
            (true, None) => self.hidden.push(id.to_owned()),
            (false, Some(at)) => {
                self.hidden.remove(at);
            }
            _ => {}
        }
    }

    /// Shows or hides a column; the last one stays.
    pub fn toggle(&mut self, format: &Format, id: &str) {
        let hidden = self.is_hidden(id);
        if hidden || self.visible(format).len() > 1 {
            self.set_hidden(id, !hidden);
        }
    }

    #[must_use]
    pub fn width(&self, id: &str) -> Option<f32> {
        self.widths.iter().find(|(it, _)| it == id).map(|(_, width)| *width)
    }

    pub fn set_width(&mut self, id: &str, width: f32) {
        match self.widths.iter_mut().find(|(it, _)| it == id) {
            Some(entry) => entry.1 = width,
            None => self.widths.push((id.to_owned(), width)),
        }
    }

    /// Puts `id` where `target` is.
    pub fn move_to(&mut self, format: &Format, id: &str, target: &str) {
        let mut order = self.whole_order(format);
        let from = order.iter().position(|it| it == id);
        let to = order.iter().position(|it| it == target);
        if let (Some(from), Some(to)) = (from, to) {
            let moved = order.remove(from);
            order.insert(to, moved);
            self.order = order;
        }
    }

    /// The nearest shown column that can trade places with `id` on that side.
    #[must_use]
    pub fn neighbour(&self, format: &Format, id: &str, step: isize) -> Option<String> {
        if !format.movable(id) {
            return None;
        }
        let shown: Vec<String> = self.visible(format);
        let at = shown.iter().position(|it| it == id)?.checked_add_signed(step)?;
        shown.get(at).filter(|other| format.movable(other)).cloned()
    }

    /// Moves a column past its neighbour on screen.
    pub fn shift(&mut self, format: &Format, id: &str, step: isize) {
        if let Some(target) = self.neighbour(format, id, step) {
            self.move_to(format, id, &target);
        }
    }

    pub fn reset(&mut self, format: &Format) {
        let fresh = Self::fresh(format);
        self.order = fresh.order;
        self.hidden = fresh.hidden;
        self.widths = fresh.widths;
        if format.reset_all {
            self.sort = fresh.sort;
            self.locked = fresh.locked;
        }
    }
}
