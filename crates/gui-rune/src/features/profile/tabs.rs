//! The tab strip and the controls every list shares.

use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Select, TextField};

use super::lists::{self, Tab};
use super::{tab_history, tab_info, tab_lists, tab_mutual};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

pub(super) fn label(tab: Tab) -> String {
    match tab {
        Tab::Info => i18n::display("dialog.user.info.header"),
        Tab::Mutual => i18n::display("dialog.user.mutual_friends.header"),
        Tab::Groups => i18n::display("dialog.user.groups.header"),
        Tab::Worlds => i18n::display("dialog.user.worlds.header"),
        Tab::FavoriteWorlds => i18n::display("dialog.user.favorite_worlds.header"),
        Tab::Avatars => i18n::display("dialog.user.avatars.header"),
        Tab::Activity => i18n::display("dialog.user.activity.header"),
        Tab::Feed => i18n::t("ui.profile.shared_history", "Shared history"),
        Tab::Instances => i18n::display("dialog.previous_instances.header"),
        Tab::Json => i18n::display("dialog.user.json.header"),
    }
}

pub(super) fn body(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    match lists::current(s) {
        Tab::Info => tab_info::build(s, k, wide),
        Tab::Mutual => tab_mutual::build(s, k, layer, wide),
        Tab::Groups => tab_lists::groups(s, k, layer),
        Tab::Worlds => tab_lists::worlds(s, k, layer, wide),
        Tab::FavoriteWorlds => tab_lists::favorite_worlds(s, k, wide),
        Tab::Avatars => tab_lists::avatars(s, k, layer, wide),
        Tab::Activity => super::activity_view::build(s, k, layer),
        Tab::Feed => tab_history::feed(s, k),
        Tab::Instances => tab_history::instances(s, k),
        Tab::Json => tab_history::json(s, k),
    }
}

/// A short note in place of content.
pub(super) fn note(k: &Kit, message: &str) -> El {
    text(message.to_owned()).font(k.ty.ui).color(k.c.text_muted).wrap().py(12.0).w_full()
}

/// What stands in for rows that are not here, or `None` once they are.
pub(super) fn waiting(
    k: &Kit,
    load: &Load,
    have_rows: bool,
    retry: impl Fn(&mut State, &mut Tx) + 'static,
) -> Option<El> {
    match load {
        Load::Ready => None,
        Load::Idle | Load::Loading if have_rows => None,
        Load::Idle | Load::Loading => Some(
            row()
                .key("tab-loading")
                .w_full()
                .py(20.0)
                .justify_center()
                .child(rune_kit::Spinner::new().build(k)),
        ),
        Load::Failed(error) => Some(
            col().key("tab-error").w_full().gap(8.0).items_start().child(note(k, error)).child(
                Button::new(i18n::display("device_login.retry"))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press_tx(retry)
                    .build(k)
                    .key("tab-retry"),
            ),
        ),
    }
}

/// A drop-down of `(value, label)` pairs.
pub(super) fn select(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &'static str,
    current: &str,
    options: Vec<(&'static str, String)>,
    pick: impl Fn(&mut State, &'static str, &mut Tx) + Clone + 'static,
) -> El {
    let labels: Vec<String> = options.iter().map(|(_, label)| label.clone()).collect();
    let chosen = options.iter().find(|(value, _)| *value == current).map(|(_, label)| label.as_str());
    let values = options.clone();
    Select::new(key, &labels)
        .label(picker_name(key))
        .width(150.0)
        .current(chosen)
        .open(s.ui.is_open(key))
        .on_toggle(move |s: &mut State| s.ui.toggle(key))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, label, tx| {
            s.ui.open = None;
            if let Some((value, _)) = values.iter().find(|(_, known)| known == label) {
                pick(s, value, tx);
            }
        })
        .build(k, layer)
}

/// The search box of the list on `tab`.
pub(super) fn search(s: &State, k: &Kit, tab: Tab, placeholder: &str) -> El {
    let edit = s.features.profile.lists.search.get(&tab).cloned().unwrap_or_default();
    TextField::new(placeholder.to_owned(), &edit)
        .placeholder(placeholder.to_owned())
        .hide_label()
        .on_edit(move |s: &mut State| s.features.profile.lists.search.entry(tab).or_default())
        .build(k)
        .key(format!("search-{}", tab.key()))
        .w_full()
}

/// "Show more" below a list that was cut off.
pub(super) fn more(k: &Kit, tab: Tab, total: usize, shown: usize) -> Option<El> {
    (total > shown).then(|| {
        let left = total - shown;
        Button::new(format!("{} ({left})", i18n::display("dialog.group.posts.expand")))
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| s.features.profile.lists.more(tab))
            .build(k)
            .key("show-more")
    })
}

/// A small icon button that asks for a tab again.
pub(super) fn refresh(k: &Kit, tab: Tab) -> El {
    rune_kit::IconButton::new(&icons::REFRESH_CW)
        .label(i18n::display("common.actions.refresh"))
        .help(i18n::display("common.actions.refresh"))
        .on_press_tx(move |s: &mut State, tx| super::fetch::fetch(s, tab, tx))
        .build(k)
        .key(format!("refresh-{}", tab.key()))
}

/// What a screen reader calls the picker `key`, which shows only its value.
fn picker_name(key: &str) -> String {
    let hours = |end: &str| {
        let what = i18n::display("dialog.user.activity.overlap.exclude_hours");
        format!("{what}: {}", i18n::display(end))
    };
    match key {
        "activity-period" => i18n::display("dialog.user.activity.period").trim_end_matches(':').to_owned(),
        "exclude-start" => hours("ui.dates.from"),
        "exclude-end" => hours("ui.dates.to"),
        _ => i18n::display("view.my_avatars.label.sort_by"),
    }
}
