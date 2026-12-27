//! The table of players.

use std::rc::Rc;

use rune::{Align, Color, El, SurfaceFit, Tx, el, icon, row, text};
use rune_kit::{Cell, IconButton, IconButtonVariant, Kit, TableColumn};

use super::model::{Row, elapsed};
use super::{circles, colour, groups, layout, load, mutual};
use crate::entitydialog::Kind;
use crate::features::now::parts;
use crate::features::now::places::Target;
use crate::i18n::{self, display, display_with};
use crate::state::State;
use crate::ui::{self, icons};
use crate::ui::table_layout::kit;

const EMPTY: &str = "\u{2014}";

fn column(id: &'static str) -> TableColumn {
    let column = TableColumn::new(id, layout::label(id));
    // The languages are still on the page in a 1600 wide window beside the dock.
    let column = match id {
        "avatar" => column.width(68.0).resizable(false),
        "timer" => column.width(88.0).align(Align::End),
        "displayName" => column.flex(0.7).min(148.0),
        "mutualFriends" => column.width(128.0),
        "icon" => column.width(92.0),
        "language" => column.width(84.0),
        "rank" => column.width(kit::width_for(
            116.0,
            crate::trust::TRUST_COLORS.iter().map(|entry| entry.label_key),
            7.2,
            24.0,
        )),
        "platform" | "bioLink" => column.width(104.0),
        "groupRoles" => column.width(180.0),
        "note" => column.flex(0.5).min(180.0),
        "status" => column.flex(0.8).min(152.0),
        _ => column.width(120.0),
    };
    if layout::SORTABLE.contains(&id) { column.sortable() } else { column }
}

pub(super) fn picture(s: &State, k: &Kit, url: &str, size: f32) -> El {
    let pixels = if url.is_empty() { None } else { s.ui.images.get(&s.backend, url, size) };
    match pixels {
        Some(pixels) => el().size(size, size).radius(size / 2.0).pixels_fit(&pixels, SurfaceFit::Fill),
        None => el()
            .size(size, size)
            
            .radius(size / 2.0)
            .fill(k.c.surface_raised)
            .center()
            .child(icon(&icons::USER, size * 0.55).color(k.c.icon_faint)),
    }
}

fn flag(key: String, glyph: &'static rune::Icon, label: String, color: Color) -> El {
    let picture = icon(glyph, 14.0).color(color).label(label.clone());
    el().key(key).size(20.0, 24.0).center().help(label).child(picture)
}

fn flags(k: &Kit, player: &Row) -> El {
    let mut out = row().gap(2.0).items_center();
    let key = |name: &str| format!("flag-{name}-{}", player.key);
    if player.blocked {
        let label = display("view.player_list.error.blocked");
        out = out.child(flag(key("blocked"), &icons::BAN, label, k.c.danger.icon));
    }
    if player.muted {
        let label = display("view.player_list.label.muted");
        out = out.child(flag(key("muted"), &icons::VOLUME_X, label, k.c.warning.fg));
    }
    if let Some(affinity) = ui::Affinity::new(player.favorite, player.friend) {
        let (glyph, color) = affinity.look(k);
        out = out.child(flag(key("affinity"), glyph, affinity.label(), color));
    }
    if player.age_verified {
        let label = display("view.player_list.label.age_verified");
        out = out.child(flag(key("age"), &icons::BADGE_CHECK, label, k.c.icon_muted));
    }
    out
}

fn mutual_cell(s: &State, k: &Kit, player: &Row) -> Cell {
    if player.user_id.is_empty() || player.is_me {
        return Cell::text("");
    }
    match mutual::cell(s, &player.user_id) {
        mutual::Cell::Idle => Cell::text(EMPTY).muted(),
        mutual::Cell::Loading => Cell::text("\u{2026}").muted(),
        mutual::Cell::Unavailable => Cell::el(flag(
            format!("mutual-{}", player.key),
            &icons::LOCK,
            display("view.charts.mutual_friend.label.mutuals_unavailable"),
            k.c.icon_muted,
        )),
        mutual::Cell::Ready(0, _) => Cell::text(""),
        mutual::Cell::Ready(count, people) => {
            let names = people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(&display("user_hover_card.name_separator"));
            let count_words = count.to_string();
            let circle = mutual::circle(s, &player.user_id);
            let tip = match circle {
                Some(circle) => display_with(
                    "view.player_list.mutual_friends.cell_tooltip_circle",
                    &[("names", &names), ("count", &count_words), ("circle", s.features.now.players.scan.circles.label(circle))],
                ),
                None => display_with(
                    "view.player_list.mutual_friends.cell_tooltip",
                    &[("names", &names), ("count", &count_words)],
                ),
            };
            let dot = circle.map(|circle| el().size(8.0, 8.0).radius(4.0).fill(circles::colour(circle, s.dark)));
            Cell::el(
                row()
                    .key(format!("mutual-{}", player.key))
                    .gap(4.0)
                    .items_center()
                    .children(people.iter().map(|p| picture(s, k, &p.image, 20.0).key(format!("mutual-{}", p.id))))
                    .children(dot)
                    .child(text(count_words).font(k.ty.ui).color(k.c.text_base))
                    .help(tip),
            )
        }
    }
}

/// The name, with the person's card on hover.
fn name_cell(s: &State, k: &Kit, player: &Row) -> Cell {
    if player.user_id.is_empty() {
        return Cell::text(player.name.clone());
    }
    let colours = &s.features.now.players.colours;
    let color = if colours.random {
        crate::ui::contrast::on_page(colour::name_colour(&player.user_id, s.dark, &colours.style), k)
    } else {
        k.c.text_base
    };
    let name = text(player.name.clone()).font(k.ty.ui).color(color).truncate().w_full();
    let key = format!("name-{}", player.key);
    Cell::el(crate::shell::person_hover(name, key, &player.user_id))
}

fn cell(s: &State, k: &Kit, player: &Row, id: &str, now_ms: i64) -> Cell {
    let or_dash = |value: String| {
        if value.is_empty() { Cell::text(EMPTY).muted() } else { Cell::text(value) }
    };
    match id {
        "avatar" => Cell::el(picture(s, k, &player.image, 24.0)),
        "timer" => Cell::text(if player.joined_ms > 0 { elapsed(player.timer_ms(now_ms)) } else { String::new() })
            .mono(),
        "displayName" => name_cell(s, k, player),
        "mutualFriends" => mutual_cell(s, k, player),
        "rank" => {
            let class = player.trust_class.trim_start_matches("x-tag-");
            let Some(entry) = crate::trust::trust_color(class) else { return Cell::text("") };
            let colors = s.features.now.players.colours.trust.as_ref();
            let cell = Cell::text(display(entry.label_key));
            let chosen = crate::trust::trust_color_for_key(entry.key, colors);
            match crate::ui::contrast::hex_on_page(&chosen, k) {
                Some(color) => cell.color(color),
                None => cell,
            }
        }
        "groupRoles" => match groups::of(s, &player.user_id) {
            Some((names, _)) if names.is_empty() => Cell::text(display("dialog.group.role_name.everyone")),
            Some((names, _)) => Cell::text(names.join(" \u{b7} ")),
            None => Cell::text(EMPTY).muted(),
        },
        "status" => {
            if player.status.is_empty() && player.status_text.is_empty() {
                return Cell::text("");
            }
            Cell::el(
                row()
                    .gap(8.0)
                    .items_center()
                    .w_full()
                    .child(el().size(9.0, 9.0).radius(4.5).fill(ui::status_color(&player.status)))
                    .child(text(player.status_text.clone()).font(k.ty.ui).color(k.c.text_base).truncate().grow(1.0).w(0.0)),
            )
        }
        "icon" => Cell::el(flags(k, player)),
        "platform" => match player.platform_label().as_str() {
            "" => Cell::text(""),
            label => {
                let glyph = match label {
                    "PC" => Some(&icons::MONITOR),
                    "Android" | "iOS" => Some(&icons::SMARTPHONE),
                    _ => None,
                };
                let mut line = row().gap(6.0).items_center();
                if let Some(glyph) = glyph {
                    line = line.child(icon(glyph, 14.0).color(k.c.icon_muted));
                }
                Cell::el(line.child(text(label.to_owned()).font(k.ty.ui).color(k.c.text_muted)))
            }
        },
        "language" => Cell::el(crate::ui::language_flags(k, player.languages.iter().map(|(code, _)| code))),
        "bioLink" => Cell::el(row().gap(2.0).children(player.bio_links.iter().enumerate().map(|(n, link)| {
            let url = link.clone();
            IconButton::new(&icons::EXTERNAL_LINK)
                .variant(IconButtonVariant::GhostMuted)
                .label(display_with("accessibility.open_link", &[("link", link)]))
                .help(link.clone())
                .on_press_tx(move |s: &mut State, tx| {
                    if let Err(error) = tx.open_url(&url) {
                        s.ui.toasts.error(crate::i18n::t("ui.people.link_failed", "The link could not be opened: {error}").replace("{error}", &format!("{error:?}")));
                    }
                })
                .build(k)
                .key(format!("link-{}-{n}", player.key))
        }))),
        "note" => or_dash(player.note.clone()),
        _ => Cell::text(""),
    }
}

/// Opens a player's profile, finding their id by name when the log had none.
pub fn open(s: &mut State, user_id: &str, name: &str, tx: &mut Tx) {
    if !user_id.is_empty() {
        parts::inspect(s, Kind::User, user_id, name, tx);
    } else if !name.is_empty() && !name.starts_with("ID:") {
        load::resolve(s, name);
    }
}

/// Makes a right click on `row` open the menu of the player in it.
pub fn with_menu(row: El, user_id: &str, name: &str) -> El {
    let (id, name) = (user_id.to_owned(), name.to_owned());
    row.on_secondary_press(move |s: &mut State, at, _| {
        let target = Target::Player { id: id.clone(), name: name.clone() };
        s.features.now.places.menu = Some((target, at));
    })
}

pub fn build(s: &State, k: &Kit, rows: Rc<Vec<Row>>, now_ms: i64) -> El {
    let (len, ids, cells, painted, opened) = (rows.len(), rows.clone(), rows.clone(), rows.clone(), rows.clone());
    let mut table = kit::table(
        layout::Players,
        s,
        move |_: &State| len,
        move |_: &State, i| ids.get(i).map_or_else(String::new, |row| row.key.clone()),
    )
    .name(i18n::t("ui.now.players_table", "Players in this instance"));
    // Only friends' links are known, so there is often nothing to show.
    let linked = rows.iter().any(|row| !row.bio_links.is_empty());
    for id in layout::COLUMNS {
        let shown = match id {
            layout::MUTUALS => s.features.now.players.scan.shown,
            layout::LINKS => linked,
            _ => true,
        };
        if shown {
            table = table.column(column(id));
        }
    }
    let kit = k.clone();
    let row_kit = k.clone();
    let table = table
        .cell(move |s: &State, i, id| {
            cells.get(i).map_or_else(|| Cell::text(""), |player| cell(s, &kit, player, id, now_ms))
        })
        .row(move |_: &State, i, el| {
            let Some(player) = painted.get(i) else { return el };
            let (id, name) = (player.user_id.clone(), player.name.clone());
            let tint = if id.is_empty() {
                None
            } else if player.blocked {
                Some(row_kit.c.danger.icon.alpha(0.12))
            } else {
                player.muted.then(|| row_kit.c.text_muted.alpha(0.12))
            };
            let el = with_menu(el, &id, &name).on_press_tx(move |s: &mut State, tx| open(s, &id, &name, tx));
            match tint {
                Some(tint) => el.fill(tint),
                None => el,
            }
        })
        .on_open(move |s: &mut State, key, tx| {
            if let Some(player) = opened.iter().find(|row| row.key == key) {
                let (id, name) = (player.user_id.clone(), player.name.clone());
                open(s, &id, &name, tx);
            }
        });
    table.build(s, k)
}
