//! Shared history, previous instances and the raw record.

use rune::{El, TextEdit, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, Kit, TextField};
use serde_json::{Value, json};

use super::host::{input, json as to_json, load};
use super::model::{array, date_time, duration, first, number, text as field};
use super::tabs::{note, waiting};
use crate::entitydialog::Kind;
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
                }
                Err(error) => history.load = Load::Failed(error),
            }
        },
    );
}

/// What changed, in one line.
pub(super) fn feed_detail(entry: &Value) -> String {
    match field(entry, "type") {
        "Status" => [field(entry, "status"), field(entry, "statusDescription")]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        "Bio" => field(entry, "bio").to_owned(),
        "Avatar" => field(entry, "avatarName").to_owned(),
        _ => {
            let world = first(entry, &["worldName", "location"]);
            match field(entry, "groupName") {
                "" => world.to_owned(),
                group => format!("{world} ({group})"),
            }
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
        .child(text(detail.clone()).font(k.ty.ui).color(k.c.text_base).wrap());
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

fn reload(k: &Kit, key: &str, again: fn(&mut State)) -> El {
    IconButton::new(&icons::REFRESH_CW)
        .label(i18n::display("common.actions.refresh"))
        .help(i18n::display("common.actions.refresh"))
        .on_press(again)
        .build(k)
        .key(key.to_owned())
}

pub(super) fn feed(s: &State, k: &Kit) -> El {
    let feed = &s.features.profile.feed;
    let full = Button::new(i18n::t("ui.profile.open_feed", "Open the feed"))
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press_tx(|s: &mut State, tx| crate::shell::go(s, crate::state::Route::Feed, tx))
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
        let empty = i18n::display("view.feed.empty.no_feed_rows_match_the_current_filters");
        return block.child(note(k, &empty));
    }
    block.children(feed.rows.iter().enumerate().map(|(index, value)| {
        let kind = field(value, "type");
        let title = format!("{} · {}", kind, date_time(field(value, "created_at")));
        entry(k, format!("feed-{index}"), title, feed_detail(value), field(value, "location"))
    }))
}

pub(super) fn instances(s: &State, k: &Kit) -> El {
    let history = &s.features.profile.history;
    let full = Button::new(i18n::t("ui.profile.full_history", "Full history"))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press_tx(|s: &mut State, tx| {
            let (id, name) = (s.features.profile.id.clone(), super::head::name(s));
            crate::features::invites::previous_instances(s, Kind::User, &id, &name, tx);
        })
        .build(k)
        .key("full-history");
    let search = TextField::new(i18n::display("common.actions.search"), &history.search)
        .placeholder(i18n::display("common.actions.search"))
        .hide_label()
        .on_edit(|s: &mut State| &mut s.features.profile.history.search)
        .build(k)
        .key("history-search")
        .grow(1.0);
    let header = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(search)
        .child(full)
        .child(reload(k, "history-refresh", fetch_instances));
    let block = col().w_full().gap(4.0).child(header);
    let have = !history.rows.is_empty();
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
        return block.child(note(k, &i18n::display("common.no_data")));
    }
    block.children(found.into_iter().enumerate().map(|(index, value)| {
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
                feed_detail(value),
                &location,
            )))
            .child(
                IconButton::new(&icons::ROCKET)
                    .label(i18n::t("ui.profile.launch", "Launch"))
                    .help(i18n::t("ui.profile.launch", "Launch"))
                    .on_press_tx(move |s: &mut State, tx| {
                        crate::features::invites::launch(s, &launch, tx);
                    })
                    .build(k)
                    .key(format!("instance-launch-{index}")),
            )
    }))
}

/// The lines of the record that hold the search, one page of them.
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
    let search = TextField::new(i18n::display("common.actions.search"), &p.json_search)
        .placeholder(i18n::display("common.actions.search"))
        .hide_label()
        .on_edit(|s: &mut State| {
            s.features.profile.json_page = 0;
            &mut s.features.profile.json_search
        })
        .build(k)
        .key("json-search")
        .grow(1.0);
    let copy = IconButton::new(&icons::COPY)
        .label(i18n::display("common.actions.copy"))
        .help(i18n::display("common.actions.copy"))
        .on_press_tx(|s: &mut State, tx| {
            let all = serde_json::to_string_pretty(&s.features.profile.user).unwrap_or_default();
            super::actions::copy(s, tx, &all);
        })
        .build(k)
        .key("json-copy");
    let header = row().w_full().gap(8.0).items_center().child(search).child(copy);
    let lines = json_lines(&p.user, &p.json_search.text);
    let pages = lines.len().div_ceil(JSON_LINES).max(1);
    let page = p.json_page.min(pages - 1);
    let shown: Vec<&str> =
        lines.iter().skip(page * JSON_LINES).take(JSON_LINES).map(String::as_str).collect();
    let mut block = col()
        .w_full()
        .gap(8.0)
        .child(header)
        .child(text(shown.join("\n")).font(k.ty.small).color(k.c.text_base).wrap());
    if pages > 1 {
        let step = |key: &'static str, label: String, to: usize, on: bool| {
            Button::new(label)
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .disabled(!on)
                .on_press(move |s: &mut State| s.features.profile.json_page = to)
                .build(k)
                .key(key)
        };
        let previous = i18n::t("ui.profile.previous", "Previous");
        let next = i18n::t("ui.profile.next", "Next");
        block = block.child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(step("json-previous", previous, page.saturating_sub(1), page > 0))
                .child(text(format!("{}/{pages}", page + 1)).font(k.ty.small).color(k.c.text_muted))
                .child(step("json-next", next, page + 1, page + 1 < pages)),
        );
    }
    block
}
