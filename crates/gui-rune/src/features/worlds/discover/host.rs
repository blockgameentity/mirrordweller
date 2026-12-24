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
use crate::searchsizes::Tab;
use crate::state::State;
use crate::store::Load;

/// How many rows one question asks for.
const STEP: u32 = 50;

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
            providers::read,
            |s, result, tx| {
                let page = &mut s.features.worlds.discover;
                if let Ok(config) = result {
                    page.providers = config;
                    page.ready = true;
                }
                // An avatar search needs its provider.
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
pub fn search(s: &mut State, _tx: &mut Tx) {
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
    run(s, tab, typed);
}

/// Picking a category searches straight away; typing again drops it.
pub fn set_category(s: &mut State, category: Option<usize>, tx: &mut Tx) {
    s.features.worlds.discover.category = category;
    s.ui.open = None;
    if category.is_some() {
        search(s, tx);
    }
}

/// Asks for the rows after those here.
pub fn more(s: &mut State, tab: Tab) {
    let results = s.features.worlds.discover.results_mut(tab);
    let Some(offset) = results.next.filter(|_| !results.adding && results.load == Load::Ready) else { return };
    results.adding = true;
    results.failed = None;
    results.request["params"]["offset"] = Value::from(offset);
    ask(s, tab);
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

fn run(s: &mut State, tab: Tab, query: String) {
    let page = &mut s.features.worlds.discover;
    let request = match tab {
        Tab::User => user_request(&query, page.last_login, STEP, 0),
        Tab::Group => group_request(&query, STEP, 0),
        Tab::World => {
            let category = page.category.and_then(|at| page.categories.get(at));
            world_request(&query, category.map(|c| &c.spec), page.labs, STEP, 0)
        }
        Tab::Avatar => Value::Null,
    };
    let results = page.results_mut(tab);
    *results = Results { seq: results.seq + 1, load: Load::Loading, query: Some(query), request, ..Results::default() };
    ask(s, tab);
}

fn ask(s: &mut State, tab: Tab) {
    let page = &s.features.worlds.discover;
    let results = page.results(tab);
    let (seq, request) = (results.seq, results.request.clone());
    let land = move |s: &mut State, result: Result<Vec<Value>, String>, _tx: &mut Tx| {
        land_results(s, tab, seq, result);
    };
    if tab == Tab::Avatar {
        let (provider, query) = (page.providers.selected.clone(), results.query.clone().unwrap_or_default());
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

/// Puts an answer after the rows that are here. The first answer finds none.
pub fn land_results(s: &mut State, tab: Tab, seq: u64, result: Result<Vec<Value>, String>) {
    let results: &mut Results = s.features.worlds.discover.results_mut(tab);
    if results.seq != seq {
        return;
    }
    let adding = std::mem::take(&mut results.adding);
    match result {
        Ok(rows) => {
            let (had, came) = (results.rows.len(), rows.len());
            let mut all = std::mem::take(&mut results.rows);
            all.extend(rows);
            results.rows = model::unique(all);
            results.load = Load::Ready;
            // A short answer is the last one, and so is one with nothing new in it.
            let go_on = tab != Tab::Avatar && came >= STEP as usize && results.rows.len() > had;
            results.next = go_on.then(|| results.next.unwrap_or(0) + STEP);
        }
        Err(error) => {
            if adding {
                results.failed = Some(error.clone());
            } else {
                results.load = Load::Failed(error.clone());
            }
            s.ui.toasts.error(format!("{}: {error}", i18n::display(failure(tab))));
        }
    }
}
