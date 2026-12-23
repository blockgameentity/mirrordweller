//! The host calls that fill the page: the same ones the React screenshots page
//! made.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use rune::Tx;
use serde_json::Value;
use vrcx_0_contracts::ConfigWriteEntry;
use vrcx_0_contracts::friend_log::FriendLogHistoryQueryInput;
use vrcx_0_core::screenshots::{ScreenshotFilter, ScreenshotLibraryScanStatus};

use super::model::{self, FAVORITES, PEOPLE, TIMELINE};
use super::state::{Density, Library, Mode, Shot};
use crate::state::State;
use crate::store::Load;

pub const FOLDER_KEY: &str = "screenshotGalleryFolder";
pub const LAYOUT_KEY: &str = "screenshotSearchResultLayout";
pub const DETAILS_KEY: &str = "VRCX_0_ScreenshotDetailsVisible";
pub const DENSITY_KEY: &str = "VRCX_0_ScreenshotGridDensity";
pub const SORT_KEY: &str = "VRCX_0_ScreenshotGridSort";
const SCROLL_KEY: &str = "VRCX_0_ScreenshotGalleryScrollPositions";
const FACET_LIMIT: i64 = 5000;

struct Prefs {
    folder: String,
    list: bool,
    hide_details: bool,
    density: Density,
    oldest_first: bool,
    scroll: HashMap<String, f32>,
}

/// The route became visible.
pub fn opened(s: &mut State, _tx: &mut Tx) {
    if s.features.media.library.prefs_loaded {
        scan(s, false);
        return;
    }
    s.backend.blocking(
        "media_preferences",
        |host| {
            let stored = |key: &str| host.storage_get(key).unwrap_or_default();
            let scroll: HashMap<String, f32> =
                serde_json::from_str(&stored(SCROLL_KEY)).unwrap_or_default();
            Ok::<_, String>(Prefs {
                folder: host.config_string(FOLDER_KEY, ""),
                list: host.config_string(LAYOUT_KEY, "grid") == "list",
                hide_details: stored(DETAILS_KEY) == "false",
                density: Density::parse(&stored(DENSITY_KEY)),
                oldest_first: stored(SORT_KEY) == "captured-asc",
                scroll,
            })
        },
        |s, result, _tx| {
            let media = &mut s.features.media;
            media.library.prefs_loaded = true;
            match result {
                Ok(prefs) => {
                    media.library.wanted = prefs.folder;
                    media.library.scroll = prefs.scroll;
                    media.library.density = prefs.density;
                    media.library.oldest_first = prefs.oldest_first;
                    media.search.list = prefs.list;
                    media.detail.hide_details = prefs.hide_details;
                }
                Err(error) => s.ui.toasts.error(error),
            }
            scan(s, false);
        },
    );
}

pub fn save_config(s: &State, key: &'static str, value: String) {
    s.backend.blocking(
        "media_set_config",
        move |host| host.config_set_values(vec![ConfigWriteEntry { key: key.into(), value }]),
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn save_storage(s: &State, key: &'static str, value: String) {
    s.backend.blocking(
        "media_set_storage",
        move |host| {
            host.storage_set(key.to_owned(), value);
            Ok::<_, String>(())
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn save_scroll(s: &State) {
    let value = serde_json::to_string(&s.features.media.library.scroll).unwrap_or_default();
    save_storage(s, SCROLL_KEY, value);
}

/// Looks for new and changed files, then reads the folders.
pub fn scan(s: &mut State, force: bool) {
    s.features.media.library.scan_error = None;
    s.features.media.library.scanning = true;
    s.backend.blocking(
        "app__start_screenshot_library_scan",
        move |host| Ok::<_, String>(host.start_screenshot_library_scan(force)),
        |s, result, _tx| match result {
            Ok(status) => {
                apply_scan(s, status, true);
            }
            Err(error) => {
                s.features.media.library.scanning = false;
                s.features.media.library.scan_error = Some(error);
                load_tree(s);
            }
        },
    );
}

/// A scan reported in. `first` is the answer to starting it.
pub fn apply_scan(s: &mut State, status: ScreenshotLibraryScanStatus, first: bool) {
    let library = &mut s.features.media.library;
    let finished = library.scanning && !status.running;
    library.scanning = status.running;
    library.scan_error = status.error.clone();
    library.scan = status;
    if first || finished {
        load_tree(s);
        load_favorites(s);
        load_facets(s);
    }
}

pub fn load_tree(s: &mut State) {
    let library = &mut s.features.media.library;
    library.tree_generation += 1;
    let generation = library.tree_generation;
    if library.tree.is_none() {
        library.tree_load = Load::Loading;
    }
    s.backend.blocking(
        "app__get_screenshot_folder_tree",
        |host| host.screenshots().folder_tree(),
        move |s, result, _tx| {
            if s.features.media.library.tree_generation != generation {
                return;
            }
            match result {
                Ok(tree) => {
                    let library = &mut s.features.media.library;
                    let folder =
                        model::resolve_folder(&tree, &[&library.folder, &library.wanted]);
                    let paths: HashSet<&str> =
                        tree.folders.iter().map(|folder| folder.path.as_str()).collect();
                    library
                        .scroll
                        .retain(|path, _| paths.contains(path.as_str()) || model::is_virtual(path));
                    library.tree = Some(Arc::new(tree));
                    library.tree_load = Load::Ready;
                    library.folder = folder;
                    load_images(s);
                }
                Err(error) => {
                    s.features.media.library.tree_load = Load::Failed(error);
                }
            }
        },
    );
}

/// The pictures of the chosen folder. Favorites and albums have their own.
pub fn load_images(s: &mut State) {
    let library = &mut s.features.media.library;
    library.images_generation += 1;
    let generation = library.images_generation;
    let folder = library.folder.clone();
    if folder.is_empty() || model::is_virtual(&folder) && folder != TIMELINE {
        library.images = Arc::default();
        library.images_load = Load::Ready;
        super::refresh(s);
        if folder == PEOPLE {
            load_former_friends(s);
        }
        return;
    }
    library.images_load = Load::Loading;
    super::refresh(s);
    s.backend.blocking(
        "app__get_screenshot_folder_images",
        move |host| {
            if folder == TIMELINE {
                let found = host.screenshots().query(&ScreenshotFilter::default(), None);
                found.map(|result| result.images)
            } else {
                host.screenshots().folder_images(&folder)
            }
        },
        move |s, result, _tx| {
            let library = &mut s.features.media.library;
            if library.images_generation != generation {
                return;
            }
            match result {
                Ok(images) => {
                    library.images = Arc::new(images);
                    library.images_load = Load::Ready;
                }
                Err(error) => {
                    library.images = Arc::default();
                    library.images_load = Load::Failed(error);
                }
            }
            super::refresh(s);
        },
    );
}

pub fn load_favorites(s: &mut State) {
    s.features.media.library.favorites.generation += 1;
    let generation = s.features.media.library.favorites.generation;
    s.backend.blocking(
        "app__get_favorite_screenshots",
        |host| host.screenshots().favorites(),
        move |s, result, _tx| {
            let favorites = &mut s.features.media.library.favorites;
            if favorites.generation != generation {
                return;
            }
            match result {
                Ok(found) => {
                    favorites.paths = Arc::new(found.paths.into_iter().collect());
                    favorites.images = Arc::new(found.images);
                    favorites.missing = found.missing_count;
                    if s.features.media.library.folder == FAVORITES {
                        super::refresh(s);
                    }
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

pub fn load_facets(s: &mut State) {
    s.backend.blocking(
        "app__get_screenshot_people",
        |host| {
            let filter = ScreenshotFilter::default();
            let screenshots = host.screenshots();
            let people =
                screenshots.people(&filter, FACET_LIMIT).map_err(|error| error.to_string())?;
            let worlds =
                screenshots.worlds(&filter, FACET_LIMIT).map_err(|error| error.to_string())?;
            Ok::<_, String>((people, worlds))
        },
        |s, result, _tx| match result {
            Ok((people, worlds)) => {
                s.features.media.library.people = Arc::new(people);
                s.features.media.library.worlds = Arc::new(worlds);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Who was unfriended, to file them apart in the people albums.
fn load_former_friends(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    s.backend.blocking(
        "app__friend_log_history_query",
        move |host| {
            let rows = host.local_data().friend_log_history_query(FriendLogHistoryQueryInput {
                user_id: me,
                target_user_id: String::new(),
                types: vec!["Unfriend".into()],
                excluded_types: Vec::new(),
                date_from: String::new(),
                ..Default::default()
            });
            let rows = rows.map_err(|error| error.to_string())?;
            let value = serde_json::to_value(rows).map_err(|error| error.to_string())?;
            Ok::<_, String>(
                value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|row| row.get("userId").and_then(Value::as_str))
                    .map(str::to_owned)
                    .collect::<HashSet<String>>(),
            )
        },
        |s, result, _tx| match result {
            Ok(ids) => s.features.media.library.former_friends = Arc::new(ids),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Takes deleted files out of every list.
pub fn forget(library: &mut Library, found: &mut Arc<Vec<Shot>>, paths: &[String]) {
    let gone: HashSet<&str> = paths.iter().map(String::as_str).collect();
    let keep = |list: &mut Arc<Vec<Shot>>| {
        Arc::make_mut(list).retain(|shot| !gone.contains(shot.path.as_str()));
    };
    keep(&mut library.images);
    keep(&mut library.favorites.images);
    keep(found);
    library.favorites.generation += 1;
    Arc::make_mut(&mut library.favorites.paths).retain(|path| !gone.contains(path.as_str()));
    library.selected.retain(|path| !gone.contains(path.as_str()));
}

/// Runs the search; an empty one goes back to the folders.
pub fn search(s: &mut State) {
    let media = &mut s.features.media;
    media.search.generation += 1;
    let generation = media.search.generation;
    media.library.selected.clear();
    media.library.anchor = None;
    media.search.error = None;
    if media.search.scope.is_empty() {
        media.search.loading = false;
        media.search.found = Arc::default();
        media.search.without_people = 0;
        media.library.mode = Mode::Browse;
        super::refresh(s);
        return;
    }
    media.search.loading = true;
    media.library.mode = Mode::Results;
    let filter = media.search.scope.filter();
    super::refresh(s);
    s.backend.blocking(
        "app__query_screenshots",
        move |host| host.screenshots().query(&filter, None),
        move |s, result, _tx| {
            let search = &mut s.features.media.search;
            if search.generation != generation {
                return;
            }
            search.loading = false;
            match result {
                Ok(found) => {
                    search.without_people = found.without_people;
                    search.found = Arc::new(found.images);
                }
                Err(error) => {
                    search.found = Arc::default();
                    search.error = Some(error);
                }
            }
            super::refresh(s);
        },
    );
}
