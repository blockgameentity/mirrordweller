//! The feed and game-log widgets: entries under a line for each day.

use chrono::{DateTime, Local, TimeZone};
use rune::{El, col, el, icon, row, text};
use rune_kit::Kit;
use serde_json::Value;

use super::Address;
use super::data::Line;
use crate::entitydialog::Kind;
use crate::i18n::{self, moment};
use crate::state::State;
use crate::ui::{self, icons};

fn local(at_ms: i64) -> Option<DateTime<Local>> {
    (at_ms > 0).then(|| Local.timestamp_millis_opt(at_ms).single()).flatten()
}

/// Rows of `lines` with a heading wherever the day changes.
fn timeline(
    k: &Kit,
    lines: &[Line],
    address: Address,
    content: impl Fn(&str, &Line) -> Vec<El>,
) -> El {
    let mut day = String::new();
    let mut out = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let when = local(line.at_ms);
        let date = when.map_or_else(|| "--".to_owned(), |_| {
            crate::features::feed::time::day_heading(line.at_ms)
        });
        if date != day {
            day.clone_from(&date);
            out.push(
                row()
                    .w_full()
                    .h(22.0)
                    
                    .gap(8.0)
                    .items_center()
                    .child(text(date).font(k.ty.small_medium).color(k.c.text_faint))
                    .child(el().h(1.0).grow(1.0).fill(k.c.border_muted)),
            );
        }
        let key = format!("{}-{at}", super::widget::prefix(address));
        let time = when.map_or_else(|| "--".to_owned(), |t| moment::clock(&t));
        let exact = when.map_or_else(String::new, |t| {
            format!("{} {}", crate::i18n::dates::short(t.date_naive()), moment::clock_seconds(&t))
        });
        out.push(
            row()
                .key(key.clone())
                .w_full()
                .h(24.0)
                
                .gap(6.0)
                .items_center()
                .child(
                    text(time)
                        .font(k.ty.small)
                        .color(k.c.text_faint)
                        .w(moment::clock_width())
                        .help(exact)
                        ,
                )
                .children(content(&key, line)),
        );
    }
    col().px(10.0).py(4.0).children(out)
}

/// A name that opens the person.
pub fn person(s: &State, k: &Kit, key: &str, user_id: &str, name: &str) -> El {
    let unknown = crate::i18n::t("ui.feed.unknown_person", "Unknown");
    let shown = if name.is_empty() {
        if user_id.is_empty() { unknown.as_str() } else { user_id }
    } else {
        name
    };
    let color = match &s.features.dashboard.prefs.name_style {
        Some(style) if !user_id.is_empty() => {
            let own = crate::features::people::colour::name_colour(user_id, s.dark, style);
            ui::contrast::on_page(own, k)
        }
        _ => k.c.text_base,
    };
    let label = text(shown.to_owned()).font(k.ty.ui).color(color).truncate().help(shown.to_owned());
    if user_id.is_empty() {
        return row().min_w(0.0).shrink().child(label);
    }
    let (id, title) = (user_id.to_owned(), shown.to_owned());
    row()
        .key(format!("{key}-person"))
        .role("link")
        .label(shown.to_owned())
        .min_w(0.0)
        .shrink()
        .radius(4.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| crate::shell::inspect(s, Kind::User, &id, &title, tx))
        .child(label)
}

/// Where something happened; a world in it can be opened.
fn place(k: &Kit, key: &str, line: &Line) -> El {
    let words = if line.location.is_empty() {
        line.world_name.clone()
    } else {
        crate::location::display_location(&line.location, &line.world_name, &line.group_name)
    };
    let label = text(words.clone()).font(k.ty.ui).color(k.c.text_base).truncate().help(words.clone());
    let world = crate::location::parse_location(&line.location).world_id;
    if world.is_empty() {
        return row().min_w(0.0).shrink().child(label);
    }
    let title = line.world_name.clone();
    let named = super::place::Place { location: line.location.clone(), world_name: title.clone() };
    let link = row()
        .key(format!("{key}-place"))
        .role("link")
        .label(words)
        .min_w(0.0)
        .shrink()
        .radius(4.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Kind::World, &world, &title, tx);
        })
        .child(label);
    let link = super::place::menu_on(link, named);
    row().min_w(0.0).shrink_by(3.0).gap(5.0).items_center().children(ui::location_flag(k, &line.location)).child(link)
}

fn muted(k: &Kit, words: impl Into<String>) -> El {
    let words = words.into();
    text(words.clone()).font(k.ty.ui).color(k.c.text_muted).min_w(0.0).truncate().help(words)
}

/// Text that keeps its width in a narrow panel.
fn glyph(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(k.ty.ui).color(k.c.text_muted)
}

/// Every row begins with its sign, all of them equally wide.
fn mark(k: &Kit, picture: &'static rune::Icon) -> El {
    row().w(14.0).center().child(icon(picture, 13.0).color(k.c.icon_muted))
}

fn dot(status: &str) -> El {
    row().w(14.0).center().child(el().size(9.0, 9.0).radius(4.5).fill(ui::kit::status_color(status)))
}

/// Below this width the sign alone says what kind of entry a row is.
const NARROW: f32 = 420.0;

/// Keeps what trails a row at its right edge.
fn right(k: &Kit, words: String) -> El {
    text(words.clone()).font(k.ty.small).color(k.c.text_faint).max_w(110.0).truncate().help(words)
}

pub fn feed(s: &State, k: &Kit, lines: &[Line], config: &Value, address: Address) -> El {
    let show_type = config.get("showType") == Some(&Value::Bool(true))
        && super::panel_width(s, address) >= NARROW;
    timeline(k, lines, address, |key, line| {
        let favorite = !line.user_id.is_empty() && s.store.favorites.is_friend_favorite(&line.user_id);
        let name = row()
            .min_w(0.0)
            .shrink()
            .gap(4.0)
            .items_center()
            .child(person(s, k, key, &line.user_id, friend_name(s, line)))
            .children(ui::favorite_mark(k, favorite));
        let arrow = || glyph(k, "→");
        let mut out = match line.kind.as_str() {
            "GPS" => vec![mark(k, &icons::MAP_PIN), name, arrow(), place(k, key, line)],
            "Online" if line.location.is_empty() => vec![dot("active"), name],
            "Online" => vec![dot("active"), name, arrow(), place(k, key, line)],
            "Offline" => vec![dot("offline"), name],
            "Status" => vec![dot(&line.status), name, muted(k, line.text.clone())],
            "Avatar" => {
                let avatar = if line.text.is_empty() { String::new() } else { format!("→ {}", line.text) };
                vec![mark(k, &icons::PERSON_STANDING), name, muted(k, avatar)]
            }
            "Bio" => vec![mark(k, &icons::PENCIL), name, muted(k, i18n::display("dashboard.widget.feed_bio"))],
            other => vec![mark(k, &icons::USER), name, muted(k, other.to_owned())],
        };
        out.push(rune::spacer());
        if show_type {
            let label = i18n::t(&format!("view.feed.filters.{}", line.kind), &line.kind);
            out.push(right(k, label));
        }
        out
    })
}

fn friend_name<'a>(s: &'a State, line: &'a Line) -> &'a str {
    if !line.name.is_empty() {
        return &line.name;
    }
    s.store.roster.friends.get(&line.user_id).map_or("", |friend| friend.name.as_str())
}

pub fn game_log(s: &State, k: &Kit, lines: &[Line], config: &Value, address: Address) -> El {
    let narrow = super::panel_width(s, address) < NARROW;
    let show_detail = config.get("showDetail") == Some(&Value::Bool(true));
    timeline(k, lines, address, |key, line| {
        let user = || {
            row()
                .min_w(0.0)
                .shrink()
                .gap(4.0)
                .items_center()
                .child(person(s, k, key, &line.user_id, &line.name))
                .children(ui::Affinity::of(s, &line.user_id).map(|it| it.mark(k, 12.0)))
        };
        let mut out = match line.kind.as_str() {
            "Location" => vec![mark(k, &icons::MAP_PIN), place(k, key, line)],
            "OnPlayerJoined" => vec![mark(k, &icons::LOG_IN), user()],
            "OnPlayerLeft" => vec![mark(k, &icons::LOG_OUT), user()],
            "PortalSpawn" => vec![
                mark(k, &icons::WAYPOINTS),
                user(),
                glyph(k, "→"),
                place(k, key, line),
            ],
            "VideoPlay" => video(k, key, line),
            _ => {
                let label = if line.name.is_empty() { &line.text } else { &line.name };
                let mut out = vec![mark(k, &icons::FILE_TEXT), text(label.clone()).font(k.ty.ui).color(k.c.text_base).min_w(0.0).truncate()];
                if show_detail && !line.name.is_empty() && line.text != line.name && !line.text.is_empty() {
                    out.push(muted(k, format!("— {}", line.text)));
                }
                out
            }
        };
        out.push(rune::spacer());
        if !narrow {
            let label = i18n::t(&format!("view.game_log.filters.{}", line.kind), &line.kind);
            out.push(right(k, label));
        }
        out
    })
}

fn video(k: &Kit, key: &str, line: &Line) -> Vec<El> {
    let mut out = vec![mark(k, &icons::PLAY)];
    if !line.video_id.is_empty() {
        out.push(muted(k, format!("{}:", line.video_id)));
    }
    let url = line.video_url.clone();
    if url.starts_with("http") {
        out.push(
            row()
                .key(format!("{key}-video"))
                .role("link")
                .label(line.text.clone())
                .min_w(0.0)
                .shrink()
                .radius(4.0)
                .hover_fill(k.c.hover)
                .help(line.text.clone())
                .on_press_tx(move |s: &mut State, tx| {
                    if let Err(error) = tx.open_url(&url) {
                        s.ui.toasts.error(error.to_string());
                    }
                })
                .child(text(line.text.clone()).font(k.ty.ui).color(k.c.text_accent).truncate()),
        );
    } else {
        out.push(muted(k, line.text.clone()));
    }
    out
}
