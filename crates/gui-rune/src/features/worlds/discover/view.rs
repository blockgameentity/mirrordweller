//! The Discover page: what to search, how, and what came back.

use rune::{El, Key, TextEdit, col, el};
use rune_kit::{
    Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu, MenuItem, Select, SelectAppearance, Switch, TextInput,
};

use super::{host, hot, hot_view, providers, results};
use crate::ui::ClearWhen as _;
use crate::i18n;
use crate::searchsizes::Tab;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

/// The width from which what to search and how share a line.
const ONE_LINE: f32 = 1300.0;

const TABS: [Option<Tab>; 5] =
    [None, Some(Tab::User), Some(Tab::World), Some(Tab::Avatar), Some(Tab::Group)];

pub fn actions(s: &State, k: &Kit, _layer: &mut Vec<El>) -> Vec<El> {
    let page = &s.features.worlds.discover;
    if page.tab.is_none() {
        let again = i18n::display(if page.hot.discover {
            "view.search.hot.shuffle"
        } else {
            "common.actions.refresh"
        });
        return vec![
            rune_kit::IconButton::new(&icons::REFRESH_CW)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .label(again.clone())
                .help(again)
                .disabled(page.hot.feed().load == Load::Loading)
                .on_press(|s: &mut State| hot::load(s, true))
                .build(k)
                .key("discover-refresh"),
        ];
    }
    let empty = page.text.text.is_empty() && Tab::ALL.iter().all(|t| page.results(*t).query.is_none());
    if empty && page.category.is_none() {
        return Vec::new();
    }
    vec![
        Button::new(i18n::display("view.search.clear_results_tooltip"))
            .icon(&icons::X)
            .variant(ButtonVariant::Neutral)
            .on_press(host::clear)
            .build(k)
            .key("discover-clear"),
    ]
}

fn tabs(s: &State, k: &Kit) -> Vec<El> {
    let chosen = s.features.worlds.discover.tab;
    TABS.into_iter()
        .map(|tab| {
            let name = tab.map_or("hot", Tab::key);
            ui::chip(
                k,
                &format!("discover-tab-{name}"),
                &i18n::display(&format!("view.search.{name}.header")),
                chosen == tab,
                move |s: &mut State, tx| host::set_tab(s, tab, tx),
            )
        })
        .collect()
}

fn hot_bar(s: &State, k: &Kit) -> Vec<El> {
    let discover = s.features.worlds.discover.hot.discover;
    [(false, "active"), (true, "discover")]
        .into_iter()
        .map(|(mode, name)| {
            ui::chip(
                k,
                &format!("hot-mode-{name}"),
                &if mode {
                    // React says "Discover", which is also the tab's name here.
                    i18n::t("ui.worlds.hot_suggested", "Suggested")
                } else {
                    i18n::display(&format!("view.search.hot.{name}"))
                },
                discover == mode,
                move |s: &mut State, _tx| {
                    s.features.worlds.discover.hot.discover = mode;
                    hot::load(s, false);
                },
            )
        })
        .collect()
}

fn box_(s: &State, k: &Kit, tab: Tab) -> El {
    let hint = i18n::display(if tab == Tab::Avatar {
        "view.search.avatar.search_placeholder_avatar"
    } else {
        "view.search.search_placeholder"
    });
    TextInput::new(&s.features.worlds.discover.text)
        .placeholder(hint.clone())
        .label(hint)
        .leading_icon(&icons::SEARCH)
        .clear_when_filled(&s.features.worlds.discover.text.text)
        .width(if ui::phone() { None } else { Some(240.0) })
        .on_key(|s: &mut State, event, tx| {
            if event.key != Key::Enter {
                return false;
            }
            host::search(s, tx);
            true
        })
        // Typed text is a search of its own, not one within a category.
        .on_change(|s: &mut State, _tx| s.features.worlds.discover.category = None)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.worlds.discover.text })
        .build(k)
        .key("discover-search")
}

fn category_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let page = &s.features.worlds.discover;
    let title = i18n::display("view.search.world.category");
    let label = page
        .category
        .and_then(|at| page.categories.get(at))
        .map_or_else(|| title.clone(), |c| c.name.clone());
    let trigger = Button::new(label)
        .icon(&icons::LIST_FILTER)
        .variant(ButtonVariant::Neutral)
        .disabled(page.categories.is_empty())
        .on_press(|s: &mut State| s.ui.toggle("discover-category"))
        .build(k)
        .key("discover-category-button");
    let mut menu = Menu::new("discover-category")
        .trigger(trigger)
        .open(s.ui.is_open("discover-category"))
        .on_close(|s: &mut State| s.ui.open = None)
        .group_label(title);
    for (at, category) in page.categories.iter().enumerate() {
        menu = menu.item(
            MenuItem::new(category.name.clone())
                .checked(page.category == Some(at))
                .on_select_tx(move |s: &mut State, tx| host::set_category(s, Some(at), tx)),
        );
    }
    menu.build(k, layer)
}

fn provider_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let config = &s.features.worlds.discover.providers;
    let title = i18n::display("view.search.label.avatar_provider");
    // The host says enough, unless two providers share one.
    let hosts: Vec<String> = config.list.iter().map(|url| host_of(url)).collect();
    let alike = hosts.iter().enumerate().any(|(at, host)| hosts[..at].contains(host));
    let names = if alike { config.list.clone() } else { hosts };
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    let current = config.list.iter().position(|url| *url == config.selected).map(|at| labels[at]);
    let known: Vec<(String, String)> = names.iter().cloned().zip(config.list.iter().cloned()).collect();
    let picker = Select::new("discover-provider", &labels)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&labels))
        .appearance(SelectAppearance::Field)
        .width(220.0)
        .label(i18n::display("view.search.avatar.search_provider"))
        .placeholder(i18n::display("view.search.avatar.no_provider"))
        .current(current)
        .open(s.ui.is_open("discover-provider"))
        .on_toggle(|s: &mut State| s.ui.toggle("discover-provider"))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, picked: &str, _tx| {
            s.ui.open = None;
            if let Some((_, url)) = known.iter().find(|(name, _)| name == picked) {
                providers::choose(s, url.clone());
            }
        });
    let settings = IconButton::new(&icons::SETTINGS)
        .variant(IconButtonVariant::GhostMuted)
        .label(title.clone())
        .help(title)
        .on_press(providers::edit)
        .build(k)
        .key("discover-provider-settings");
    vec![picker.build(k, layer), settings]
}

/// The host of an address, short enough for a button.
fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest).to_owned()
}

fn options(s: &State, k: &Kit, layer: &mut Vec<El>, tab: Tab) -> Vec<El> {
    let page = &s.features.worlds.discover;
    match tab {
        Tab::User => vec![
            Switch::new(page.last_login)
                .label(i18n::display("view.search.user.sort_by_last_logged_in"))
                .on_toggle(|s: &mut State| {
                    let page = &mut s.features.worlds.discover;
                    page.last_login = !page.last_login;
                })
                .build(k)
                .key("discover-last-login"),
        ],
        Tab::World => vec![
            category_menu(s, k, layer),
            Switch::new(page.labs)
                .label(i18n::display("view.search.world.community_lab"))
                .on_toggle(|s: &mut State| {
                    let page = &mut s.features.worlds.discover;
                    page.labs = !page.labs;
                })
                .build(k)
                .key("discover-labs"),
        ],
        Tab::Avatar => provider_menu(s, k, layer),
        Tab::Group => Vec::new(),
    }
}

fn clear_button(k: &Kit) -> El {
    Button::new(i18n::display("empty_state.clear_search"))
        .variant(ButtonVariant::Neutral)
        .on_press(host::clear)
        .build(k)
        .key("discover-empty-clear")
}

fn body(s: &State, k: &Kit, tab: Tab) -> El {
    let page = &s.features.worlds.discover;
    let results_ = page.results(tab);
    if results_.query.is_none() {
        if tab == Tab::Avatar && page.ready && !page.providers.usable() {
            let setup = Button::new(i18n::display("empty_state.set_up_avatar_search"))
                .variant(ButtonVariant::Contrast)
                .on_press(providers::edit)
                .build(k)
                .key("discover-set-up");
            return ui::empty(
                k,
                &icons::SEARCH,
                &i18n::display("empty_state.search_avatar_title"),
                &i18n::display("empty_state.search_avatar_provider_description"),
                Some(setup),
            );
        }
        let kind = tab.key();
        return ui::empty(
            k,
            &icons::SEARCH,
            &i18n::display(&format!("empty_state.search_{kind}_title")),
            &i18n::display(&format!("empty_state.search_{kind}_description")),
            None,
        );
    }
    if let Some(state) = ui::loading(k, &results_.load, |s: &mut State, tx| host::search(s, tx)) {
        return state;
    }
    if results_.rows.is_empty() {
        return ui::empty(
            k,
            &icons::SEARCH,
            &i18n::display("empty_state.search_no_results"),
            &i18n::display("empty_state.search_try_another"),
            Some(clear_button(k)),
        );
    }
    results::list(s, tab)
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let page = &s.features.worlds.discover;
    let mut items = Vec::new();
    let content = match page.tab {
        None => {
            items.extend(hot_bar(s, k));
            hot_view::build(s, k)
        }
        Some(tab) => {
            items.push(box_(s, k, tab));
            items.extend(options(s, k, layer, tab));
            body(s, k, tab)
        }
    };
    let frame = col().w_full().h_full().min_h(0.0).child(content.grow(1.0).min_h(0.0));
    let frame = frame
        .on_layout_tx(|s: &mut State, rect, _tx| s.features.worlds.discover.width = rect[2]);
    // Exploring has two chips more, searching a box and its options.
    let line = if page.tab.is_none() { 620.0 } else { ONE_LINE };
    let wide = crate::shell::page_width(s) >= line;
    let mut first = tabs(s, k);
    if wide {
        first.push(el().w(1.0).h(18.0).mx(6.0).fill(k.c.border_muted));
    }
    let bar = if ui::phone() {
        col()
            .w_full()
            .child(ui::chip_bar("discover-tabs", first))
            .child(ui::filter_bar(items).key("discover-options").flex_wrap())
    } else {
        ui::filter_bars(wide, first, items)
    };
    ui::page("discover", Some(bar), frame)
}
