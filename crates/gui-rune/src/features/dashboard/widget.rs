//! The frame every widget shares: header, settings and the states without rows.

use rune::{El, ScrollSpec, col, el, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit};
use serde_json::{Map, Value};

use super::data::{self, Query};
use super::{Address, instance, lists, names, storage};
use crate::dashboard::{
    INSTANCE_COLUMN_DEFINITIONS, definition, filter_active, known_instance_columns, next_filter_config,
    next_instance_column_config, panel_config, resolve_panel_key, widget_panel_value,
};
use crate::i18n;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::{self, icons};

/// The key every element of one widget starts with.
#[must_use]
pub fn prefix(address: Address) -> String {
    format!("widget-{}-{}", address.0, address.1)
}

pub fn widget(s: &State, k: &Kit, value: &Value, address: Address) -> El {
    let key = resolve_panel_key(Some(value)).unwrap_or_default();
    let query = data::query_of(value);
    let cell = query.as_ref().and_then(|q| s.features.dashboard.data.get(q));
    let (title, glyph) = definition(Some(&key)).map_or_else(
        || (String::new(), &icons::LAYOUT_DASHBOARD),
        |found| (names::name(found), names::glyph(found)),
    );
    let route = definition(Some(&key)).and_then(names::route).unwrap_or(Route::Dashboard);
    let count = cell.map_or(0, |cell| cell.lines.len());
    let open = s.features.dashboard.menu == Some(address);
    let pre = prefix(address);

    // While editing they stand beside the rows.
    let configure = s.features.dashboard.draft.is_none().then(|| IconButton::new(&icons::SETTINGS)
        .variant(IconButtonVariant::GhostMuted)
        .label(i18n::display("common.actions.configure"))
        .help(i18n::display("common.actions.configure"))
        .expanded(open)
        .on_press(move |s: &mut State| {
            let menu = &mut s.features.dashboard.menu;
            *menu = (*menu != Some(address)).then_some(address);
        })
        .build(k)
        .key(format!("{pre}-configure"))
        .size(24.0, 24.0));
    let no_history = key == "widget:feed" && s.features.dashboard.prefs.no_history;
    let warning = no_history.then(|| {
        text(i18n::t("ui.dashboard.history_off", "Feed history is off"))
            .font(k.ty.small)
            .color(k.c.warning.fg)
    });
    let header = super::panel::head(
        k,
        format!("{pre}-open"),
        glyph,
        title,
        count,
        route,
        warning.into_iter().chain(configure),
    );

    let menu = open.then(|| {
        settings(k, value, address)
            .px(8.0)
            .py(6.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
    });
    // One scrolling column, so the settings push the rows down instead of
    // sharing the panel with them.
    let content = body(s, k, value, &key, query.as_ref(), address);
    let body = col()
        .key(format!("{pre}-body"))
        .children(menu)
        .child(content.w_full().grow(1.0))
        .scroll(ScrollSpec::default());
    col()
        .key(pre)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(header)
        .child(body.w_full().grow(1.0).min_h(0.0))
}

/// Why a widget has no rows to show.
pub fn message(k: &Kit, title: &str, detail: &str) -> El {
    col().center().px(16.0).gap(4.0).child(el()).child(
        col()
            .items_center()
            .gap(4.0)
            .max_w(320.0)
            .child(text(title.to_owned()).font(k.ty.ui_medium).color(k.c.text_base))
            .child(text(detail.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap()),
    )
}

fn body(
    s: &State,
    k: &Kit,
    value: &Value,
    key: &str,
    query: Option<&Query>,
    address: Address,
) -> El {
    // (unavailable, failed, loading, empty, why empty)
    let words = match key {
        "widget:feed" => [
            "view.dashboard.error.feed_unavailable",
            "view.dashboard.error.feed_widget_failed",
            "view.dashboard.loading.loading_feed_widget",
            "view.dashboard.empty.no_feed_rows",
            "view.dashboard.label.the_current_filter_set_did_not_return_any_recent_feed_activity",
        ],
        "widget:game-log" => [
            "view.dashboard.error.game_log_unavailable",
            "view.dashboard.error.game_log_widget_failed",
            "view.dashboard.loading.loading_game_log_widget",
            "view.dashboard.empty.no_game_log_rows",
            "view.dashboard.label.the_current_filter_set_did_not_return_any_recent_game_log_activity",
        ],
        _ => [
            "view.dashboard.label.instance_widget_idle",
            "view.dashboard.error.instance_widget_failed",
            "view.dashboard.loading.loading_instance_widget",
            "view.dashboard.label.instance_widget_idle",
            "view.dashboard.error.current_players_are_not_available_yet",
        ],
    };
    let say = |key: &str| i18n::display(key);
    if !s.signed_in {
        let why = match key {
            "widget:feed" => "view.dashboard.label.sign_in_before_the_dashboard_can_query_feed_rows",
            _ => "view.dashboard.label.sign_in_before_the_dashboard_can_query_game_log_rows",
        };
        return message(k, &say(words[0]), &say(why));
    }
    if key == "widget:instance" && !s.store.connection.game_running {
        let why = "view.dashboard.action.start_vrchat_before_the_dashboard_can_rebuild_the_current_instance_roster";
        return message(k, &say(words[0]), &say(why));
    }
    let cell = query.and_then(|q| s.features.dashboard.data.get(q));
    let Some(cell) = cell else { return message(k, &say(words[2]), "") };
    if let Load::Failed(error) = &cell.load {
        return message(k, &say(words[1]), error);
    }
    let empty = if key == "widget:instance" {
        cell.room.players.is_empty()
    } else {
        cell.lines.is_empty()
    };
    if empty {
        return if cell.load == Load::Ready {
            message(k, &say(words[3]), &say(words[4]))
        } else {
            message(k, &say(words[2]), "")
        };
    }
    let config = Value::Object(panel_config(Some(value)));
    match key {
        "widget:instance" => instance::rows(s, k, &cell.room, &config, address),
        "widget:feed" => lists::feed(s, k, &cell.lines, &config, address),
        _ => lists::game_log(s, k, &cell.lines, &config, address),
    }
}

/// The widget's settings, as toggles. Also the editor's side column.
pub fn settings(k: &Kit, value: &Value, address: Address) -> El {
    let key = resolve_panel_key(Some(value)).unwrap_or_default();
    let config = Value::Object(panel_config(Some(value)));
    let pre = prefix(address);
    let toggle = |id: &str, label: String, on: bool, next: Map<String, Value>| {
        let value = widget_panel_value(&key, &Value::Object(next));
        ui::chip(k, &format!("{pre}-set-{id}"), &label, on, move |s: &mut State, tx| {
            storage::set_panel(s, address.0, address.1, value.clone(), tx);
        })
    };
    let title = |key: &str| {
        text(i18n::display(key)).font(k.ty.small_medium).color(k.c.text_faint).w_full()
    };
    let with = |name: &str, entry: Value| {
        let mut next = config.as_object().cloned().unwrap_or_default();
        next.insert(name.to_owned(), entry);
        next
    };
    let flag = |name: &str| config.get(name) == Some(&Value::Bool(true));
    let mut out = col().gap(6.0);
    if key == "widget:instance" {
        let columns = known_instance_columns(Some(&config));
        let chips = INSTANCE_COLUMN_DEFINITIONS.iter().map(|(column, label, _)| {
            let on = columns.iter().any(|c| c == column);
            toggle(column, i18n::display(label), on, next_instance_column_config(&config, column))
        });
        return out
            .child(title("view.dashboard.label.visible_columns"))
            .child(row().w_full().gap(4.0).flex_wrap().children(chips));
    }
    let feed = key == "widget:feed";
    let (types, group, heading): (&[&str], &str, &str) = if feed {
        (&data::FEED_TYPES, "view.feed.filters", "view.dashboard.label.feed_filters")
    } else {
        (&data::LOG_TYPES, "view.game_log.filters", "view.dashboard.label.game_log_filters")
    };
    let all = data::filters(&config, types).is_empty();
    let every = toggle("all", i18n::display("view.dashboard.label.all"), all, with("filters", Value::Array(Vec::new())));
    let chips = types.iter().map(|kind| {
        toggle(
            kind,
            i18n::display(&format!("{group}.{kind}")),
            !all && filter_active(Some(&config), kind),
            next_filter_config(&config, kind, types),
        )
    });
    out = out
        .child(title(heading))
        .child(row().w_full().gap(4.0).flex_wrap().child(every).children(chips));
    let mut extra = Vec::new();
    if feed {
        let on = flag("favoritesOnly");
        extra.push(toggle(
            "favorites",
            i18n::display("view.feed.label.favorites_only"),
            on,
            with("favoritesOnly", Value::Bool(!on)),
        ));
        let on = flag("showType");
        extra.push(toggle(
            "type",
            i18n::display("view.dashboard.action.show_type_column"),
            on,
            with("showType", Value::Bool(!on)),
        ));
    } else {
        let on = flag("showDetail");
        extra.push(toggle(
            "detail",
            i18n::display("view.dashboard.action.show_detail"),
            on,
            with("showDetail", Value::Bool(!on)),
        ));
    }
    out.child(row().w_full().gap(4.0).flex_wrap().children(extra))
}
