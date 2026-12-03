use super::*;

pub fn gallery(s: &State, p: &Palette) -> Vec<El> {
    let density = crate::gallery::sanitize_tab(Some(s.gallery_tab));
    let config = crate::inventory::density_config(crate::inventory::sanitize_density(Some(&s.gallery_density)));
    let mut tabs = row().key("gallery-tabs").w_full().gap(space::S2);
    for tab in crate::gallery::Tab::ORDER {
        tabs = tabs.child(
            el()
                .key(format!("gallery-tab-{}", tab.key()))
                .role("tab")
                .label(tab.key().to_owned())
                .checked(density == tab)
                .focusable(true)
                .padding(space::S1)
                .radius(radius::SM)
                .fill(if density == tab { p.theme.hover } else { p.theme.card })
                .border(1.0, p.theme.separator)
                .on_press(move |s: &mut State| s.gallery_tab = tab.key())
                .child(
                    text(tab.key().to_owned())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    let mut tiles = col().key("gallery-tiles").w_full().gap(1.0);
    for tile in &s.gallery_rows {
        tiles = tiles.child(
            row()
                .key(format!("gallery-tile-{}", tile.id))
                .w_full()
                .h(32.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .child(
                    text(tile.name.clone())
                        .font(type_::LABEL)
                        .color(p.theme.text),
                )
                .child(
                    text(crate::bytes::format_bytes(tile.size))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    vec![
        tabs,
        row()
            .key("gallery-summary")
            .w_full()
            .child(
                text(format!(
                    "{} files · min tile {}px",
                    s.gallery_rows.len(),
                    config.file_tile_min_width
                ))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
            ),
        tiles,
    ]
}

pub fn inventory(s: &State, p: &Palette) -> Vec<El> {
    let mut categories = row().key("inventory-categories").w_full().gap(space::S2);
    for category in crate::inventory::CATEGORIES {
        categories = categories.child(
            el()
                .key(format!("inventory-category-{}", category.key))
                .role("tab")
                .label(crate::i18n::display(category.label_key))
                .checked(s.inventory_category == category.key)
                .focusable(true)
                .padding(space::S1)
                .radius(radius::SM)
                .fill(if s.inventory_category == category.key {
                    p.theme.hover
                } else {
                    p.theme.card
                })
                .border(1.0, p.theme.separator)
                .on_press(move |s: &mut State| s.inventory_category = category.key)
                .child(
                    text(format!("{} ({})", category.key, category.tabs.len()))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    let mut tabs = row().key("inventory-tabs").w_full().gap(space::S2);
    if let Some(category) = crate::inventory::category(s.inventory_category) {
        for tab in category.tabs {
            let active = s.inventory_tab == tab.key;
            tabs = tabs.child(
                el()
                    .key(format!("inventory-tab-{}", tab.key))
                    .role("tab")
                    .label(crate::i18n::display(tab.label_key))
                    .checked(active)
                    .focusable(true)
                    .padding(space::S1)
                    .radius(radius::SM)
                    .fill(if active { p.theme.hover } else { p.theme.card })
                    .border(1.0, p.theme.separator)
                    .on_press(move |s: &mut State| s.inventory_tab = tab.key)
                    .child(
                        text(tab.key.to_owned())
                            .font(type_::MONO_CAPTION)
                            .color(p.theme.text_secondary),
                    ),
            );
        }
    }
    vec![
        categories,
        tabs,
        table_of(
            p,
            "inventory-table",
            &[
                ("name", "table.import.name"),
                ("author", "table.import.author"),
                ("action", "table.import.action"),
            ],
            &s.inventory_rows,
            "table.empty.no_rows_yet",
        ),
    ]
}

pub fn screenshot_metadata(s: &State, p: &Palette) -> Vec<El> {
    let marks = crate::inventory::timeline_marks(&s.screenshot_timeline);
    let mut list = col().key("screenshot-timeline").w_full().gap(1.0);
    for mark in &marks {
        list = list.child(
            row()
                .key(format!("screenshot-mark-{}", mark.month_key))
                .w_full()
                .h(24.0)
                .px(space::S2)
                .items_center()
                .child(
                    text(format!("{} · {}", mark.month_key, mark.year))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    let mut grid = col().key("screenshot-grid").w_full().gap(1.0);
    for file in &s.screenshot_rows {
        grid = grid.child(
            row()
                .key(format!("screenshot-{}", file.id))
                .w_full()
                .h(28.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .child(
                    text(file.name.clone())
                        .font(type_::LABEL)
                        .color(p.theme.text),
                )
                .child(
                    text(crate::statusbar::format_status_date(Some(&file.created)))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    vec![
        row()
            .key("screenshot-summary")
            .w_full()
            .child(
                text(format!("{} marks · {} files", marks.len(), s.screenshot_rows.len()))
                    .font(type_::MONO_CAPTION)
                    .color(p.theme.text_secondary),
            ),
        list,
        grid,
    ]
}
