use super::*;

/// The theme colour swatches: every colour the web settings page offers, with
/// the current one marked.
pub(crate) fn theme_swatches(s: &State, p: &theme::Palette) -> El {
    let mut list = row().key("theme-swatches").w_full().gap(space::S2);
    for (key, label, swatch) in crate::themes::theme_colors() {
        let active = s.theme_color == key;
        list = list.child(
            el()
                .key(format!("theme-swatch-{key}"))
                .role("button")
                .label(label.to_owned())
                .checked(active)
                .focusable(true)
                .size(28.0, 28.0)
                .radius(radius::SM)
                .fill(if active { p.accent } else { p.theme.control_off })
                .border(1.0, p.theme.card_border)
                .on_press(move |s: &mut State| s.set_theme_color(key))
                .child(
                    text(swatch.to_owned())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    list
}

/// One switch per status-bar segment, exactly the visibility record the status
/// bar reads.
pub(crate) fn status_bar_toggles(s: &State, p: &theme::Palette) -> El {
    use crate::statusbar::Segment;
    let mut list = col().key("status-bar-toggles").w_full().gap(2.0);
    for segment in Segment::ALL {
        let visible = s.status_bar.is_visible(segment);
        list = list.child(
            el()
                .key(format!("status-toggle-{}", segment.key()))
                .role("switch")
                .label(segment.key().to_owned())
                .checked(visible)
                .focusable(true)
                .w_full()
                .h(24.0)
                .px(space::S2)
                .radius(radius::SM)
                .fill(if visible { p.theme.hover } else { p.theme.card })
                .border(1.0, p.theme.separator)
                .on_press(move |s: &mut State| s.status_bar.set(segment, !visible))
                .child(
                    text(format!(
                        "{} {}",
                        if visible { "[x]" } else { "[ ]" },
                        segment.key()
                    ))
                    .font(type_::LABEL)
                    .color(p.theme.text),
                ),
        );
    }
    list
}

/// The moderation table, built from the ported column ids and the ported sort.
pub(crate) fn moderation_table(s: &State, p: &theme::Palette) -> El {
    use crate::components::{Cell, TableData, table};
    use crate::moderation;

    let columns: Vec<String> = moderation::COLUMN_IDS
        .iter()
        .filter(|id| **id != "spacer" && **id != "trailing")
        .map(|id| (*id).to_owned())
        .collect();
    let rows: Vec<Vec<Cell>> = s
        .moderation_rows
        .iter()
        .map(|entry| {
            let row = &entry.row;
            vec![
                Cell {
                    column: "created".into(),
                    text: row.created.clone(),
                    numeric: false,
                },
                Cell {
                    column: "type".into(),
                    text: moderation::type_label(&row.moderation_type, |_| None),
                    numeric: false,
                },
                Cell {
                    column: "sourceDisplayName".into(),
                    text: row.source_display_name.clone(),
                    numeric: false,
                },
                Cell {
                    column: "targetDisplayName".into(),
                    text: row.target_display_name.clone(),
                    numeric: false,
                },
                Cell {
                    column: "action".into(),
                    text: String::new(),
                    numeric: false,
                },
            ]
        })
        .collect();
    let data = TableData {
        columns,
        rows,
        selected: None,
        sortable: Vec::new(),
        sorted_by: None,
            on_row_press: None,
        on_sort: None,
    };
    table(p, "moderation-table", &data, &[], "No moderation records")
}


