//! The import page: the box of ids, the table of what was found, and where it goes.

use rune::{El, SurfaceFit, TextEdit, col, el, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem,
    TextArea,
};

use super::{
    Import, Row, can_import, cancel, choose_file, import, process, remote_groups, set_kind,
    set_location,
};
use crate::entitydialog;
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

const GROUPS: &str = "favorite-import-group";
const ABOUT: &str = "description.paste_exported_ids_process_the_list_then_import_to_a_vrchat_or_local_favorite_group";
/// From this width the box sits beside the table.
const BESIDE: f32 = 720.0;
const ROW: f32 = 52.0;

fn word(key: &str) -> String {
    i18n::display(&format!("dialog.favorite_import.{key}"))
}

fn small(label: String, variant: ButtonVariant) -> Button {
    Button::new(label).variant(variant).control_size(ControlSize::Small)
}

fn kinds(state: &Import, k: &Kit) -> El {
    let chips = [
        (Kind::World, "app.routes.favorite_worlds"),
        (Kind::Avatar, "app.routes.favorite_avatars"),
        (Kind::Friend, "app.routes.favorite_friends"),
    ]
    .into_iter()
    .map(|(kind, label)| {
        ui::chip(
            k,
            &format!("import-kind-{}", kind.key()),
            &i18n::display(label),
            state.kind == kind,
            move |s, _tx| set_kind(s, kind),
        )
    });
    ui::chip_bar("import-kinds", chips)
}

fn source(state: &Import, k: &Kit, beside: bool) -> El {
    let area = TextArea::new(&state.input)
        .label(word("placeholder.paste_ids"))
        .placeholder(word("placeholder.paste_ids"))
        .width(None);
    let area = if beside { area.rows(10) } else { area.auto_grow(2, 3) };
    let area = area
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.tools.import.input })
        .build(k)
        .key("import-ids")
        .w_full();

    let detected = state.pending().len();
    let busy = state.run.is_some();
    let count = i18n::display_with(
        "dialog.favorite_import.dynamic.detected_count",
        &[("count", &detected.to_string())],
    );
    let mut bar = row()
        .key("import-source-bar")
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text(if busy { String::new() } else { count })
                .font(crate::ui::small_print(k))
                .color(k.c.text_muted)
                .grow(1.0)
                .wrap(),
        )
        .child(
            small(i18n::t("ui.tools.import.from_file", "From file…"), ButtonVariant::Neutral)
                .disabled(busy)
                .on_press_tx(choose_file)
                .build(k)
                .key("import-file"),
        );
    bar = if busy {
        bar.child(
            small(i18n::display("common.actions.cancel"), ButtonVariant::Neutral)
                .on_press(cancel)
                .build(k)
                .key("import-cancel"),
        )
    } else {
        bar.child(
            small(word("label.process_list"), ButtonVariant::Contrast)
                .disabled(detected == 0)
                .on_press(process)
                .build(k)
                .key("import-process"),
        )
    };

    let mut column = col().key("import-source").w_full().gap(8.0).child(area).child(bar);
    if let Some(run) = &state.run {
        let phase = word(match run.operation {
            super::Operation::Hydrate => "status.processing",
            super::Operation::Import => "status.importing",
        });
        let done = if run.total == 0 { 0.0 } else { run.processed as f32 / run.total as f32 };
        let track = row()
            .w_full()
            .h(4.0)
            .radius(2.0)
            .fill(k.c.surface_raised)
            .child(el().h(4.0).grow(done.max(0.001)).radius(2.0).fill(k.c.text_accent))
            .child(el().h(4.0).grow(1.001 - done));
        column = column.child(
            col()
                .key("import-progress")
                .w_full()
                .gap(4.0)
                .child(
                    text(format!("{phase} {} / {}", run.processed, run.total))
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                )
                .child(track),
        );
    }
    if !state.errors.is_empty() {
        let clear = small(word("action.clear_errors"), ButtonVariant::Neutral)
            .on_press(|s: &mut State| s.features.tools.import.errors.clear())
            .build(k)
            .key("import-clear-errors");
        column = column.child(
            col()
                .key("import-errors")
                .w_full()
                .gap(4.0)
                .child(row().child(clear))
                .child(
                    col()
                        .key("import-errors-text")
                        .w_full()
                        .max_h(if beside { 160.0 } else { 56.0 })
                        .padding(8.0)
                        .radius(8.0)
                        .border(1.0, k.c.border_muted)
                        .scroll(rune::ScrollSpec::default())
                        .child(
                            text(state.errors.trim_end().to_owned())
                                .font(crate::ui::small_print(k))
                                .color(k.c.danger.fg)
                                .wrap()
                                .w_full(),
                        ),
                ),
        );
    }
    column
}

fn open_row(kind: Kind) -> entitydialog::Kind {
    match kind {
        Kind::Friend => entitydialog::Kind::User,
        Kind::World => entitydialog::Kind::World,
        Kind::Avatar => entitydialog::Kind::Avatar,
    }
}

fn found(s: &State, k: &Kit, kind: Kind, item: &Row) -> El {
    let picture = match s.ui.images.get(&s.backend, &item.image, 40.0) {
        Some(pixels) => el().size(40.0, 40.0).clip_rounded(6.0).pixels_fit(&pixels, SurfaceFit::Fill),
        None => el()
            .size(40.0, 40.0)
            .radius(6.0)
            .fill(k.c.surface_raised)
            .center()
            .child(icon(&icons::IMAGE, 16.0).color(k.c.icon_faint)),
    };
    let detail = if item.detail.is_empty() {
        item.id.clone()
    } else {
        format!("{} · {}", item.detail, item.id)
    };
    let (opened, title, removed) = (item.id.clone(), item.name.clone(), item.id.clone());
    let exclude = word("action.exclude");
    row()
        .w_full()
        .h(ROW)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .child(picture.shrink())
        .child(
            col()
                .key("words")
                .role("button")
                .label(format!("{} {}", i18n::display("common.actions.open"), item.name))
                .grow(1.0)
                .min_w(0.0)
                .radius(6.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| {
                    crate::shell::inspect(s, open_row(kind), &opened, &title, tx);
                })
                .child(text(item.name.clone()).font(k.ty.ui).color(k.c.text_base).truncate())
                .child(text(detail).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
        .child(
            IconButton::new(&icons::X)
                .variant(IconButtonVariant::GhostMuted)
                .label(exclude.clone())
                .help(exclude)
                .on_press(move |s: &mut State| {
                    s.features.tools.import.rows.retain(|row| row.id != removed);
                })
                .build(k)
                .key("exclude"),
        )
}

fn table(state: &Import, k: &Kit) -> El {
    if state.rows.is_empty() {
        let title = word(&format!("empty.{}", state.kind.key()));
        return ui::empty(k, &icons::DOWNLOAD, &title, &word(ABOUT), None);
    }
    let kit = k.clone();
    let kind = state.kind;
    ui::rows(
        "import-rows",
        state.rows.len(),
        ROW,
        |s, index| {
            s.features.tools.import.rows.get(index).map_or("", |row| row.id.as_str()).into()
        },
        move |s, index| match s.features.tools.import.rows.get(index) {
            Some(item) => found(s, &kit, kind, item),
            None => el(),
        },
    )
}

fn group_menu(s: &State, state: &Import, k: &Kit, layer: &mut Vec<El>) -> El {
    let open = s.ui.is_open(GROUPS);
    let chosen = if state.local {
        state
            .local_groups
            .iter()
            .find(|(id, _)| Some(*id) == state.local_group)
            .map(|(_, name)| name.clone())
    } else {
        remote_groups(s)
            .iter()
            .find(|group| group.name == state.remote_group)
            .map(|group| group.display_name.clone())
    };
    let color = if chosen.is_some() { k.c.text_base } else { k.c.text_muted };
    let shown = chosen.unwrap_or_else(|| word("label.select_group"));
    // Drawn as the other drop-downs; those have no groups that are full.
    let trigger = row()
        .key(GROUPS)
        .role("combobox")
        .label(shown.clone())
        .w(200.0)
        .h(28.0)
        .pl(8.0)
        .pr(6.0)
        .gap(8.0)
        .items_center()
        .radius(k.radius.md)
        .fill(k.c.bg_base)
        .border(1.0, k.c.border_base)
        .hover_fill(k.c.hover)
        .on_press(|s: &mut State| s.ui.toggle(GROUPS))
        .child(text(shown).font(k.ty.ui_compact).color(color).truncate().grow(1.0).w(0.0))
        .child(icon(&icons::CHEVRON_DOWN, 14.0).color(k.c.icon_muted));
    let mut menu = Menu::new("favorite-import-group-menu")
        .trigger(trigger)
        .open(open)
        .on_close(|s: &mut State| s.ui.open = None);
    if open && state.local {
        for (id, name) in &state.local_groups {
            let id = *id;
            menu = menu.item(
                MenuItem::new(name.clone())
                    .key(format!("local-{id}"))
                    .checked(state.local_group == Some(id))
                    .on_select_tx(move |s: &mut State, _tx| {
                        s.ui.open = None;
                        s.features.tools.import.local_group = Some(id);
                    }),
            );
        }
    } else if open {
        for group in remote_groups(s) {
            let name = group.name.clone();
            let shown = if group.display_name.is_empty() { &group.name } else { &group.display_name };
            menu = menu.item(
                MenuItem::new(format!("{shown} ({}/{})", group.count, group.capacity))
                    .key(group.key.clone())
                    .checked(state.remote_group == group.name)
                    .disabled(group.capacity > 0 && group.count >= group.capacity)
                    .on_select_tx(move |s: &mut State, _tx| {
                        s.ui.open = None;
                        s.features.tools.import.remote_group = name.clone();
                    }),
            );
        }
    }
    let none = if state.local {
        state.local_groups.is_empty()
    } else {
        remote_groups(s).is_empty()
    };
    if open && none {
        let words = i18n::t("ui.tools.import.no_groups", "There is no group to import into");
        menu = menu.item(MenuItem::new(words).key("none").disabled(true));
    }
    menu.build(k, layer)
}

fn footer(s: &State, state: &Import, k: &Kit, layer: &mut Vec<El>) -> El {
    let location = |key: &str, label: String, local: bool| {
        ui::chip(k, key, &label, state.local == local, move |s, _tx| set_location(s, local))
    };
    let actions = row()
        .key("import-actions")
        .gap(8.0)
        .items_center()
        .child(
            small(word("action.clear_table"), ButtonVariant::Neutral)
                .disabled(state.rows.is_empty())
                .on_press(|s: &mut State| s.features.tools.import.rows.clear())
                .build(k)
                .key("import-clear-table"),
        )
        .child(
            small(i18n::display("view.favorite.import"), ButtonVariant::Contrast)
                .disabled(!can_import(s))
                .on_press(import)
                .build(k)
                .key("import-run"),
        );
    row()
        .key("import-footer")
        .w_full()
        .px(crate::ui::edge())
        .py(10.0)
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(text(word("label.import_to")).font(k.ty.small).color(k.c.text_muted))
        .child(location("import-remote", "VRChat".to_owned(), false))
        .child(location("import-local", word("label.local"), true))
        .child(group_menu(s, state, k, layer))
        .child(rune::spacer())
        .child(actions)
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let state = &s.features.tools.import;
    let beside = state.width >= BESIDE;
    let list = col()
        .key("import-table")
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .child(table(state, k));
    let body = if beside {
        row()
            .items_start()
            .child(source(state, k, true).w(300.0).shrink())
            .child(list.grow(1.0).min_w(0.0).h_full())
    } else {
        col()
            .child(source(state, k, false))
            .child(list.w_full().grow(1.0).min_h(0.0))
    };
    let content = col()
        .key("import-page")
        .w_full()
        .h_full()
        .min_h(0.0)
        .on_layout(|s: &mut State, rect| s.features.tools.import.width = rect[2])
        .child(body.key("import-body").w_full().px(crate::ui::edge()).gap(12.0).grow(1.0).min_h(0.0))
        .child(footer(s, state, k, layer));
    ui::page("favorite-import", Some(kinds(state, k)), content)
}
