//! The page bodies, split from [`crate::pages`] so each file stays inside the
//! size cap: one renderer per route, all drawing from [`crate::State`].

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, text};

use crate::components;
use crate::state::{EntryRow, State};
use crate::theme::Palette;

use crate::pages::{empty, table_of};
pub fn friends(s: &State, p: &Palette) -> Vec<El> {
    if s.friends.is_empty() {
        return empty(
            p,
            "friends-empty",
            "view.friend_list.empty.no_friends_match_the_current_filters",
            "view.friend_list.label.try_a_different_segment_or_broaden_the_search_query",
        );
    }
    let mut rows = col().key("friend-rows").w_full().gap(1.0);
    for friend in sorted_friends(s) {
        let status = crate::presence::status_from_value(&friend.status)
            .unwrap_or(crate::presence::Status::Offline);
        rows = rows.child(
            row()
                .key(format!("friend-{}", friend.id))
                .role("row")
                .w_full()
                .h(40.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .fill(p.theme.card)
                .border(1.0, p.theme.separator)
                .focusable(true)
                .on_press({
                    let id = friend.id.clone();
                    let name = friend.display_name.clone();
                    let status_value = friend.status.clone();
                    let location = friend.location.clone();
                    move |s: &mut State| s.open_user_dialog(&id, &name, &status_value, &location)
                })
                .child(components::status_dot(p, &format!("friend-dot-{}", friend.id), status))
                .child(
                    col()
                        .grow(1.0)
                        .child(
                            text(friend.display_name.clone())
                                .font(type_::BODY)
                                .color(p.theme.text),
                        )
                        .child(
                            text(friend.location.clone())
                                .font(type_::LABEL)
                                .color(p.theme.text_secondary),
                        ),
                )
                .child(
                    text(friend.platform.clone())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    vec![
        row()
            .key("friends-toolbar")
            .w_full()
            .gap(space::S2)
            .items_center()
            .child(
                text(format!("{} {}", s.friends.len(), crate::i18n::label("view.friend_list.label.friend")))
                    .font(type_::MONO_CAPTION)
                    .color(p.theme.text_secondary),
            ),
        rows,
    ]
}

/// Friends sorted by the ported status rank, then by name.
pub fn sorted_friends(s: &State) -> Vec<&crate::state::FriendRow> {
    let mut friends: Vec<&crate::state::FriendRow> = s.friends.iter().collect();
    friends.sort_by(|left, right| {
        let rank = |status: &str| {
            crate::presence::status_from_value(status).map_or(4, |status| status.sort_rank())
        };
        rank(&left.status)
            .cmp(&rank(&right.status))
            .then_with(|| left.display_name.to_lowercase().cmp(&right.display_name.to_lowercase()))
    });
    friends
}

pub fn game_log(s: &State, p: &Palette) -> Vec<El> {
    if s.game_log_rows.is_empty() {
        return empty(
            p,
            "game-log-empty",
            "empty_state.game_log_title",
            "empty_state.game_log_description",
        );
    }
    // The session durations come from the ported aggregation.
    let durations = crate::gamelog::build_duration_details(
        &s.game_log_rows
            .iter()
            .map(|row| crate::gamelog::DurationRow {
                display_name: row.primary.clone(),
                user_id: String::new(),
                time: row.minutes * 60_000,
            })
            .collect::<Vec<_>>(),
    );
    let mut summary = col().key("game-log-summary").w_full().gap(2.0);
    let mut keys: Vec<(&String, &i64)> = durations.duration_by_key.iter().collect();
    keys.sort_by_key(|(_, minutes)| std::cmp::Reverse(**minutes));
    for (key, millis) in keys.iter().take(5) {
        summary = summary.child(
            row()
                .key(format!("game-log-duration-{key}"))
                .w_full()
                .justify_between()
                .child(
                    text(key.trim_start_matches("name:").to_owned())
                        .font(type_::LABEL)
                        .color(p.theme.text),
                )
                .child(
                    text(crate::statusbar::format_duration(**millis))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    vec![
        summary,
        table_of(
            p,
            "game-log-table",
            &[
                ("user", "table.gameLog.user"),
                ("detail", "table.gameLog.detail"),
                ("date", "table.gameLog.date"),
            ],
            &s.game_log_rows
                .iter()
                .map(|row| EntryRow {
            kind: String::new(),
                    primary: row.primary.clone(),
                    secondary: row.secondary.clone(),
                    meta: row.meta.clone(),
                })
                .collect::<Vec<_>>(),
            "table.empty.no_rows_yet",
        ),
    ]
}

pub fn instance_history(s: &State, p: &Palette) -> Vec<El> {
    if s.instance_rows.is_empty() {
        return empty(
            p,
            "instance-history-empty",
            "dialog.previous_instances.empty.no_instance_records",
            "dialog.previous_instances.description.select_an_instance_row_to_view_its_details",
        );
    }
    vec![table_of(
        p,
        "instance-history-table",
        &[
            ("world", "table.previous_instances.world"),
            ("instance_name", "table.previous_instances.instance_name"),
            ("joined", "table.previous_instances.joined"),
        ],
        &s.instance_rows,
        "table.empty.no_rows_yet",
    )]
}

pub fn player_list(s: &State, p: &Palette) -> Vec<El> {
    use crate::playerlist::{Scope, count_scopes, filter_rows};
    let counts = count_scopes(&s.player_rows);
    let rows = filter_rows(&s.player_rows, &s.player_filter_query, Scope::All);
    let mut chips = row().key("player-scope-counts").w_full().gap(space::S2);
    for scope in Scope::ALL {
        chips = chips.child(
            el()
                .key(format!("scope-{}", scope.key()))
                .role("button")
                .label(scope.key().to_owned())
                .padding(space::S1)
                .radius(radius::SM)
                .fill(if s.player_scope == scope {
                    p.theme.hover
                } else {
                    p.theme.card
                })
                .border(1.0, p.theme.separator)
                .on_press(move |s: &mut State| s.player_scope = scope)
                .child(
                    text(format!("{} ({})", scope.key(), counts.get(scope)))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    let filtered = filter_rows(&s.player_rows, &s.player_filter_query, s.player_scope);
    let entries: Vec<EntryRow> = filtered
        .iter()
        .map(|row| EntryRow {
            kind: String::new(),
            primary: row.display_name.clone(),
            secondary: row.note.clone(),
            meta: if row.timeout_time > 0 {
                format!("timeout {}", row.timeout_time)
            } else if row.is_friend {
                "friend".to_owned()
            } else {
                String::new()
            },
        })
        .collect();
    vec![
        chips,
        el()
            .key("player-filter-query")
            .role("textbox")
            .label(s.player_filter_query.clone())
            .w_full()
            .padding(space::S1)
            .radius(radius::SM)
            .fill(p.theme.card)
            .border(1.0, p.theme.separator)
            .child(
                text(if s.player_filter_query.is_empty() {
                    crate::i18n::display("common.filter.label")
                } else {
                    s.player_filter_query.clone()
                })
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
            ),
        table_of(
            p,
            "player-table",
            &[
                ("user", "table.playerList.user"),
                ("note", "table.playerList.note"),
                ("status", "table.playerList.status"),
            ],
            &entries,
            "table.empty.no_rows_yet",
        ),
        if rows.is_empty() {
            el()
                .key("player-query-idle")
                .child(text(String::new()).font(type_::LABEL))
        } else {
            el().key("player-query-active").child(text(String::new()).font(type_::LABEL))
        },
    ]
}

pub fn search(s: &State, p: &Palette) -> Vec<El> {
    crate::searchpage::page(s, p)
}

pub fn browse_history(s: &State, p: &Palette) -> Vec<El> {
    if s.browse_rows.is_empty() {
        return empty(
            p,
            "browse-history-empty",
            "browse_history.empty_title",
            "browse_history.empty_description",
        );
    }
    // Group by the ported day key, with a heading per day.
    let items: Vec<crate::browsehistory::Item> = s
        .browse_rows
        .iter()
        .map(|row| crate::browsehistory::Item {
            last_viewed_at: row.meta.clone(),
        })
        .collect();
    let positioned = crate::browsehistory::build_rows(&items, 1);
    let mut list = col().key("browse-history-rows").w_full().gap(2.0);
    let mut cursor = 0usize;
    for virtual_row in &positioned.rows {
        match &virtual_row.item {
            crate::browsehistory::VirtualRow::Heading { day_key } => {
                list = list.child(components::section_header(
                    p,
                    &format!("browse-heading-{day_key}"),
                    day_key,
                ));
            }
            crate::browsehistory::VirtualRow::Cards { items, .. } => {
                for _item in items {
                    if let Some(source) = s.browse_rows.get(cursor) {
                        list = list.child(
                            row()
                                .key(format!("browse-row-{cursor}"))
                                .w_full()
                                .h(32.0)
                                .px(space::S2)
                                .items_center()
                                .gap(space::S2)
                                .fill(p.theme.card)
                                .border(1.0, p.theme.separator)
                                .child(
                                    text(source.primary.clone())
                                        .font(type_::LABEL)
                                        .color(p.theme.text),
                                )
                                .child(
                                    text(source.meta.clone())
                                        .font(type_::MONO_CAPTION)
                                        .color(p.theme.text_secondary),
                                ),
                        );
                    }
                    cursor += 1;
                }
            }
        }
    }
    vec![list]
}
