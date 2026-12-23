//! The searches themselves.

use std::sync::Arc;

use rune::{TextEdit, Tx};
use serde::de::DeserializeOwned;
use serde_json::Value;
use vrcx_0_contracts::vrchat_requests::{GroupSearchParams, UserSearchParams, WorldSearchParams};

use super::{Results, hot, model, providers};
use crate::backend::Host;
use crate::features::invites::vrchat_json;
use crate::i18n;
use crate::searchpage::{group_request, user_request, world_request};
use crate::searchsizes::{PageSizes, Tab};
use crate::state::State;
use crate::store::Load;

const SIZES_KEY: &str = "VRCX_0_SearchPageSizes";

pub fn open(s: &mut State, tx: &mut Tx) {
    // Text another part of the window wants searched for, such as Ctrl K's.
    let handed = std::mem::take(&mut s.search_query);
    let handed = handed.text.trim();
    if !handed.is_empty() {
        let page = &mut s.features.worlds.discover;
        page.tab = Some(Tab::World);
        page.text = TextEdit::new(handed.to_owned());
        page.category = None;
        page.search_when_ready = !page.ready;
    }
    if !s.features.worlds.discover.ready {
        s.backend.blocking(
            "worlds_search_prefs",
            |host| {
                let sizes = host
                    .storage_get(SIZES_KEY)
                    .and_then(|stored| serde_json::from_str::<Value>(&stored).ok());
                Ok::<_, String>((PageSizes::from_stored(sizes.as_ref()), providers::read(host)?))
            },
            |s, result, tx| {
                let page = &mut s.features.worlds.discover;
                if let Ok((sizes, config)) = result {
                    page.sizes = sizes;
                    page.providers = config;
                    page.ready = true;
                }
                // With the stored page size, or the default if it cannot be read.
                if std::mem::take(&mut page.search_when_ready) {
                    search(s, tx);
                }
            },
        );
        load_categories(s);
    } else {
        s.backend.blocking(
            "worlds_search_providers",
            providers::read,
            |s, result, _tx| match result {
                Ok(config) => providers::refresh(s, config),
                Err(error) => s.ui.toasts.error(error),
            },
        );
    }
    if !handed.is_empty() && s.features.worlds.discover.ready {
        search(s, tx);
    }
    if s.features.worlds.discover.tab.is_none() {
        hot::load(s, false);
    }
}

fn load_categories(s: &mut State) {
    s.backend.call(
        "app__vrchat_config_get",
        |host| async move { vrchat_json(host.vrchat_config().get().await) },
        |s, result, _tx| {
            if let Ok(config) = result {
                s.features.worlds.discover.categories = model::categories(&config);
            }
        },
    );
}

/// Shows a tab, searching it for the text already typed.
pub fn set_tab(s: &mut State, tab: Option<Tab>, tx: &mut Tx) {
    s.features.worlds.discover.tab = tab;
    s.ui.open = None;
    let Some(tab) = tab else {
        hot::load(s, false);
        return;
    };
    let page = &s.features.worlds.discover;
    let typed = page.text.text.trim().to_owned();
    let current = page.results(tab).query.as_deref() == Some(typed.as_str());
    if typed.is_empty() || current || (tab == Tab::Avatar && !model::long_enough_for_avatars(&typed))
    {
        return;
    }
    search(s, tx);
}

/// Searches the current tab for the text in the box, from the first page.
pub fn search(s: &mut State, tx: &mut Tx) {
    let page = &s.features.worlds.discover;
    let Some(tab) = page.tab else { return };
    let typed = page.text.text.trim().to_owned();
    // A category is a search of its own, with nothing typed.
    let by_category = tab == Tab::World && page.category.is_some();
    if typed.is_empty() && !by_category {
        return;
    }
    if tab == Tab::Avatar {
        if !model::long_enough_for_avatars(&typed) {
            s.ui.toasts.info(i18n::display("view.search.avatar.min_chars_warning"));
            return;
        }
        if !page.providers.usable() {
            s.ui.toasts.info(i18n::display("view.search.avatar.no_provider"));
            return;
        }
    }
    run(s, tab, typed, 0, tx);
}

/// Picking a category searches straight away; typing again drops it.
pub fn set_category(s: &mut State, category: Option<usize>, tx: &mut Tx) {
    s.features.worlds.discover.category = category;
    s.ui.open = None;
    if category.is_some() {
        search(s, tx);
    }
}

pub fn page_to(s: &mut State, forward: bool, tx: &mut Tx) {
    let page = &s.features.worlds.discover;
    let Some(tab) = page.tab else { return };
    let results = page.results(tab);
    let Some(query) = results.query.clone() else { return };
    if results.load == Load::Loading
        || (forward && !page.has_next(tab))
        || (!forward && results.offset == 0)
    {
        return;
    }
    let size = page.sizes.get(tab);
    let offset = if forward { results.offset + size } else { results.offset.saturating_sub(size) };
    if tab == Tab::Avatar {
        // Everything is already here.
        s.features.worlds.discover.avatars.offset = offset;
    } else {
        run(s, tab, query, offset, tx);
    }
}

pub fn set_page_size(s: &mut State, tab: Tab, size: u32, tx: &mut Tx) {
    s.ui.open = None;
    let page = &mut s.features.worlds.discover;
    page.sizes.set(tab, size);
    let stored = page.sizes.to_json().to_string();
    let query = page.results(tab).query.clone();
    s.backend.blocking(
        "app__storage_set",
        move |host| {
            host.storage_set(SIZES_KEY.to_owned(), stored);
            Ok::<_, String>(())
        },
        |_, _, _| {},
    );
    if tab == Tab::Avatar {
        s.features.worlds.discover.avatars.offset = 0;
    } else if let Some(query) = query {
        run(s, tab, query, 0, tx);
    }
}

pub fn clear(s: &mut State) {
    let page = &mut s.features.worlds.discover;
    page.text = TextEdit::default();
    page.category = None;
    for tab in Tab::ALL {
        page.results_mut(tab).reset();
    }
}

fn params<T: DeserializeOwned>(request: &Value) -> Result<T, String> {
    serde_json::from_value(request["params"].clone()).map_err(|error| error.to_string())
}

fn rows(value: Value) -> Vec<Value> {
    match value {
        Value::Array(rows) => rows,
        _ => Vec::new(),
    }
}

async fn fetch(host: Arc<Host>, tab: Tab, request: Value) -> Result<Vec<Value>, String> {
    let remote = host.vrchat_remote();
    let response = match tab {
        Tab::User => remote.search_users(params::<UserSearchParams>(&request)?).await,
        Tab::Group => remote.search_groups(params::<GroupSearchParams>(&request)?).await,
        _ => {
            let option = request["option"].as_str().map(str::to_owned);
            remote.search_worlds(params::<WorldSearchParams>(&request)?, option).await
        }
    };
    Ok(rows(vrchat_json(response)?))
}

fn failure(tab: Tab) -> &'static str {
    match tab {
        Tab::User => "view.search.toast.failed_to_search_users",
        Tab::World => "view.search.toast.failed_to_search_worlds",
        Tab::Avatar => "view.search.toast.failed_to_search_avatars",
        Tab::Group => "view.search.toast.failed_to_search_groups",
    }
}

fn run(s: &mut State, tab: Tab, query: String, offset: u32, _tx: &mut Tx) {
    let page = &mut s.features.worlds.discover;
    let size = page.sizes.get(tab);
    let request = match tab {
        Tab::User => user_request(&query, page.last_login, size, offset),
        Tab::Group => group_request(&query, size, offset),
        Tab::World => {
            let category = page.category.and_then(|at| page.categories.get(at));
            world_request(&query, category.map(|c| &c.spec), page.labs, size, offset)
        }
        Tab::Avatar => Value::Null,
    };
    let provider = page.providers.selected.clone();
    let results = page.results_mut(tab);
    results.seq += 1;
    results.load = Load::Loading;
    results.query = Some(query.clone());
    results.offset = offset;
    let seq = results.seq;
    let land = move |s: &mut State, result: Result<Vec<Value>, String>, _tx: &mut Tx| {
        land_results(s, tab, seq, result);
    };
    if tab == Tab::Avatar {
        s.backend.call(
            "app__external_api_avatar_search_get",
            move |host| providers::search(host, provider, query),
            land,
        );
    } else {
        let name = match tab {
            Tab::User => "app__vrchat_users_search",
            Tab::Group => "app__vrchat_groups_search",
            _ => "app__vrchat_worlds_search",
        };
        s.backend.call(name, move |host| fetch(host, tab, request), land);
    }
}

pub fn land_results(s: &mut State, tab: Tab, seq: u64, result: Result<Vec<Value>, String>) {
    let results: &mut Results = s.features.worlds.discover.results_mut(tab);
    if results.seq != seq {
        return;
    }
    match result {
        Ok(rows) => {
            results.rows = model::unique(rows);
            results.load = Load::Ready;
        }
        Err(error) => {
            results.rows.clear();
            results.load = Load::Failed(error.clone());
            s.ui.toasts.error(format!("{}: {error}", i18n::display(failure(tab))));
        }
    }
}
