//! Feed, previous instances and the raw record.

use rune::{El, TextEdit, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, Kit, TextInput};
use serde_json::{Value, json};

use super::host::{input, json as to_json, load};
use super::model::{array, date_time, duration, first, number, text as field};
use super::tabs::{note, waiting};
use crate::entitydialog::Kind;
use crate::features::now::{groups, info, labels};
use crate::features::worlds::Link;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

/// `USER_DIALOG_INSTANCE_HISTORY_LIMIT`.
const LIMIT: i64 = 50;
const JSON_LINES: usize = 200;

#[derive(Debug, Clone, Default)]
pub(super) struct History {
    pub load: Load,
    pub rows: Vec<Value>,
    pub search: TextEdit,
}

pub(super) fn open_feed(s: &mut State) {
    if s.features.profile.feed.load == Load::Idle {
        fetch_feed(s);
    }
}

pub(super) fn fetch_feed(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let target = s.features.profile.id.clone();
    let feed = &mut s.features.profile.feed;
    feed.open = true;
    feed.load = Load::Loading;
    load(
        s,
        "app__feed_query_latest",
        move |host| async move {
            let query = input(json!({
                "userId": me, "scopedUserIds": [target], "maxRows": LIMIT,
            }))?;
            to_json(host.local_data().query_feed_latest(query))
        },
        |s, result, _tx| {
            let feed = &mut s.features.profile.feed;
            match result {
                Ok(answer) => {
                    feed.rows = array(&answer, "rows").to_vec();
                    feed.load = Load::Ready;
                    let rows = feed.rows.clone();
                    want_names(s, &rows);
                }
                Err(error) => feed.load = Load::Failed(error),
            }
        },
    );
}

pub(super) fn open_instances(s: &mut State) {
    if s.features.profile.history.load == Load::Idle {
        fetch_instances(s);
    }
}

fn fetch_instances(s: &mut State) {
    let target = s.features.profile.id.clone();
    s.features.profile.history.load = Load::Loading;
    load(
        s,
        "app__instance_history_query",
        move |host| async move {
            let query = input(json!({
                "userId": target, "dateFrom": "", "dateTo": "", "limit": LIMIT,
            }))?;
            to_json(host.local_data().instance_history_query(query))
        },
        |s, result, _tx| {
            let history = &mut s.features.profile.history;
            match result {
                Ok(rows) => {
                    history.rows = rows.as_array().cloned().unwrap_or_default();
                    history.rows.reverse();
                    history.load = Load::Ready;
                    let rows = history.rows.clone();
                    want_names(s, &rows);
                }
                Err(error) => history.load = Load::Failed(error),
            }
        },
    );
}

/// Asks for the worlds and groups that rows only know by ID.
fn want_names(s: &mut State, rows: &[Value]) {
    let unnamed = |key: &'static str, prefix: &'static str| {
        rows.iter().filter(move |row| field(row, key).is_empty() || field(row, key).starts_with(prefix)).map(|row| field(row, "location"))
    };
    info::want_worlds(s, unnamed("worldName", "wrld_"));
    groups::want(s, unnamed("groupName", "grp_"));
}

/// What changed, in one line.
pub(super) fn feed_detail(s: &State, entry: &Value) -> String {
    match field(entry, "type") {
        "Status" => [
            super::head::status_word(field(entry, "status")),
            super::cleanup::plain_symbols(field(entry, "statusDescription")),
        ]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        "Bio" => super::cleanup::plain_symbols(field(entry, "bio")),
        "Avatar" => field(entry, "avatarName").to_owned(),
        _ => {
            let location = field(entry, "location");
            let world = match first(entry, &["worldName", "location"]) {
                "private" => i18n::display("user_hover_card.in_private_world"),
                "traveling" => i18n::display("location.traveling"),
                "offline" => i18n::display("dialog.user.status.offline"),
                // Older rows kept only the world's ID.
                named if named.starts_with("wrld_") => info::world_name(s, named, None),
                named => named.to_owned(),
            };
            let group = match field(entry, "groupName") {
                id if id.starts_with("grp_") => labels::group(s, location).unwrap_or_default(),
                name => name.to_owned(),
            };
            if group.is_empty() { world } else { format!("{world} ({group})") }
        }
    }
}

/// A row that opens the world it happened in, when there is one.
fn entry(k: &Kit, key: String, title: String, detail: String, location: &str) -> El {
    let world = crate::location::parse_location(location).world_id;
    let mut block = col()
        .key(key)
        .w_full()
        .px(12.0)
        .py(4.0)
        .radius(6.0)
        .child(text(title.clone()).font(k.ty.small).color(k.c.text_faint))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .children(crate::ui::location_flag(k, location))
                .child(text(detail.clone()).font(k.ty.ui).color(k.c.text_base).wrap_anywhere().grow(1.0).w(0.0)),
        );
    if !world.is_empty() {
        block = block
            .role("button")
            .label(format!("{title} {detail}"))
            .hover_fill(k.c.hover)
            .on_press_tx(move |s: &mut State, tx| {
                crate::shell::inspect(s, Kind::World, &world, &detail, tx);
            });
    }
    block
}

/// A search field and what stands beside it. It is as long on a full page as in the other tabs.
fn search_bar(
    s: &State,
    k: &Kit,
    key: &'static str,
    edit: &TextEdit,
    on_edit: fn(&mut State) -> &mut TextEdit,
    beside: Option<El>,
    end: El,
) -> El {
    let wide = crate::shell::detail_width(s) > 900.0;
    let field = TextInput::new(edit)
        .label(i18n::display("common.actions.search"))
        .placeholder(i18n::display("common.actions.search"))
        .width(None)
        .leading_icon(&icons::SEARCH)
        .on_edit(on_edit)
        .build(k)
        .key(key);
    let field = if wide { field.w(320.0) } else { field.grow(1.0) };
    row().w_full().gap(8.0).items_center().child(field).children(beside).children(wide.then(spacer)).child(end)
}

fn reload(k: &Kit, key: &str, again: fn(&mut State)) -> El {
    IconButton::new(&icons::REFRESH_CW)
        .variant(rune_kit::IconButtonVariant::GhostMuted)
        .label(i18n::display("common.actions.refresh"))
        .help(i18n::display("common.actions.refresh"))
        .on_press(again)
        .build(k)
        .key(key.to_owned())
}

pub(super) fn feed(s: &State, k: &Kit) -> El {
    let feed = &s.features.profile.feed;
    let full = Button::new(i18n::t("ui.profile.open_feed", "Open the feed"))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press_tx(|s: &mut State, tx| {
            let id = s.features.profile.id.clone();
            crate::features::feed::show_person(s, &id, tx);
        })
        .build(k)
        .key("open-feed");
    let header = row()
        .w_full()
        .items_center()
        .child(full)
        .child(spacer())
        .child(reload(k, "feed-refresh", fetch_feed));
    let block = col().w_full().gap(4.0).child(header);
    let have = !feed.rows.is_empty();
    if let Some(waiting) = waiting(k, &feed.load, have, |s, _| fetch_feed(s)) {
        return block.child(waiting);
    }
    if !have {
        return block.child(note(k, &i18n::display("dialog.group.empty.no_rows")));
    }
    let cells = feed.rows.iter().enumerate().map(|(index, value)| {
        let kind = field(value, "type");
        let label = i18n::t(&format!("view.feed.filters.{kind}"), kind);
        let title = format!("{label} · {}", date_time(field(value, "created_at")));
        entry(k, format!("feed-{index}"), title, feed_detail(s, value), field(value, "location"))
    });
    // The words of a row begin where the page does, its hover reaches around them.
    block.child(col().mx(-12.0).child(crate::ui::flow::spread(s, 360.0, cells.collect())))
}

pub(super) fn instances(s: &State, k: &Kit) -> El {
    let history = &s.features.profile.history;
    let full = Button::new(i18n::t("ui.profile.full_history", "Full history"))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press_tx(|s: &mut State, tx| {
            let link = Link::Person {
                user_id: s.features.profile.id.clone(),
                name: super::head::name(s),
                search: s.features.profile.history.search.text.to_string(),
            };
            crate::features::worlds::show_visit(s, link, tx);
        })
        .build(k)
        .key("full-history");
    let have = !history.rows.is_empty();
    let again = reload(k, "history-refresh", fetch_instances);
    if history.load == Load::Ready && !have {
        let none = i18n::display("dialog.previous_instances.empty.no_instance_records");
        return row().w_full().items_center().child(note(k, &none).grow(1.0).w(0.0)).child(again);
    }
    let edit: fn(&mut State) -> &mut TextEdit = |s| &mut s.features.profile.history.search;
    let header = search_bar(s, k, "history-search", &history.search, edit, Some(full), again);
    let block = col().w_full().gap(4.0).child(header);
    if let Some(waiting) = waiting(k, &history.load, have, |s, _| fetch_instances(s)) {
        return block.child(waiting);
    }
    let query = history.search.text.trim().to_lowercase();
    let found: Vec<&Value> = history
        .rows
        .iter()
        .filter(|r| {
            let all = [field(r, "worldName"), field(r, "groupName"), field(r, "location")];
            all.join(" ").to_lowercase().contains(&query)
        })
        .collect();
    if found.is_empty() {
        return block.child(note(k, &i18n::display("dialog.user.empty.no_results")));
    }
    let cells = found.into_iter().enumerate().map(|(index, value)| {
        let location = field(value, "location").to_owned();
        let mut title = date_time(field(value, "createdAt"));
        let spent = number(value, "time");
        if spent > 0 {
            title = format!("{title} · {}", duration(spent));
        }
        let launch = location.clone();
        row()
            .key(format!("instance-row-{index}"))
            .w_full()
            .items_center()
            .child(col().grow(1.0).w(0.0).child(entry(
                k,
                format!("instance-{index}"),
                title,
                feed_detail(s, value),
                &location,
            )))
            .child(
                IconButton::new(&icons::ROCKET)
                    .variant(rune_kit::IconButtonVariant::GhostMuted)
                    .label(i18n::display("component.instance_action_bar.join"))
                    .help(i18n::display("component.instance_action_bar.join"))
                    .on_press_tx(move |s: &mut State, tx| {
                        crate::features::invites::launch(s, &launch, tx);
                    })
                    .build(k)
                    .key(format!("instance-launch-{index}")),
            )
    });
    // The words of a row begin where the page does, its hover reaches around them.
    block.child(col().mx(-12.0).child(crate::ui::flow::spread(s, 360.0, cells.collect())))
}

/// The lines of the record that hold the search.
pub(super) fn json_lines(user: &Value, query: &str) -> Vec<String> {
    let pretty = serde_json::to_string_pretty(user).unwrap_or_default();
    let query = query.trim().to_lowercase();
    pretty
        .lines()
        .filter(|line| query.is_empty() || line.to_lowercase().contains(&query))
        .map(str::to_owned)
        .collect()
}

pub(super) fn json(s: &State, k: &Kit) -> El {
    let p = &s.features.profile;
    let copy = IconButton::new(&icons::COPY)
        .variant(rune_kit::IconButtonVariant::GhostMuted)
        .label(i18n::display("common.actions.copy"))
        .help(i18n::display("common.actions.copy"))
        .on_press_tx(|s: &mut State, tx| {
            let all = serde_json::to_string_pretty(&s.features.profile.user).unwrap_or_default();
            super::actions::copy(s, tx, &all);
        })
        .build(k)
        .key("json-copy");
    let edit: fn(&mut State) -> &mut TextEdit = |s| {
        s.features.profile.json_page = 0;
        &mut s.features.profile.json_search
    };
    let header = search_bar(s, k, "json-search", &p.json_search, edit, None, copy);
    let lines = json_lines(&p.user, &p.json_search.text);
    let shown = (p.json_page + 1) * JSON_LINES;
    let parts = lines.chunks(JSON_LINES).take(p.json_page + 1).enumerate().map(|(at, part)| {
        text(part.join("\n")).font(crate::ui::small_print(k)).color(k.c.text_base).wrap_anywhere().key(format!("json-{at}"))
    });
    let more = (lines.len() > shown)
        .then(|| crate::ui::more(k, "json-more", shown, None, |s: &mut State, _| s.features.profile.json_page += 1));
    col().w_full().gap(8.0).child(header).child(col().w_full().children(parts)).children(more)
}
