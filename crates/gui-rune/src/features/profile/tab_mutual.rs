//! Mutual friends, as a list or as the graph of who among them knows whom.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use rune::{El, col, el};
use rune_kit::{Kit, SegmentedControl};
use serde_json::Value;

use super::lists::{self, Tab};
use super::model::{self, text as field};
use super::tab_lists::{entry, framed, grid};
use super::tabs::select;
use super::{head, prefs};
use crate::entitydialog::Kind;
use crate::features::mutual::{PersonMutual, fetch_running, person_prepare, person_view};
use crate::i18n;
use crate::state::State;

/// VRChat's stand-in for a mutual friend who does not share.
const UNDISCLOSED: &str = "usr_00000000-0000-0000-0000-000000000000";
/// `STORAGE_KEYS.userDialogMutualView`.
const VIEW: &str = "UserDialogMutualView";

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    let graph = s.features.profile.prefs.mutual_graph;
    let labels = [
        i18n::display("dialog.user.mutual_friends.view.list"),
        // Short, so the toggle and refresh share a line in the dock.
        i18n::t("ui.profile.graph", "Graph"),
    ];
    let view = SegmentedControl::new(&labels, Some(usize::from(graph)))
        .label(i18n::display("view.feed.toolbar.view_label"))
        .fit()
        .on_pick(|s: &mut State, index, _tx| {
            let graph = index == 1;
            s.features.profile.prefs.mutual_graph = graph;
            prefs::save(s, VIEW, if graph { "graph" } else { "list" }.to_owned());
        })
        .build(k)
        .key("mutual-view");
    let mut controls = vec![view];
    // The graph has no order to sort by.
    if !graph {
        controls.push(sort(s, k, layer));
    }
    let placeholder = i18n::display("dialog.user.action.search_mutual_friends");
    framed(s, k, Tab::Mutual, &placeholder, controls, |rows| {
        if graph { drawing(s, k, &rows, wide) } else { list(s, k, &rows) }
    })
}

fn sort(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    select(
        s,
        k,
        layer,
        "profile-mutual-sort",
        s.features.profile.lists.mutual_sort,
        ["alphabetical", "lastActive", "friendOrder"]
            .into_iter()
            .zip(["alphabetical", "last_active", "friend_order"])
            .map(|(value, key)| {
                (value, i18n::display(&format!("dialog.user.mutual_friends.sorting.{key}")))
            })
            .collect(),
        |s, value, _tx| s.features.profile.lists.mutual_sort = value,
    )
}

fn picture<'a>(s: &'a State, row: &'a Value) -> &'a str {
    let friend = s.store.roster.friends.get(field(row, "id"));
    friend.map_or_else(|| model::picture(row), |f| f.icon_url.as_str())
}

/// Hands the graph the people the search left, and prepares it.
pub(super) fn prepare(s: &mut State) {
    let id = s.features.profile.id.clone();
    let center = PersonMutual {
        name: head::name(s),
        image_url: model::picture(&s.features.profile.user).to_owned(),
        id,
    };
    let mutual: Vec<PersonMutual> = lists::visible(s, Tab::Mutual)
        .iter()
        .filter(|row| !matches!(field(row, "id"), "" | UNDISCLOSED))
        .map(|row| PersonMutual {
            id: field(row, "id").to_owned(),
            name: lists::name_of(row).to_owned(),
            image_url: picture(s, row).to_owned(),
        })
        .collect();
    person_prepare(s, center, &mutual);
}

fn drawing(s: &State, k: &Kit, rows: &[Value], wide: bool) -> El {
    let id = &s.features.profile.id;
    // A new element each time the people change, so it asks for them again.
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    rows.iter().for_each(|row| field(row, "id").hash(&mut hasher));
    fetch_running(s).hash(&mut hasher);
    let ask = el().key(format!("mutual-ask-{}", hasher.finish())).w_full().h(1.0).on_visible(
        |s: &mut State, on, _| {
            if on {
                prepare(s);
            }
        },
    );
    let height = if wide { 480.0 } else { 360.0 };
    col().w_full().child(ask).child(person_view(s, k, id, height))
}

fn list(s: &State, k: &Kit, rows: &[Value]) -> El {
    let cells = rows.iter().enumerate().map(|(index, row)| {
        let id = field(row, "id");
        let friend = s.store.roster.friends.get(id);
        let hidden = id == UNDISCLOSED;
        let name = if hidden {
            i18n::t("ui.profile.undisclosed", "Someone who does not share")
        } else {
            lists::name_of(row).to_owned()
        };
        let detail = friend.map_or_else(
            || super::plain_symbols(field(row, "statusDescription")),
            head::friend_whereabouts,
        );
        let open = (!hidden && !id.is_empty()).then(|| (Kind::User, id.to_owned()));
        let key = format!("mutual-{index}-{id}");
        entry(s, k, key, (picture(s, row), true), (&name, &detail), vec![], open)
    });
    grid(s, cells.collect())
}
