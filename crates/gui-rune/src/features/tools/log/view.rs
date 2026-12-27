//! The log page: which file, the filters, the entries and what to do with the
//! selected ones.

use rune::{El, TextEdit, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem, Select,
    SelectAppearance, TextInput, context_menu,
};

use super::{
    File, clear_categories, copy, follow, load, pick_file, rows, set_follow, toggle_all, toggle_case,
    toggle_category, toggle_level, toggle_regex,
};
use crate::ui::ClearWhen as _;
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};
use crate::vrchatlog::{self, Entry};

fn say(key: &str) -> String {
    i18n::display(&format!("view.tools.vrchat_log.{key}"))
}

fn file_label(file: &File) -> String {
    vrchatlog::file_label(&file.name, file.size as f64, file.latest, &say("latest"))
}

pub fn actions(s: &State, k: &Kit) -> Vec<El> {
    let log = &s.features.tools.log;
    if log.unavailable.is_some() {
        return Vec::new();
    }
    let follow = log.prefs.follow_latest;
    let refresh = i18n::display("common.actions.refresh");
    let open = i18n::t("ui.tools.open_log_folder", "Open folder");
    vec![
        ui::chip(k, "log-follow", &say("follow_latest"), follow, move |s, tx| {
            set_follow(s, !follow, tx);
        }),
        IconButton::new(&icons::FOLDER_OPEN)
            .variant(IconButtonVariant::GhostMuted)
            .label(open.clone())
            .help(open)
            .on_press(open_folder)
            .build(k)
            .key("log-open-folder"),
        IconButton::new(&icons::REFRESH_CW)
            .variant(IconButtonVariant::GhostMuted)
            .label(refresh.clone())
            .help(refresh)
            .on_press(load::refresh)
            .build(k)
            .key("log-refresh"),
    ]
}

/// The logs live in VRChat's data folder.
fn open_folder(s: &mut State) {
    s.backend.blocking(
        "app__open_vrc_app_data_folder",
        |_| {
            vrcx_0_host_desktop::shell_actions::open_vrc_app_data_folder()
                .map_err(|e| e.to_string())
        },
        |s, result, _tx| match result {
            Ok(true) => {}
            Ok(false) => s.ui.toasts.error(i18n::display("message.file.folder_missing")),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn file_select(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let log = &s.features.tools.log;
    let id = "log-file";
    let labels: Vec<String> = log.files.iter().map(file_label).collect();
    let current = log.files.iter().find(|f| f.name == log.selected_file).map(file_label);
    // On a line of its own on a phone, and short enough in half a dashboard for the rest
    // of the bar to stay beside it.
    let width = if ui::phone() {
        crate::shell::page_width(s) - ui::edge() * 2.0
    } else if ui::measure::room().is_some() {
        220.0
    } else {
        300.0
    };
    Select::new(id, &labels)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&labels))
        .label(say("file_placeholder"))
        .placeholder(say("file_placeholder"))
        .appearance(SelectAppearance::Field)
        .width(width)
        .current(current.as_deref())
        .open(s.ui.is_open(id))
        .on_toggle(move |s: &mut State| s.ui.toggle(id))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(|s: &mut State, picked: &str, _tx| {
            let files = &s.features.tools.log.files;
            let name = files.iter().find(|f| file_label(f) == picked).map(|f| f.name.clone());
            if let Some(name) = name {
                pick_file(s, &name);
            }
        })
        .build(k, layer)
}

fn categories(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let log = &s.features.tools.log;
    let id = "log-categories";
    let chosen = log.prefs.categories.len();
    let title = i18n::t("ui.tools.categories", "Categories");
    let label = if chosen == 0 { title } else { format!("{title} ({chosen})") };
    let button = Button::new(label)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Regular)
        .icon(&icons::FILTER)
        .on_press(move |s: &mut State| s.ui.toggle(id))
        .build(k)
        .key("log-categories-button");
    if !s.ui.is_open(id) {
        return button;
    }
    let mut menu = Menu::new(id)
        .trigger(button)
        .open(true)
        .on_close(|s: &mut State| s.ui.open = None)
        .item(
            MenuItem::new(say("clear_categories"))
                .disabled(chosen == 0)
                .on_select_tx(|s: &mut State, _| clear_categories(s)),
        );
    for category in log.category_options() {
        let on = log.prefs.categories.contains(&category);
        menu = menu.item(
            MenuItem::new(crate::vrchatlog::plain(&category).into_owned())
                .checked(on)
                .on_select_tx(move |s: &mut State, _| toggle_category(s, &category)),
        );
    }
    menu.build(k, layer)
}

fn toolbar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let log = &s.features.tools.log;
    let search = TextInput::new(&log.search)
        .label(say("search_placeholder"))
        .placeholder(say("search_placeholder"))
        .width(None)
        .leading_icon(&icons::SEARCH)
        .clear_when_filled(&log.search.text)
        .invalid(log.bad_pattern())
        .on_change(|s: &mut State, _tx| follow::searched(s))
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.tools.log.search })
        .build(k)
        .key("log-search");
    let mut first = vec![file_select(s, k, layer), ui::search_box(search, 200.0)];
    first.push(ui::chip(k, "log-case", &say("match_case"), log.prefs.search_case_sensitive, |s, _| {
        toggle_case(s);
    }));
    first.push(ui::chip(k, "log-regex", "Regex", log.prefs.search_regex, |s, _| toggle_regex(s)));

    let mut second: Vec<El> = vrchatlog::LEVELS
        .iter()
        .map(|&level| {
            let count = log.level_counts.iter().find(|(l, _)| l == level).map_or(0, |(_, n)| *n);
            let on = log.prefs.levels.iter().any(|it| it == level);
            let label = format!("{level} {count}");
            ui::chip(k, &format!("log-level-{level}"), &label, on, move |s, _| {
                toggle_level(s, level);
            })
        })
        .collect();
    second.push(categories(s, k, layer));
    if log.bad_pattern() {
        let words = i18n::t("ui.tools.bad_regex", "That regular expression is not valid.");
        second.push(text(words).font(k.ty.small).color(k.c.danger.fg));
    } else if log.total > 0 {
        let key = if log.prefs.search_query.trim().is_empty() {
            "view.tools.vrchat_log.loaded_count"
        } else {
            "view.tools.vrchat_log.matched_count"
        };
        let words = i18n::display_with(
            key,
            &[("loaded", &log.entries.len().to_string()), ("total", &log.total.to_string())],
        );
        second.push(text(words).font(k.ty.small).color(k.c.text_muted));
    }
    col()
        .key("log-toolbar")
        .w_full()
        .child(ui::filter_bar(first).key("log-files").flex_wrap().pb(8.0))
        .child(ui::chip_bar("log-levels", second))
}

fn selection_bar(s: &State, k: &Kit) -> Option<El> {
    let log = &s.features.tools.log;
    let count = log.selected.len();
    if count == 0 {
        return None;
    }
    let status = i18n::display_with(
        "view.tools.vrchat_log.selected_count",
        &[("count", &count.to_string())],
    );
    let all = if log.all_selected() { say("deselect_all") } else { say("select_all") };
    let button = |key: &'static str, label: String, variant| {
        Button::new(label).variant(variant).control_size(ControlSize::Regular).build(k).key(key)
    };
    let bar = row()
            .key("log-selection")
            .w_full()
            .px(crate::ui::edge())
            .py(8.0)
            .gap(8.0)
            .items_center()
            .child(text(status).font(k.ty.ui_medium).color(k.c.text_base).grow(1.0))
            .child(button("log-select-all", all, ButtonVariant::Neutral).on_press(toggle_all))
            .child(
                button("log-clear", i18n::display("common.actions.clear"), ButtonVariant::Neutral)
                    .on_press(|s: &mut State| s.features.tools.log.selected.clear()),
            )
            .child(
                button("log-copy", say("copy_selected"), ButtonVariant::Contrast).on_press_tx(
                    |s: &mut State, tx| {
                        let text = s.features.tools.log.selected_text();
                        copy(s, text, tx);
                    },
                ),
            );
    let rule = el().w_full().h(1.0).fill(k.c.border_muted);
    Some(col().w_full().child(rule).child(bar))
}

fn entry_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let log = &s.features.tools.log;
    let (line, at) = log.menu?;
    let entry: Entry = log.entries.iter().find(|e| e.line_number == line)?.clone();
    let item = |label: String, text: String| {
        MenuItem::new(label).icon(&icons::COPY).on_select_tx(move |s: &mut State, tx| {
            s.features.tools.log.menu = None;
            copy(s, text.clone(), tx);
        })
    };
    let anchor = el().key("log-menu-anchor").size(0.0, 0.0);
    let menu = context_menu("log-entry-menu", anchor, Some(at))
        .on_close(|s: &mut State| s.features.tools.log.menu = None)
        .item(item(say("copy_entry"), vrchatlog::entry_text(&entry)))
        .item(item(say("copy_message"), vrchatlog::entry_message_text(&entry)))
        .separator()
        .item(item(say("copy_selected"), log.selected_text()).disabled(log.selected.is_empty()));
    Some(menu.build(k, layer))
}

fn content(s: &State, k: &Kit) -> El {
    let log = &s.features.tools.log;
    if log.loading || (log.listing && log.files.is_empty()) {
        return el().key("log-loading").w_full().h_full().center().child(
            text(say("loading")).font(k.ty.small).color(k.c.text_muted),
        );
    }
    if log.files.is_empty() {
        return ui::empty(k, &icons::FILE_TEXT, &say("no_files"), &say("no_files_description"), None);
    }
    if log.entries.is_empty() {
        let detail = say("no_entries_description");
        return ui::empty(k, &icons::SEARCH, &say("no_entries"), &detail, None);
    }
    rows::list(s, k)
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let log = &s.features.tools.log;
    if let Some(reason) = &log.unavailable {
        let body = ui::empty(k, &icons::FILE_TEXT, &say("unavailable"), reason, None);
        return ui::page("vrchat-log", None, body);
    }
    let bar = toolbar(s, k, layer);
    let error = log.error.as_ref().map(|error| {
        text(error.clone()).font(crate::ui::small_print(k)).color(k.c.danger.fg).px(crate::ui::edge()).pb(8.0).wrap()
    });
    let menu = entry_menu(s, k, layer);
    let body = col()
        .key("log-body")
        .w_full()
        .h_full()
        .min_h(0.0)
        .on_layout(|s: &mut State, rect| s.features.tools.log.width = rect[2])
        .children(error)
        .child(col().key("log-content").w_full().grow(1.0).h(0.0).min_h(0.0).child(content(s, k)))
        .children(selection_bar(s, k))
        .children(menu);
    ui::page("vrchat-log", Some(bar), body)
}
