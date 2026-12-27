//! The table's rows and what each column shows of an entry.

use rune::{El, col, row, text};
use rune_kit::{IconButton, Kit, Spinner};
use vrcx_0_contracts::game_log_query::GameLogRowOutput;

use super::super::layout::Col;
use super::super::{actions, model, names, time};
use super::menus::{self, Target};
use super::table::sized;
use super::{events, place};
use crate::location::parse_location;
use crate::state::State;
use crate::ui::icons;
use crate::i18n;

fn kind_icon(kind: &str) -> &'static rune::Icon {
    match kind {
        "Location" => &icons::MAP_PIN,
        "OnPlayerJoined" => &icons::LOG_IN,
        "OnPlayerLeft" => &icons::LOG_OUT,
        "PortalSpawn" => &icons::DOOR_OPEN,
        "VideoPlay" => &icons::PLAY,
        "Event" => &icons::SPARKLES,
        "ImageLoad" => &icons::IMAGE,
        _ => &icons::FILE_TEXT,
    }
}

fn kind_label(kind: &str) -> String {
    i18n::display(&format!("view.game_log.filters.{kind}"))
}

fn cell(s: &State, k: &Kit, item: &GameLogRowOutput, column: Col, key: &str) -> El {
    let words = |value: String| text(value).font(k.ty.ui).color(k.c.text_base).truncate();
    let link = |value: String, id: &str| {
        words(value.clone())
            .key(format!("sessions-{id}-{key}"))
            .role("button")
            .label(value)
            .radius(4.0)
            .hover_fill(k.c.hover)
            .shrink()
            .min_w(0.0)
    };
    let kind = item.r#type.as_str();
    let world_target = model::world_target(item);
    match column {
        Col::Date => {
            let at = model::millis(&item.created_at);
            let narrow = s.features.sessions.narrow();
            let shown = if !narrow {
                time::short(at)
            } else if time::day(at) == time::day(chrono::Utc::now().timestamp_millis()) {
                time::clock(at)
            } else {
                time::day(at).map_or_else(String::new, crate::i18n::moment::day)
            };
            text(shown)
                .key(format!("sessions-date-{key}"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .truncate()
                .help(time::full(at))
        }
        Col::Type => {
            let line = row()
                .key(format!("sessions-type-{key}"))
                .gap(6.0)
                .items_center()
                .min_w(0.0)
                .child(rune::icon(kind_icon(kind), 12.0).color(k.c.icon_faint))
                .help(kind_label(kind))
                .children((!s.features.sessions.narrow()).then(|| {
                    text(kind_label(kind))
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .truncate()
                        .shrink()
                        .min_w(0.0)
                }));
            if kind == "Location" || world_target.is_empty() {
                return line;
            }
            let title = names::world(s, item.world_name.as_deref().unwrap_or_default(), &model::world_id(item));
            line.role("button")
                .label(title.clone())
                .radius(4.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| {
                    actions::open_world(s, &world_target, &title, tx);
                })
        }
        Col::User => {
            let name = item.display_name.clone().unwrap_or_default().trim().to_owned();
            let user = item.user_id.clone().unwrap_or_default().trim().to_owned();
            let line = row()
                .gap(6.0)
                .items_center()
                .min_w(0.0)
                .child(events::affinity(s, k, &user, format!("sessions-affinity-{key}")));
            if name.is_empty() {
                return line;
            }
            let title = name.clone();
            line.child(link(name, "who").on_press_tx(move |s: &mut State, tx| {
                actions::open_person(s, &user, &title, tx);
            }))
        }
        Col::Detail => detail(s, k, item, key),
        Col::Action => {
            let mut line = row().gap(2.0).items_center();
            if model::can_delete(item) {
                if s.features.sessions.deleting == Some(item.row_id) {
                    line = line.child(Spinner::new().build(k));
                } else {
                    let row = item.clone();
                    let label = i18n::display("common.actions.delete");
                    let trash = if crate::shell::shift_held(s) {
                        // A red cross: the press removes the entry without asking.
                        col()
                            .size(28.0, 28.0)
                            .center()
                            .radius(6.0)
                            .role("button")
                            .label(label.clone())
                            .help(label)
                            .hover_fill(k.c.hover)
                            .on_press(move |s: &mut State| actions::ask_delete(s, &row))
                            .child(rune::icon(&icons::X, 14.0).color(k.c.danger.icon))
                    } else {
                        IconButton::new(&icons::TRASH2)
                            .variant(rune_kit::IconButtonVariant::GhostMuted)
                            .label(label.clone())
                            .help(label)
                            .on_press(move |s: &mut State| actions::ask_delete(s, &row))
                            .build(k)
                    };
                    line = line.child(trash.key(format!("sessions-delete-{key}")));
                }
            }
            let world = model::world_id(item);
            if kind == "Location" && !world.is_empty() {
                let name = names::world(s, item.world_name.as_deref().unwrap_or_default(), &world);
                let label = i18n::display("view.game_log.action.show_instance_history");
                line = line.child(
                    IconButton::new(&icons::HISTORY)
                        .variant(rune_kit::IconButtonVariant::GhostMuted)
                        .label(label.clone())
                        .help(label)
                        .on_press_tx(move |s: &mut State, tx| {
                            actions::instance_history(s, &world, &name, tx);
                        })
                        .build(k)
                        .key(format!("sessions-history-{key}")),
                );
            }
            line
        }
    }
}

fn detail(s: &State, k: &Kit, item: &GameLogRowOutput, key: &str) -> El {
    let kind = item.r#type.as_str();
    let line = row().w_full().gap(6.0).items_center().min_w(0.0);
    let words = |value: String| {
        text(value.clone())
            .key(format!("sessions-detail-{key}"))
            .font(k.ty.ui)
            .color(k.c.text_base)
            .truncate()
            .shrink()
            .min_w(0.0)
            .help(value)
    };
    if matches!(kind, "Location" | "PortalSpawn") {
        let target = model::world_target(item);
        let location = if kind == "PortalSpawn" {
            item.instance_id.clone().filter(|it| !it.is_empty()).or_else(|| item.location.clone())
        } else {
            item.location.clone().filter(|it| !it.is_empty()).or_else(|| item.instance_id.clone())
        }
        .filter(|it| !it.is_empty())
        .unwrap_or_else(|| target.clone());
        let recorded = item.world_name.as_deref().unwrap_or_default();
        let name = names::world(s, recorded, &parse_location(&location).world_id);
        if target.is_empty() {
            return line.child(words(model::detail(item)));
        }
        if place::restricted(s, &location) {
            return line.child(place::hidden(k, key));
        }
        let group = names::group(s, item.group_name.as_deref().unwrap_or_default(), &location);
        let title = name.clone();
        let number = place::number_help(s, &location);
        let extra = if !s.features.sessions.narrow() {
            place::details(s, k, &location, &group, key)
        } else {
            // Only the warnings are worth the width; the rest is one hover away.
            place::marks(s, k, &location, key)
        };
        let help = number.map_or_else(|| name.clone(), |number| format!("{name} · {number}"));
        let target = location.clone();
        return line
            .child(
                words(name.clone())
                    .help(help)
                    .role("button")
                    .label(name)
                    .radius(4.0)
                    .hover_fill(k.c.hover)
                    .on_press_tx(move |s: &mut State, tx| {
                        actions::open_world(s, &target, &title, tx);
                    }),
            )
            .children(extra);
    }
    let shown = model::detail(item);
    let external = model::external_link(item);
    let copied = model::copy_text(item);
    let mut line = line;
    if !shown.is_empty() {
        line = line.child(words(shown));
    }
    line = line.child(rune::spacer());
    if !external.is_empty() {
        let label = i18n::display("view.game_log.action.open_link");
        line = line.child(
            IconButton::new(&icons::EXTERNAL_LINK)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .label(label.clone())
                .help(label)
                .on_press_tx(move |s: &mut State, tx| actions::open_link(s, &external, tx))
                .build(k)
                .key(format!("sessions-open-{key}")),
        );
    }
    if !copied.is_empty() {
        let label = i18n::display("view.game_log.action.copy_detail");
        line = line.child(
            IconButton::new(&icons::COPY)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .label(label.clone())
                .help(label)
                .on_press_tx(move |s: &mut State, tx| actions::copy(s, copied.clone(), tx))
                .build(k)
                .key(format!("sessions-copy-{key}")),
        );
    }
    line
}

pub fn line(s: &State, k: &Kit, item: &GameLogRowOutput) -> El {
    let key = model::row_key(item);
    let prefs = &s.features.sessions.prefs;
    let height = if prefs.compact_rows { 30.0 } else { 36.0 };
    let target = Target::Row(Box::new(item.clone()));
    let mut line = row()
        .key(format!("sessions-line-{key}"))
        .label(format!("{} {}", kind_label(&item.r#type), model::detail(item)))
        .w_full()
        .h(height)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_secondary_press(move |s: &mut State, at, _| menus::open_at(s, target.clone(), at));
    for column in prefs.layout.visible() {
        let content = cell(s, k, item, column, &key);
        line = line.child(sized(row().px(6.0).items_center().child(content), s, column));
    }
    line
}

