//! The Discover page: what to search, how, and what came back.

use rune::{El, Key, TextEdit, col, el, row, spacer, text};
use rune_kit::{
    Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu, MenuItem, Switch, TextInput,
};

use super::{host, hot, hot_view, providers, results};
use crate::ui::ClearWhen as _;
use crate::i18n;
use crate::searchsizes::{PAGE_SIZE_OPTIONS, Tab};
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
            Button::new(again)
                .icon(&icons::REFRESH_CW)
                .variant(ButtonVariant::Neutral)
                .disabled(page.hot.feed().load == Load::Loading)
                .on_press(|s: &mut State| hot::load(s, true))
                .build(k)
                .key("discover-refresh"),
        ];
    }
    let empty = page.text.text.is_empty() && Tab::ALL.iter().all(|t| page.results(*t).query.is_none());
    vec![
        Button::new(i18n::display("view.search.clear_results_tooltip"))
            .icon(&icons::X)
            .variant(ButtonVariant::Ghost)
            .disabled(empty && page.category.is_none())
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
        .width(Some(240.0))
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
    let label = if config.selected.is_empty() {
        i18n::display("view.search.avatar.no_provider")
    } else {
        host_of(&config.selected)
    };
    let trigger = Button::new(label)
        .variant(ButtonVariant::Neutral)
        .disabled(config.list.is_empty())
        .on_press(|s: &mut State| s.ui.toggle("discover-provider"))
        .build(k)
        .key("discover-provider-button");
    let mut menu = Menu::new("discover-provider")
        .trigger(trigger)
        .open(s.ui.is_open("discover-provider"))
        .on_close(|s: &mut State| s.ui.open = None)
        .group_label(i18n::display("view.search.avatar.search_provider"));
    for url in &config.list {
        let chosen = url.clone();
        menu = menu.item(
            MenuItem::new(url.clone())
                .checked(*url == config.selected)
                .on_select(move |s: &mut State| providers::choose(s, chosen.clone())),
        );
    }
    let settings = IconButton::new(&icons::SETTINGS)
        .variant(IconButtonVariant::GhostMuted)
        .label(title.clone())
        .help(title)
        .on_press(providers::edit)
        .build(k)
        .key("discover-provider-settings");
    vec![menu.build(k, layer), settings]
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

fn pager(s: &State, k: &Kit, layer: &mut Vec<El>, tab: Tab) -> El {
    let page = &s.features.worlds.discover;
    let results = page.results(tab);
    let size = page.sizes.get(tab);
    let loading = results.load == Load::Loading;
    let turn = |picture, name: &str, key: &str, forward: bool, enabled: bool| {
        let label = i18n::display(key);
        IconButton::new(picture)
            .variant(IconButtonVariant::Ghost)
            .label(label.clone())
            .help(label)
            .disabled(loading || !enabled)
            .on_press_tx(move |s: &mut State, tx| host::page_to(s, forward, tx))
            .build(k)
            .key(format!("discover-{name}"))
    };
    let title = i18n::display("table.pagination.rows_per_page");
    let trigger = Button::new(size.to_string())
        .variant(ButtonVariant::Ghost)
        .on_press(|s: &mut State| s.ui.toggle("discover-size"))
        .build(k)
        .key("discover-size-button");
    let mut menu = Menu::new("discover-size")
        .trigger(trigger)
        .open(s.ui.is_open("discover-size"))
        .on_close(|s: &mut State| s.ui.open = None)
        .group_label(title.clone());
    for option in PAGE_SIZE_OPTIONS {
        menu = menu.item(
            MenuItem::new(option.to_string())
                .checked(option == size)
                .on_select_tx(move |s: &mut State, tx| host::set_page_size(s, tab, option, tx)),
        );
    }
    let number = i18n::display_with(
        "table.pagination.page_number",
        &[("page", &(results.offset / size + 1).to_string())],
    );
    row()
        .w_full()
        .px(20.0)
        .py(6.0)
        .gap(8.0)
        .items_center()
        .child(text(title).font(k.ty.small).color(k.c.text_muted))
        .child(menu.build(k, layer))
        .child(spacer())
        .child(text(number).font(k.ty.small).color(k.c.text_muted))
        .child(turn(
            &icons::CHEVRON_LEFT,
            "previous",
            "table.pagination.previous",
            false,
            results.offset > 0,
        ))
        .child(turn(&icons::CHEVRON_RIGHT, "next", "table.pagination.next", true, page.has_next(tab)))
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
    if page.visible(tab).is_empty() {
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
    let mut frame = col().w_full().h_full().min_h(0.0).child(content.grow(1.0).min_h(0.0));
    if let Some(tab) = page.tab.filter(|tab| page.results(*tab).query.is_some()) {
        frame = frame.child(pager(s, k, layer, tab));
    }
    let frame = frame
        .on_layout_tx(|s: &mut State, rect, _tx| s.features.worlds.discover.width = rect[2])
        .on_key(|s: &mut State, event, tx| {
            let forward = match event.key {
                Key::Right => true,
                Key::Left => false,
                _ => return false,
            };
            host::page_to(s, forward, tx);
            true
        });
    let wide = crate::shell::page_width(s) >= ONE_LINE;
    let mut first = tabs(s, k);
    if wide {
        first.push(el().w(1.0).h(18.0).mx(6.0).fill(k.c.border_muted));
    }
    let bar = ui::filter_bars(wide, first, items);
    ui::page("discover", Some(bar), frame)
}
