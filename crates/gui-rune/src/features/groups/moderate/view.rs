//! The desk: the groups on the left, the chosen group's tabs on the right.

use rune::{El, FileDialogOptions, ScrollSpec, Tx, col, el, row, text};
use rune_kit::Kit;
use serde_json::Value;

use super::{Tab, load, logs_view, table};
use crate::features::groups::host::str_of;
use crate::features::groups::widgets::{choices, note, picture, words};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

fn member_count(count: i64) -> String {
    i18n::display_with(
        "host.tools_dialogs.group_moderation.member_count",
        &[("count", &count.to_string())],
    )
}

/// Reads the groups, and the chosen group with its open tab, again. The other tabs are asked
/// for when they are next opened.
fn reload_all(s: &mut State) {
    load::groups(s);
    let moderate = &mut s.features.groups.moderate;
    if moderate.group_id.is_empty() {
        return;
    }
    let open = moderate.tab as usize;
    for (at, table) in moderate.tables.iter_mut().enumerate() {
        if at != open {
            table.load = Load::Idle;
        }
    }
    load::profile(s);
}

/// Beside the page's title.
pub fn refresh(s: &State, k: &Kit) -> El {
    let moderate = &s.features.groups.moderate;
    let busy = moderate.groups_load == Load::Loading || moderate.profile_load == Load::Loading;
    ui::refresh_button(k, "moderation-groups-refresh", busy, |s, _| reload_all(s))
}

fn degraded(k: &Kit) -> El {
    let text = i18n::display("host.tools_dialogs.group_moderation.permissions_degraded");
    note(k, &text).color(k.c.warning.fg)
}

fn rail(s: &State, k: &Kit) -> El {
    let moderate = &s.features.groups.moderate;
    let title = i18n::display("host.tools_dialogs.group_moderation.rail_title");
    let mut list = col().key("moderation-groups").w_full().h(0.0).grow(1.0).scroll(ScrollSpec::default());
    for group in &moderate.groups {
        let id = group.id.clone();
        let chosen = moderate.group_id == group.id;
        let count = group.member_count.map(member_count).unwrap_or_default();
        let mut line = row()
            .key(format!("pick-{id}"))
            .role("button")
            .label(group.name.clone())
            .w_full()
            .h(44.0)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(8.0)
            .hover_fill(k.c.hover)
            .checked(chosen)
            .on_press_tx(move |s: &mut State, _| {
                if s.features.groups.moderate.group_id != id {
                    load::choose(s, &id);
                }
            })
            .child(picture(s, k, &group.icon_url, 28.0, 7.0, &icons::BOXES))
            .child(words(k, &group.name, &count));
        if chosen {
            line = line.fill(k.c.surface_raised);
        }
        list = list.child(line);
    }
    let mut out = col()
        .key("moderation-rail")
        .w(super::RAIL)
        .shrink()
        .h_full()
        .px(8.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .pl(8.0)
                .items_center()
                .h(28.0)
                .child(text(title).font(k.ty.small_medium).color(k.c.text_faint).truncate().grow(1.0).w(0.0)),
        );
    if moderate.degraded {
        out = out.child(degraded(k).px(8.0));
    }
    out.child(list)
}

fn header(s: &State, k: &Kit) -> El {
    let moderate = &s.features.groups.moderate;
    let profile = &moderate.profile;
    let listed = moderate.groups.iter().find(|group| group.id == moderate.group_id);
    let name = listed.map_or_else(|| str_of(profile, "name").to_owned(), |group| group.name.clone());
    let icon_url = listed.map_or("", |group| group.icon_url.as_str());
    let detail = match (profile["memberCount"].as_i64(), profile["onlineMemberCount"].as_i64()) {
        (Some(members), Some(online)) => i18n::display_with(
            "host.tools_dialogs.group_moderation.member_online_count",
            &[("members", &members.to_string()), ("online", &online.to_string())],
        ),
        (Some(members), None) => member_count(members),
        _ => String::new(),
    };
    row()
        .w_full()
        .px(16.0)
        .gap(10.0)
        .items_center()
        .child(picture(s, k, icon_url, 36.0, 9.0, &icons::BOXES))
        .child(words(k, &name, &detail))
}

/// The groups as chips, where the rail does not fit.
fn picker(s: &State, k: &Kit) -> El {
    let moderate = &s.features.groups.moderate;
    let ids: Vec<String> = moderate.groups.iter().map(|group| group.id.clone()).collect();
    let names = moderate.groups.iter().map(|group| group.name.clone()).collect();
    let current = ids.iter().position(|id| *id == moderate.group_id);
    let chips = choices(k, "moderation-picker", names, current, move |s, at, _| {
        if let Some(id) = ids.get(at).filter(|id| **id != s.features.groups.moderate.group_id) {
            load::choose(s, id);
        }
    });
    let mut out = col().w_full().px(16.0).gap(6.0).child(chips.w_full());
    if moderate.degraded {
        out = out.child(degraded(k));
    }
    out
}

fn tabs(s: &State, k: &Kit) -> El {
    let moderate = &s.features.groups.moderate;
    // Tabs without the permission are left out.
    let shown: Vec<Tab> = Tab::ALL.into_iter().filter(|tab| moderate.allows(*tab)).collect();
    let labels: Vec<String> = shown.iter().map(|tab| i18n::display(tab.label_key())).collect();
    let current = shown.iter().position(|tab| *tab == moderate.tab);
    row().w_full().px(16.0).child(
        choices(k, "moderation-tabs", labels, current, move |s, at, _| {
            if let Some(tab) = shown.get(at) {
                s.ui.open = None;
                load::show_tab(s, *tab);
            }
        })
        .w_full(),
    )
}

fn desk(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let moderate = &s.features.groups.moderate;
    if moderate.group_id.is_empty() {
        let title = i18n::display("host.tools_dialogs.group_moderation.select_a_group_title");
        let detail = i18n::display("host.tools_dialogs.group_moderation.select_a_group_description");
        return ui::empty(k, &icons::SHIELD_USER, &title, &detail, None);
    }
    // Asked for again, what is known stays on screen.
    if moderate.profile.is_null() || moderate.profile_load != Load::Loading {
        if let Some(state) = ui::loading(k, &moderate.profile_load, |s, _| load::profile(s)) {
            return state;
        }
    }
    let out = col().w_full().gap(10.0).child(header(s, k));
    if !moderate.allows(moderate.tab) {
        let title = i18n::display("dialog.group_member_moderation.no_permission");
        return out.h_full().child(ui::empty(k, &icons::SHIELD_USER, &title, "", None));
    }
    let body = if moderate.tab == Tab::Logs {
        logs_view::view(s, k, layer)
    } else {
        table::view(s, k, layer)
    };
    if !moderate.short() {
        return out.h_full().child(tabs(s, k)).child(col().w_full().h(0.0).grow(1.0).child(body));
    }
    // A short window scrolls the whole desk and keeps the list a usable height.
    let picked = table::selectable(moderate.tab) && !moderate.table().selected.is_empty();
    let height = if picked { 620.0 } else { 380.0 };
    let out = out.child(tabs(s, k)).child(col().w_full().h(height).child(body));
    col().key("moderation-desk").w_full().h_full().scroll(ScrollSpec::default()).child(out)
}

pub fn content(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let moderate = &s.features.groups.moderate;
    if moderate.groups.is_empty() {
        if moderate.groups_load == Load::Ready {
            let title = i18n::display("host.tools_dialogs.group_moderation.empty_title");
            let detail = i18n::display("host.tools_dialogs.group_moderation.empty_description");
            return ui::empty(k, &icons::SHIELD_USER, &title, &detail, None);
        }
        if let Some(state) = ui::loading(k, &moderate.groups_load, |s, _| load::groups(s)) {
            return state;
        }
    }
    let page = if moderate.narrow() {
        col()
            .gap(8.0)
            .child(picker(s, k))
            .child(col().w_full().h(0.0).grow(1.0).child(desk(s, k, layer)))
    } else {
        row()
            .items_start()
            .child(rail(s, k))
            .child(el().w(1.0).h_full().fill(k.c.border_muted))
            .child(col().grow(1.0).w(0.0).h_full().child(desk(s, k, layer)))
    };
    page.w_full().h_full().min_h(0.0).on_layout(|s: &mut State, rect: [f32; 4]| {
        s.features.groups.moderate.size = (rect[2], rect[3]);
    })
}

/// Saves every loaded row of the open tab as JSON.
pub fn export_json(s: &mut State, tx: &mut Tx) {
    let moderate = &s.features.groups.moderate;
    // Everything loaded, whatever the search hides.
    let rows: &[Value] = if moderate.tab == Tab::Logs {
        &moderate.logs.rows
    } else {
        &moderate.table().rows
    };
    let Ok(content) = serde_json::to_string_pretty(rows) else {
        return;
    };
    let name = format!("{}_{}.json", moderate.group_id, moderate.tab.key());
    let options = FileDialogOptions { file_name: Some(name), ..FileDialogOptions::default() }
        .filter("JSON", &["json"]);
    tx.save_file(options, move |s: &mut State, result, _| match result {
        Ok(Some(path)) => s.backend.blocking(
            "app__save_text_file",
            move |_| std::fs::write(&path, content).map_err(|e| e.to_string()),
            |s, result: Result<(), String>, _| {
                if let Err(error) = result {
                    s.ui.toasts.error(error);
                }
            },
        ),
        Ok(None) => {}
        Err(error) => s.ui.toasts.error(error.to_string()),
    });
}
