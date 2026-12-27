//! The "My instance" page.

use std::rc::Rc;

use rune::{El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, SegmentedControl, TextInput};

use super::{circles, groups, header, layout, load, mutual, phone, rows, table};
use crate::features::now::info::now_ms;
use crate::features::now::places::menu;
use crate::i18n::{self, display, display_with};
use crate::location::parse_location;
use crate::playerlist::Scope;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::{self, icons};

/// How many share friends, then "mostly from the communities of ...", when they
/// have a circle or two between them.
fn circle_summary(s: &State, k: &Kit, count: String) -> Vec<El> {
    let found = mutual::room_circles(s);
    let words = |value: String| text(value).font(k.ty.small).color(k.c.text_muted);
    if found.is_empty() {
        return vec![words(count).wrap().shrink().min_w(0.0)];
    }
    // One text, so that where it wraps no line starts with the dot.
    let prefix = display("view.player_list.mutual_friends.circles_prefix");
    let mut out = vec![words(format!("{count} \u{b7} {prefix}")).wrap().shrink().min_w(0.0)];
    let circles = &s.features.now.players.scan.circles;
    out.extend(found.into_iter().map(|circle| {
        row()
            .gap(4.0)
            .items_center()
            .min_w(0.0)
            .child(el().size(8.0, 8.0).radius(4.0).fill(circles::colour(circle, s.dark)))
            .child(text(circles.label(circle).to_owned()).font(k.ty.small).color(k.c.text_base).truncate())
    }));
    let suffix = display("view.player_list.mutual_friends.circles_suffix");
    if !suffix.is_empty() {
        out.push(words(suffix));
    }
    out
}

/// The mutual-friend button, then progress and hide while it shows.
fn mutual_controls(s: &State, k: &Kit) -> Vec<El> {
    let scan = &s.features.now.players.scan;
    let button = |key: &str, label: String, press: fn(&mut State)| {
        Button::new(label)
            .control_size(ControlSize::Regular)
            .variant(ButtonVariant::Neutral)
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
        if has_pending {
            out.push(start(query));
        }
        let label = display("view.player_list.mutual_friends.hide");
        out.push(if ui::phone() {
            // An icon, so that the bar stays one line.
            IconButton::new(&icons::EYE_OFF)
                .variant(IconButtonVariant::GhostMuted)
                .label(label.clone())
                .help(label)
                .on_press(mutual::hide)
                .build(k)
                .key("players-mutual-hide")
        } else {
            button("players-mutual-hide", label, mutual::hide)
        });
    }
    out
}

/// What the scan has to say, on a line of its own that wraps.
fn mutual_notes(s: &State, k: &Kit) -> Vec<El> {
    let scan = &s.features.now.players.scan;
    let words = |value: String| text(value).font(k.ty.small).color(k.c.text_muted);
    let mut out = Vec::new();
    if scan.graph_running {
        out.push(words(display("view.player_list.mutual_friends.graph_fetch_running")));
    }
    if let Some(count) = mutual::matched(s).filter(|_| !scan.running()) {
        let count = count.to_string();
        let summary = display_with("view.player_list.mutual_friends.summary", &[("count", &count)]);
        out.extend(circle_summary(s, k, summary));
    }
    if mutual::needs_graph(s) {
        out.push(
            Button::new(display("mutual_graph_hint.build"))
                .control_size(ControlSize::Regular)
                .variant(ButtonVariant::Neutral)
                .on_press_tx(|s: &mut State, tx| {
                    mutual::stop(s);
                    crate::features::mutual::fetch_now(s, tx);
                    crate::shell::go(s, Route::ChartsMutual, tx);
                })
                .build(k)
                .key("players-mutual-build"),
        );
    }
    out
}

/// The width from which who is listed and the search share a line.
const ONE_LINE: f32 = 1100.0;

/// Below this the table would hide the marks, the platform and the languages
/// past its edge, so the players are two-line rows (a phone, a portrait screen).
const TABLE: f32 = 860.0;

fn as_rows(s: &State) -> bool {
    ui::phone() || crate::shell::page_width(s) < TABLE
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
    let two_lined = as_rows(s);
    let chips = two_lined.then(|| {
        let open = rows::scope(s);
        ui::chip_bar(
            "players-scope",
            Scope::ALL.into_iter().zip(&labels).enumerate().map(|(at, (scope, label))| {
                ui::chip(k, &format!("players-scope-{at}"), label, scope == open, move |s, _| {
                    s.features.now.players.scope = Some(scope);
                })
            }),
        )
    });
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let selected = Scope::ALL.iter().position(|scope| *scope == rows::scope(s));
    let scopes = SegmentedControl::new(&labels, selected)
        .label(i18n::t("ui.now.player_scope", "Which players"))
        .fit()
        .on_pick(|s: &mut State, i, _| s.features.now.players.scope = Scope::ALL.get(i).copied())
        .build(k)
        .key("players-scope");
    let search = TextInput::new(&players.query).leading_icon(&icons::SEARCH)
        .placeholder(display("common.actions.search"))
        .label(display("common.actions.search"))
        .on_edit(|s: &mut State| &mut s.features.now.players.query)
        .build(k)
        .key("players-search");
    let wide = crate::shell::page_width(s) >= ONE_LINE;
    let search = ui::search_box(search, 180.0);
    // Leaves room for the longest button, so that the bar stays one line.
    let mut second = vec![if ui::phone() { search.min_w(90.0) } else { search }];
    second.extend(mutual_controls(s, k));
    second.extend((!ui::phone()).then(|| el().grow(1.0)));
    second.extend(groups::controls(s, k, layer));
    let line = || row().w_full().px(crate::ui::edge()).pb(8.0).gap(6.0).items_center();
    let notes = mutual_notes(s, k);
    let notes = (!notes.is_empty()).then(|| line().flex_wrap().children(notes));
    if let Some(chips) = chips {
        return col().w_full().child(chips).child(line().flex_wrap().children(second)).children(notes);
    }
    let columns = layout::columns_button(s, k, layer);
    let mut first = vec![scopes];
    if wide {
        first.append(&mut second);
        first.push(columns);
    } else {
        first.extend([el().grow(1.0), columns]);
    }
    col()
        .w_full()
        .child(ui::filter_bar(first))
        .children((!second.is_empty()).then(|| line().children(second)))
        .children(notes)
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
    let all = rows::all_rc(s);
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
            let shown = rows::shown(s, &all, now);
            if shown.is_empty() {
                ui::empty(k, &icons::SEARCH, &display("common.no_matching_records"), "", None)
                    .key("players-no-match")
            } else if as_rows(s) {
                phone::list(k, Rc::new(shown), now)
            } else {
                table::build(s, k, Rc::new(shown), now)
            }
        }
    };
    let mut body = body.child(el().key("players-body").w_full().px(if as_rows(s) { 4.0 } else { ui::edge() }).grow(1.0).h(0.0).child(content));
    body = body.child(layout::header_menu(s, k, layer)).children(menu::build(s, k, layer, true));
    ui::page("now-players", None, body)
}
