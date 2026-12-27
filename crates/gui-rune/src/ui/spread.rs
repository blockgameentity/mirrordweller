//! What the columns of a table do with the room of a very wide window.

use rune_kit::TableColumn;

/// From this page width on the columns grow together.
pub const SPREAD_FROM: f32 = 2120.0;
/// How wide a column is for every share of the free room it takes.
const SHARE: f32 = 220.0;
/// A narrower column holds an icon, a number or a check, and stays as it is.
const GROWS_FROM: f32 = 100.0;

/// Gives a column its share of the free room, so names do not stand alone at one end.
pub fn spread(column: TableColumn) -> TableColumn {
    match column.fixed_width() {
        Some(width) if width >= GROWS_FROM => column.flex(width / SHARE),
        _ => column,
    }
}
