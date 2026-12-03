use super::*;

/// The page body, in the order `FavoriteImportPage.tsx` renders it.
#[must_use]
pub fn page(s: &crate::State, p: &Palette) -> Vec<El> {
    let store = &s.favorite_import;
    if !store.open {
        return vec![crate::components::card(
            p,
            "favorite-import-closed",
            "No import in progress",
            "Open a favorites page and choose Import",
        )];
    }
    let kind = store.kind;
    let mut busy = row().key("favorite-import-progress").w_full().gap(space::S2);
    if store.loading {
        let total = store.progress_total.max(store.import_progress_total);
        let done = if store.progress_total > 0 {
            store.progress
        } else {
            store.import_progress
        };
        let phase = if store.progress_total > 0 {
            "Processing"
        } else {
            "Importing"
        };
        busy = busy
            .child(label(p, &format!("favorite-import-status-{}", phase.to_lowercase()), phase))
            .child(
                el()
                    .key("favorite-import-progress-track")
                    .h(4.0)
                    .grow(1.0)
                    .radius(2.0)
                    .fill(p.theme.control_off)
                    .child(
                        el()
                            .key("favorite-import-progress-bar")
                            .h(4.0)
                            .w(if total == 0 {
                                0.0
                            } else {
                                200.0 * done as f32 / total as f32
                            })
                            .radius(2.0)
                            .fill(p.accent),
                    ),
            )
            .child(label(p, "favorite-import-progress-value", &format!("{done}/{total}")));
    }

    let detected = extract_ids(kind, &store.input.text).len();
    let mut rows_tbl = col().key("favorite-import-rows").w_full().gap(1.0);
    let mut head = row()
        .key("favorite-import-rows-header")
        .w_full()
        .h(30.0)
        .px(space::S2)
        .gap(space::S2)
        .border(1.0, p.theme.separator);
    for column in ["image", "name", "detail", "actions"] {
        head = head.child(
            el()
                .key(format!("favorite-import-head-{column}"))
                .grow(1.0)
                .child(label(p, &format!("favorite-import-head-{column}-label"), column)),
        );
    }
    rows_tbl = rows_tbl.child(head);
    for row_entry in &store.rows {
        let id = row_entry.id.clone();
        let remove_id = id.clone();
        rows_tbl = rows_tbl.child(
            row()
                .key(format!("favorite-import-row-{id}"))
                .role("row")
                .w_full()
                .h(40.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .child(
                    el()
                        .key(format!("favorite-import-image-{id}"))
                        .size(28.0, 28.0)
                        .radius(radius::SM)
                        .fill(p.theme.control_off),
                )
                .child(
                    col()
                        .grow(1.0)
                        .child(
                            text(if row_entry.name.is_empty() {
                                id.clone()
                            } else {
                                row_entry.name.clone()
                            })
                            .key(format!("favorite-import-name-{id}"))
                            .font(type_::BODY)
                            .color(p.theme.text),
                        )
                        .child(label(p, &format!("favorite-import-detail-{id}"), &row_entry.detail)),
                )
                .child(
                    text("Exclude".to_owned())
                        .key(format!("favorite-import-exclude-{id}"))
                        .role("button")
                        .label("Exclude".to_owned())
                        .focusable(true)
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary)
                        .on_press(move |s: &mut crate::State| s.favorite_import.remove_row(&remove_id)),
                ),
        );
    }
    if store.rows.is_empty() {
        rows_tbl = rows_tbl.child(crate::components::empty_state(
            p,
            "favorite-import-empty",
            &format!("No {}s processed yet", kind.label().to_lowercase()),
        ));
    }

    let mut targets = col().key("favorite-import-targets").w_full().gap(space::S1);
    targets = targets.child(label(p, "favorite-import-target-label", "Import to"));
    let mut local = row().key("favorite-import-local").gap(space::S1).items_center();
    for group in &s.favorite_local_groups {
        let selected = store.local_group_id == group.id;
        let group_id = group.id.clone();
        local = local.child(
            text(group.name.clone())
                .key(format!("favorite-import-local-group-{}", group.id))
                .role("button")
                .label(group.name.clone())
                .checked(selected)
                .focusable(true)
                .font(type_::LABEL)
                .color(if selected { p.accent } else { p.theme.text_secondary })
                .on_press(move |s: &mut crate::State| {
                    s.favorite_import.set_local_group_id(&group_id);
                }),
        );
    }
    targets = targets.child(local);
    let mut remote_groups = row().key("favorite-import-remote").gap(space::S1).items_center();
    for group in &s.favorite_remote_groups {
        let selected = store.remote_group_name == group.name;
        let name = group.name.clone();
        remote_groups = remote_groups.child(
            text(group.name.clone())
                .key(format!("favorite-import-remote-group-{}", group.name))
                .role("button")
                .label(group.name.clone())
                .checked(selected)
                .focusable(true)
                .font(type_::LABEL)
                .color(if selected { p.accent } else { p.theme.text_secondary })
                .on_press(move |s: &mut crate::State| {
                    s.favorite_import.set_remote_group_name(&name);
                }),
        );
    }
    targets = targets.child(remote_groups);

    let mut actions = row().key("favorite-import-actions").w_full().gap(space::S2).items_center();
    actions = actions.child(
        text("Clear table".to_owned())
            .key("favorite-import-clear")
            .role("button")
            .label("Clear table".to_owned())
            .focusable(!store.loading)
            .font(type_::LABEL)
            .color(p.theme.text_secondary)
            .on_press(|s: &mut crate::State| s.favorite_import.clear_rows()),
    );
    let can_import = store.can_import(&s.favorite_remote_groups);
    let mut import = button(
        p,
        "favorite-import-submit",
        &format!("Import {}", kind.label()),
        can_import,
    );
    if can_import {
        import = import.on_press(|s: &mut crate::State| {
            let target = s.favorite_import.target(&s.favorite_remote_groups);
            let Some(target) = target else {
                return;
            };
            let ids: Vec<String> = s.favorite_import.rows.iter().map(|row| row.id.clone()).collect();
            s.favorite_import.set_import_progress(0, ids.len() as u32);
            let group = match &target {
                Target::Remote { group, .. } => group.clone(),
                Target::Local { group } => group.clone(),
            };
            s.favorite_import.rows.clear();
            s.last_notice = Some(format!("Imported {} into {group}", ids.len()));
        });
    }
    actions = actions.child(import);

    let mut body = col()
        .key("favorite-import-page")
        .w_full()
        .gap(space::S2)
        .padding(space::S3)
        .fill(p.theme.bg);
    body = body
        .child(
            text(format!("Import {}", kind.label()))
                .key("favorite-import-title")
                .font(type_::TITLE)
                .color(p.theme.text),
        )
        .child(label(
            p,
            "favorite-import-description",
            "Paste exported ids, process the list, then import to a VRChat or local favorite group",
        ))
        .child(
            text_input(&store.input, TextStyle::new(13.0, 400.0))
                .key("favorite-import-input")
                .w_full()
                .h(120.0)
                .padding(space::S2)
                .radius(radius::SM)
                .fill(p.theme.card)
                .color(p.theme.text)
                .placeholder("Paste ids".to_owned(), p.theme.text_secondary)
                .on_edit(|s: &mut crate::State| &mut s.favorite_import.input),
        )
        .child(label(
            p,
            "favorite-import-detected",
            &format!("{detected} detected"),
        ))
        .child(
            row()
                .key("favorite-import-toolbar")
                .w_full()
                .gap(space::S2)
                .items_center()
                .child(
                    text("Process list".to_owned())
                        .key("favorite-import-process")
                        .role("button")
                        .label("Process list".to_owned())
                        .focusable(true)
                        .font(type_::BODY)
                        .color(p.theme.text)
                        .on_press(|s: &mut crate::State| {
                            let ids = s.favorite_import.pending_ids();
                            for id in ids {
                                s.favorite_import.add_row(Row {
                                    id: id.clone(),
                                    name: id,
                                    detail: String::new(),
                                });
                            }
                        }),
                )
                .child(
                    text("Clear errors".to_owned())
                        .key("favorite-import-clear-errors")
                        .role("button")
                        .label("Clear errors".to_owned())
                        .focusable(!store.errors.is_empty())
                        .font(type_::LABEL)
                        .color(p.theme.text_secondary)
                        .on_press(|s: &mut crate::State| s.favorite_import.errors.clear()),
                ),
        );
    if store.loading {
        body = body.child(busy);
    }
    body = body.child(rows_tbl);
    if !store.errors.is_empty() {
        body = body.child(
            col()
                .key("favorite-import-errors")
                .w_full()
                .padding(space::S2)
                .radius(radius::SM)
                .fill(p.theme.card)
                .border(1.0, p.accent)
                .child(
                    text(store.errors.trim_end().to_owned())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text),
                ),
        );
    }
    vec![body.child(targets).child(actions)]
}

#[cfg(test)]
#[path = "favoriteimport_tests.rs"]
mod tests;
