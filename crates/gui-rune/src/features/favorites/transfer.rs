//! Copying and moving the ticked items between groups.

use std::collections::BTreeMap;

use vrcx_0_application::favorites::{
    FavoriteTransferInput, FavoriteTransferItem, FavoriteTransferItemStatus,
    FavoriteTransferLocation, FavoriteTransferMode, FavoriteTransferSelectionInput,
    FavoriteTransferSelectionResult, FavoriteTransferSource, FavoriteTransferTarget,
};
use vrcx_0_core::json::RawJson;

use super::items::Item;
use super::model::{self, entity_kind, GroupView, Src};
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;

const RECOVERED_GROUP: &str = "Recovered";

/// The groups the ticked items can go to.
#[must_use]
pub fn targets(s: &State, kind: Kind, chosen: &[Item], copy: bool) -> Vec<GroupView> {
    let shown = super::groups::selected(s, kind);
    let from_remote = shown.as_ref().is_some_and(|group| group.src == Src::Remote);
    // VRChat keeps one favorite per thing, so it cannot be in a second group there.
    let taken = chosen.iter().any(|item| {
        model::remote_entry(s, &item.id).is_some()
            && !(from_remote
                && shown.as_ref().is_some_and(|group| group.key == item.group_key))
    });
    let mut groups = model::remote_groups(s, kind);
    if taken || (copy && from_remote) {
        groups.clear();
    }
    groups.extend(model::local_groups(s, kind));
    if let Some(shown) = shown {
        groups.retain(|group| !group.is(shown.src, &shown.key));
    }
    groups
}

#[must_use]
pub fn over_capacity(target: &GroupView, more: usize) -> bool {
    target.capacity > 0 && target.count + more as u64 > target.capacity
}

fn location(src: Src) -> FavoriteTransferLocation {
    match src {
        Src::Remote => FavoriteTransferLocation::Remote,
        _ => FavoriteTransferLocation::Local,
    }
}

fn group_name(src: Src, key: &str, api_name: &str) -> String {
    match src {
        Src::Remote if !api_name.is_empty() => api_name.to_owned(),
        _ => key.to_owned(),
    }
}

/// One batch for each group the items come from.
#[must_use]
pub fn batches(
    s: &State,
    kind: Kind,
    chosen: &[Item],
    to: &GroupView,
    mode: FavoriteTransferMode,
) -> Vec<FavoriteTransferInput> {
    let remote = model::remote_groups(s, kind);
    let mut by_source: BTreeMap<(&str, String), Vec<&Item>> = BTreeMap::new();
    for item in chosen.iter().filter(|item| item.src != Src::History) {
        by_source.entry((item.src.key(), item.group_key.clone())).or_default().push(item);
    }
    by_source
        .into_values()
        .filter_map(|items| {
            let first = items.first()?;
            let api_name = remote
                .iter()
                .find(|group| group.key == first.group_key)
                .map_or("", |group| group.api_name.as_str());
            Some(FavoriteTransferInput {
                kind: entity_kind(kind),
                mode,
                source: FavoriteTransferSource {
                    location: location(first.src),
                    group: group_name(first.src, &first.group_key, api_name),
                },
                target: FavoriteTransferTarget {
                    location: location(to.src),
                    group: group_name(to.src, &to.key, &to.api_name),
                    favorite_type: (to.src == Src::Remote).then(|| to.favorite_type(kind)),
                },
                items: items
                    .iter()
                    .map(|item| FavoriteTransferItem {
                        key: item.key.clone(),
                        entity_id: item.id.clone(),
                        entity: s
                            .features
                            .favorites
                            .details
                            .by_id
                            .get(&item.id)
                            .map(|detail| RawJson::from(detail.clone())),
                    })
                    .collect(),
            })
        })
        .collect()
}

pub fn run(s: &mut State, kind: Kind, src: Src, key: &str, copy: bool) {
    s.ui.open = None;
    let items = super::page::visible(s, kind);
    let chosen = super::select::ticked(s, kind, &items);
    let Some(to) = targets(s, kind, &chosen, copy).into_iter().find(|group| group.is(src, key))
    else {
        return;
    };
    let mode = if copy { FavoriteTransferMode::Copy } else { FavoriteTransferMode::Move };
    let titles: BTreeMap<String, String> =
        chosen.iter().map(|item| (item.key.clone(), item.title.clone())).collect();
    let input = FavoriteTransferSelectionInput { batches: batches(s, kind, &chosen, &to, mode) };
    s.backend.call(
        "app__favorites_transfer_selection",
        move |host| async move { host.transfer_favorite_selection(input).await },
        move |s, result: Result<FavoriteTransferSelectionResult, String>, _| {
            match result {
                Ok(result) => report(s, kind, copy, &titles, &result),
                Err(error) => s.ui.toasts.error(error),
            }
            super::data::load_local(s, kind);
        },
    );
}

fn report(
    s: &mut State,
    kind: Kind,
    copy: bool,
    titles: &BTreeMap<String, String>,
    result: &FavoriteTransferSelectionResult,
) {
    use FavoriteTransferItemStatus as Status;
    let count = |wanted: fn(&Status) -> bool| {
        result.items.iter().filter(|item| wanted(&item.status)).count()
    };
    let page = &mut s.features.favorites.pages[kind as usize];
    for item in &result.items {
        if matches!(item.status, Status::Moved | Status::Copied) {
            page.selected.remove(&item.key);
        }
    }
    let say = |key: &str, value: usize| {
        i18n::display_with(
            key,
            &[("value", &value.to_string()), ("value2", RECOVERED_GROUP)],
        )
    };
    let done = count(|status| matches!(status, Status::Moved | Status::Copied));
    if done > 0 {
        let key = if copy {
            "view.favorites.dynamic.copied_value_favorites"
        } else {
            "view.favorites.dynamic.moved_value_favorites"
        };
        s.ui.toasts.success(say(key, done));
    }
    let skipped = count(|status| matches!(status, Status::SkippedAlreadyPresent));
    let restored = count(|status| matches!(status, Status::RestoredToSource));
    let fallback = count(|status| matches!(status, Status::SavedToLocalFallback));
    let doubled = count(|status| matches!(status, Status::TargetAddedSourceDeleteFailed));
    for (value, key) in [
        (skipped, "view.favorites.dynamic.skipped_value_already_present"),
        (restored, "view.favorites.dynamic.restored_value_to_source_after_failed_move"),
        (fallback, "view.favorites.dynamic.saved_value_to_local_fallback_group"),
        (doubled, "view.favorites.dynamic.target_added_value_source_delete_failed"),
    ] {
        if value > 0 {
            s.ui.toasts.info(say(key, value));
        }
    }
    let failures: Vec<String> = result
        .items
        .iter()
        .filter(|item| matches!(item.status, Status::Failed))
        .take(5)
        .map(|item| {
            let title = titles.get(&item.key).cloned().unwrap_or_else(|| item.entity_id.clone());
            format!("{title} [{:?}]: {}", item.stage, item.message)
        })
        .collect();
    if !failures.is_empty() {
        let head = i18n::display_with(
            "view.favorites.dynamic.transferred_value_value_failed",
            &[
                ("value", &result.succeeded.to_string()),
                ("value2", &result.failed.to_string()),
            ],
        );
        s.ui.toasts.error(format!("{head}\n{}", failures.join("\n")));
    }
}
