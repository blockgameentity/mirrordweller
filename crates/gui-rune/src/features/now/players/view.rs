//! The "My instance" page.

use std::rc::Rc;

use rune::{El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, SegmentedControl, TextInput};

use super::{groups, header, layout, load, mutual, rows, table};
use crate::features::now::info::now_ms;
use crate::i18n::{self, display, display_with};
use crate::location::parse_location;
use crate::playerlist::Scope;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::{self, icons};

/// The mutual-friend button, then progress, summary and hide while it shows.
fn mutual_controls(s: &State, k: &Kit) -> Vec<El> {
    let scan = &s.features.now.players.scan;
    let button = |key: &str, label: String, press: fn(&mut State)| {
        Button::new(label)
            .control_size(ControlSize::Regular)
            .variant(ButtonVariant::Ghost)
            .on_press(press)
            .build(k)
            .key(key.to_owned())
    };
    let query = if scan.completed {
        display("view.player_list.mutual_friends.requery")
    } else {
        display("view.player_list.mutual_friends.query")
    };
    let has_pending = !mutual::pending(s).is_empty();
    let start = |label: String| {
        Button::new(label)
            .control_size(ControlSize::Regular)
            .variant(ButtonVariant::Neutral)
            .disabled(!mutual::can_start(s))
            .on_press(mutual::start)
            .build(k)
            .key("players-mutual-query")
    };
    let mut out = Vec::new();
    if scan.graph_running {
        out.push(
            text(display("view.player_list.mutual_friends.graph_fetch_running"))
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }
    if scan.running() {
        let done = scan.total - scan.queue.len();
        let stop = format!("{} {done}/{}", display("view.charts.mutual_friend.actions.stop"), scan.total);
        out.push(button("players-mutual-stop", stop, mutual::stop));
    } else if !scan.shown {
        if !scan.completed || has_pending {
            out.push(start(query));
        } else {
            let label = display("view.player_list.mutual_friends.show");
            out.push(button("players-mutual-show", label, mutual::show));
        }
    } else {
        if let Some(count) = mutual::matched(s) {
            let summary =
                display_with("view.player_list.mutual_friends.summary", &[("count", &count.to_string())]);
            out.push(text(summary).font(k.ty.small).color(k.c.text_muted));
        }
        if has_pending {
            out.push(start(query));
        }
        let label = display("view.player_list.mutual_friends.hide");
        out.push(button("players-mutual-hide", label, mutual::hide));
    }
    if mutual::needs_graph(s) {
        out.push(
            Button::new(display("mutual_graph_hint.build"))
                .control_size(ControlSize::Regular)
                .variant(ButtonVariant::Ghost)
                .on_press_tx(|s: &mut State, tx| {
                    mutual::stop(s);
                    crate::shell::go(s, Route::ChartsMutual, tx);
                })
                .build(k)
                .key("players-mutual-build"),
        );
    }
    out
}

fn toolbar(s: &State, k: &Kit, layer: &mut Vec<El>, all: &[super::model::Row]) -> El {
    let players = &s.features.now.players;
    let counts = rows::counts(all);
    let labels: Vec<String> = Scope::ALL
        .into_iter()
        .map(|scope| {
            let key = match scope {
                Scope::All => "view.player_list.label.all",
                Scope::Friend => "view.player_list.label.friends",
                Scope::Favorite => "view.player_list.label.favorites",
                Scope::Restricted => "view.player_list.label.restricted",
            };
            format!("{} {}", display(key), counts.get(scope))
        })
        .collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let selected = Scope::ALL.iter().position(|scope| *scope == rows::scope(s));
    let scopes = SegmentedControl::new(&labels, selected)
        .label(i18n::t("ui.now.player_scope", "Which players"))
        .fit()
        .on_pick(|s: &mut State, i, _| s.features.now.players.scope = Scope::ALL.get(i).copied())
        .build(k)
        .key("players-scope");
    let search = TextInput::new(&players.query)
        .placeholder(display("common.actions.search"))
        .label(display("common.actions.search"))
        .on_edit(|s: &mut State| &mut s.features.now.players.query)
        .build(k)
        .key("players-search");
    let first = ui::filter_bar([
        scopes,
        el().grow(1.0).w(0.0).child(search),
        layout::columns_button(s, k, layer),
    ]);
    let mut second = mutual_controls(s, k);
    second.push(el().grow(1.0));
    second.extend(groups::controls(s, k, layer));
    col().w_full().child(first).child(row().w_full().px(20.0).pb(8.0).gap(6.0).items_center().children(second))
}

/// Why there is no one to list.
fn nothing(s: &State, k: &Kit) -> El {
    let players = &s.features.now.players;
    let location = crate::features::now::live::roster_location(s);
    let parsed = parse_location(&location);
    let (title, detail) = if !s.features.now.live.game_running {
        (
            "status_bar.game_stopped",
            "view.player_list.empty.start_vrchat_and_let_vrcx_receive_game_log_events_before_this_page_can_rebuild_the_current_instance",
        )
    } else if parsed.is_traveling {
        (
            "view.player_list.empty.currently_traveling_between_instances",
            "view.player_list.empty.current_players_follow_live_instance_locations",
        )
    } else if parsed.is_offline || parsed.is_private {
        (
            "view.player_list.empty.no_current_instance_detected",
            "view.player_list.empty.local_join_leave_history_has_no_current_players",
        )
    } else if players.load == Load::Ready && !players.context.facts_known {
        (
            "view.dashboard.error.current_players_are_not_available_yet",
            "view.player_list.empty.stay_in_the_instance_until_local_join_leave_events_are_recorded",
        )
    } else {
        (
            "view.player_list.empty.no_players_reconstructed_for_this_instance_yet",
            "view.player_list.empty.local_join_leave_history_has_no_current_players",
        )
    };
    ui::empty(k, &icons::USERS_ROUND, &display(title), &display(detail), None).key("players-empty")
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let now = now_ms();
    let all = rows::all(s);
    let header = header::view(s, k, layer, all.len(), now);
    let mut body = col().w_full().h_full();
    if let Some(header) = header {
        body = body.child(header);
    }
    let players = &s.features.now.players;
    let content = match &players.load {
        Load::Failed(_) => ui::loading(k, &players.load, |s, _| load::roster(s))
            .unwrap_or_else(|| nothing(s, k)),
        Load::Loading if all.is_empty() => el()
            .w_full()
            .h_full()
            .center()
            .child(rune_kit::Spinner::new().build(k))
            .label(display(
                "view.player_list.label.rebuilding_the_current_instance_roster_from_game_log_history",
            )),
        _ if all.is_empty() => nothing(s, k),
        _ => {
            body = body.child(toolbar(s, k, layer, &all));
            let shown = rows::shown(s, all, now);
            if shown.is_empty() {
                ui::empty(k, &icons::SEARCH, &display("common.no_matching_records"), "", None)
                    .key("players-no-match")
            } else {
                table::build(s, k, Rc::new(shown), now)
            }
        }
    };
    let mut body = body.child(el().key("players-body").w_full().px(20.0).grow(1.0).h(0.0).child(content));
    if let Some(menu) = layout::header_menu(s, k, layer) {
        body = body.child(menu);
    }
    ui::page("now-players", None, body)
}
