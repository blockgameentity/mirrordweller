//! The same list as a table: sortable columns that can be moved, sized and
//! hidden.

use rune::{Align, El, SurfaceFit, el, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, Cell, ControlSize, IconButton, IconButtonVariant, Kit, Menu, TableColumn,
};

use super::layout::{COLUMNS, Columns, SORTABLE};
use super::model::{Row, date_text, time_text, visibility_text};
use super::{grid, menu, tags};
use crate::avatarperformance::Rank;
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::table_layout::kit;
use crate::ui::table_layout::menu as columns_menu;
use crate::ui::icons;

const COLUMN_BUTTON: &str = "my-avatars-columns";

#[must_use]
pub fn label(id: &str) -> String {
    let key = match id {
        "name" => "dialog.avatar.info.name",
        "customTags" => "dialog.avatar.info.tags",
        "platforms" => "dialog.avatar.info.platform",
        "visibility" => "dialog.avatar.info.visibility",
        "timeSpent" => "dialog.avatar.info.time_spent",
        "version" => "dialog.avatar.info.version",
        "pcPerf" => "dialog.avatar.info.pc_performance",
        "androidPerf" => "dialog.avatar.info.android_performance",
        "iosPerf" => "dialog.avatar.info.ios_performance",
        "updated_at" => "dialog.avatar.info.last_updated",
        "created_at" => "dialog.avatar.info.created_at",
        _ => "table.import.action",
    };
    i18n::display(key)
}

pub(super) fn row_at(s: &State, i: usize) -> Option<&Row> {
    let slice = &s.features.avatars;
    slice.shown.get(i).and_then(|at| slice.rows.get(*at))
}

/// A rank word in the colour of how heavy it is.
#[must_use]
pub fn rank_colour(k: &Kit, rank: &str) -> rune::Color {
    match Rank::parse(rank) {
        Some(Rank::Excellent | Rank::Good) => k.c.success.fg,
        Some(Rank::Medium | Rank::Poor) => k.c.warning.fg,
        Some(Rank::VeryPoor) => k.c.danger.fg,
        None => k.c.text_muted,
    }
}

#[must_use]
pub fn rank_label(rank: &str) -> String {
    match Rank::parse(rank) {
        Some(_) => i18n::display(&format!("dialog.avatar.performance.ranks.{rank}")),
        None if rank.is_empty() => "—".to_owned(),
        None => rank.to_owned(),
    }
}

fn rank(k: &Kit, value: &str) -> Cell {
    Cell::el(text(rank_label(value)).font(k.ty.ui).color(rank_colour(k, value)).truncate())
}

fn muted(value: String) -> Cell {
    Cell::text(if value.is_empty() { "—".to_owned() } else { value }).muted()
}

fn cell(s: &State, k: &Kit, i: usize, column: &str) -> Cell {
    let Some(it) = row_at(s, i) else {
        return Cell::text("");
    };
    match column {
        "name" => Cell::el(name(s, k, it)),
        "customTags" => Cell::el(
            row()
                .w_full()
                .gap(4.0)
                .items_center()
                .clip_rounded(0.0)
                .children(
                    it.tags.iter().map(|tag| tags::tag_chip(k, &tag.tag, tag.color.as_deref())),
                ),
        ),
        "platforms" => muted(grid::platforms(it)),
        "visibility" => muted(visibility_text(&it.release_status)),
        "timeSpent" => muted(time_text(it.time_spent)),
        "version" => muted(it.version.to_string()),
        "pcPerf" => rank(k, &it.pc_rank),
        "androidPerf" => rank(k, &it.android_rank),
        "iosPerf" => rank(k, &it.ios_rank),
        "updated_at" => muted(date_text(&it.updated_at)),
        "created_at" => muted(date_text(&it.created_at)),
        "actions" => Cell::el(actions(s, k, it)),
        _ => Cell::text(""),
    }
}

fn name(s: &State, k: &Kit, it: &Row) -> El {
    row().w_full().gap(8.0).items_center().child(thumbnail(s, k, it, 32.0, 24.0)).child(title(s, k, it).grow(1.0).w(0.0))
}

pub(super) fn thumbnail(s: &State, k: &Kit, it: &Row, width: f32, height: f32) -> El {
    let frame = el().size(width, height).radius(4.0).fill(k.c.surface_raised);
    match s.ui.images.get(&s.backend, it.picture(), width.max(48.0)) {
        Some(pixels) => frame.clip_rounded(4.0).pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame,
    }
}

/// The name, and whether it is the one worn.
pub(super) fn title(s: &State, k: &Kit, it: &Row) -> El {
    let mut line = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(text(it.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate());
    if super::current_avatar(s) == it.id {
        let worn = i18n::t("ui.avatars.wearing", "Wearing");
        line = line.child(
            row()
                .label(worn.clone())
                .help(worn)
                .child(icon(&icons::CHECK, 14.0).color(k.c.icon_accent)),
        );
    }
    line
}

fn actions(s: &State, k: &Kit, it: &Row) -> El {
    let worn = super::current_avatar(s) == it.id;
    let id = it.id.clone();
    let wear = Button::new(i18n::t("ui.avatars.wear", "Wear"))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .disabled(worn || s.features.avatars.busy.contains(&it.id))
        .on_press(move |s: &mut State| super::actions::wear(s, &id))
        .build(k)
        .key(format!("avatar-row-wear-{}", it.id));
    row()
        .w_full()
        .gap(2.0)
        .items_center()
        .justify_end()
        .child(wear)
        .child(menu::more(k, &it.id, format!("avatar-row-more-{}", it.id)))
}

pub fn view(s: &State, k: &Kit, _: &mut Vec<El>) -> El {
    let kit = k.clone();
    let mut table = kit::table(
        Columns,
        s,
        |s: &State| s.features.avatars.shown.len(),
        |s: &State, i| row_at(s, i).map_or_else(String::new, |it| it.id.clone()),
    )
    .name(i18n::display("nav_tooltip.my_avatars"))
    .cell(move |s: &State, i, id| cell(s, &kit, i, id))
    .row(|s: &State, i, el| {
        let Some(it) = row_at(s, i) else {
            return el;
        };
        let (id, name, menu_id) = (it.id.clone(), it.name.clone(), it.id.clone());
        el.on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Kind::Avatar, &id, &name, tx);
        })
        .on_secondary_press(move |s: &mut State, press, _| menu::open(s, &menu_id, press))
    })
    .on_open(|s: &mut State, id, tx| {
        let name = super::row(s, id).map(|it| it.name.clone()).unwrap_or_default();
        crate::shell::inspect(s, Kind::Avatar, id, &name, tx);
    })
    ;
    let wide = crate::shell::page_width(s) > crate::ui::SPREAD_FROM;
    for id in COLUMNS {
        let title = if id == "actions" { String::new() } else { label(id) };
        let base = TableColumn::new(id, title);
        let column = match id {
            "name" => base.width(240.0).flex(1.0).min(160.0),
            "customTags" => base.width(180.0).min(120.0),
            "platforms" => base.width(136.0).min(78.0),
            "visibility" => base.width(96.0).min(82.0),
            "timeSpent" => base.width(116.0).min(104.0).align(Align::End),
            "version" => base.width(80.0).min(64.0).align(Align::End),
            "pcPerf" | "iosPerf" => base.width(140.0).min(110.0),
            "androidPerf" => base.width(160.0).min(130.0),
            "updated_at" | "created_at" => base.width(160.0).min(130.0),
            _ => base.width(104.0).resizable(false).align(Align::End),
        };
        let column = if wide && id != "actions" { crate::ui::spread(column) } else { column };
        let column = if SORTABLE.contains(&id) { column.sortable() } else { column };
        table = table.column(column);
    }
    el()
        .key("my-avatars-table-frame")
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(12.0)
        .child(table.build(s, k).w_full().h_full().min_h(0.0))
}

pub fn columns_button(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let title = i18n::display("table.label.columns");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(IconButtonVariant::GhostMuted)
        .label(title.clone())
        .help(title)
        .on_press(|s: &mut State| s.ui.toggle(COLUMN_BUTTON))
        .build(k)
        .key("my-avatars-columns-button");
    let menu = Menu::new(COLUMN_BUTTON.to_owned())
        .trigger(trigger)
        .open(s.ui.is_open(COLUMN_BUTTON))
        .on_close(|s: &mut State| s.ui.open = None);
    columns_menu::options(columns_menu::Kit(Columns), s, menu).build(k, layer)
}

/// The header's right click.
pub fn column_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    columns_menu::kit_header(Columns, s).build(k, layer)
}
