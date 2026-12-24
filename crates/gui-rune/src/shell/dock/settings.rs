//! The friends list's own settings: a popover from the dock and the dialog that
//! orders favourite groups.

use rune::{El, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Dialog, IconButton, IconButtonVariant, Kit};
use rune_kit::{Popover, Select, SelectAppearance, Switch};

use super::facts;
use super::model::FavoriteSet;
use super::prefs::{self, Sort};
use crate::features::desktop::autohide;
use crate::i18n;
use crate::shell::config;
use crate::shell::slice::{self, Shell};
use crate::state::State;
use crate::ui::icons;

const POPOVER: &str = "shell-settings";
const ORDER: &str = "shell-group-order";

/// Writes a row and reads the preferences again.
fn store(s: &mut State, key: &str, value: String) {
    config::set(s, key, value);
    slice::edit(s, |sh| sh.prefs = prefs::Prefs::read(sh));
    super::places::load_last_seen(s);
}

fn store_list(s: &mut State, key: &str, value: &[String]) {
    store(s, key, serde_json::to_string(value).unwrap_or_else(|_| "[]".to_owned()));
}

fn heading(k: &Kit, key: &str) -> El {
    text(i18n::display(key)).font(k.ty.small_medium).color(k.c.text_faint).pt(4.0)
}

fn switch(k: &Kit, label_key: &str, key: &'static str, on: bool, stored: bool) -> El {
    let label = i18n::display(label_key);
    row()
        .w_full()
        .h(28.0)
        .gap(8.0)
        .items_center()
        .child(text(label.clone()).font(k.ty.ui).color(k.c.text_base).grow(1.0).w(0.0).truncate())
        .child(
            Switch::new(on)
                .label(label)
                .on_toggle(move |s: &mut State| store(s, key, (!stored).to_string()))
                .build(k)
                .key(key),
        )
}

/// Hides the sidebar window at the screen's edge; only where the host can.
fn auto_hide(k: &Kit) -> El {
    let on = autohide::enabled();
    let label = i18n::display("side_panel.settings.auto_hide.label");
    let about = i18n::display(if autohide::paused() {
        "side_panel.settings.auto_hide.paused"
    } else {
        "side_panel.settings.auto_hide.description"
    });
    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(2.0)
                .child(text(label.clone()).font(k.ty.ui).color(k.c.text_base))
                .child(text(about).font(k.ty.small).color(k.c.text_faint).w_full().wrap()),
        )
        .child(
            Switch::new(on)
                .label(label)
                .on_toggle(move |s: &mut State| autohide::set_enabled(s, !on))
                .build(k)
                .key("auto-hide"),
        )
}

fn sort_select(k: &Kit, layer: &mut Vec<El>, at: usize, sh: &Shell) -> El {
    let id = format!("shell-sort-{at}");
    let none = i18n::display("dialog.gallery_select.none");
    let mut labels = vec![none.clone()];
    labels.extend(Sort::ALL.iter().map(|sort| i18n::display(sort.label_key())));
    let current = sh.prefs.sorts[at].map_or_else(|| none.clone(), |it| i18n::display(it.label_key()));
    // A later sort means nothing without the one before it.
    let disabled = at > 0 && sh.prefs.sorts[at - 1].is_none();
    let open = sh.submenu.as_deref() == Some(id.as_str());
    let toggle = id.clone();
    let shown = labels.clone();
    let hint = match at {
        0 => "view.settings.appearance.side_panel.sorting.placeholder",
        1 => "side_panel.settings.sort_secondary",
        _ => "side_panel.settings.sort_tertiary",
    };
    let select = Select::new(id, &labels)
        .label(i18n::display(hint))
        .appearance(SelectAppearance::Field)
        .width(268.0)
        .current(Some(&current))
        .open(open && !disabled)
        .on_toggle(move |s: &mut State| {
            let toggle = toggle.clone();
            slice::edit(s, |sh| {
                sh.submenu = (sh.submenu.as_ref() != Some(&toggle)).then_some(toggle);
            });
        })
        .on_close(|s: &mut State| slice::edit(s, |sh| sh.submenu = None))
        .on_choose(move |s: &mut State, picked: &str, _tx| {
            slice::edit(s, |sh| sh.submenu = None);
            let value = shown
                .iter()
                .position(|it| it == picked)
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| Sort::ALL.get(i))
                .map_or("", |sort| sort.stored());
            store(s, prefs::SORT_KEYS[at], value.to_owned());
        })
        .build(k, layer);
    if disabled { select.opacity(0.5) } else { select }
}

/// The selected groups; nothing stored means all of them.
fn selected(sh: &Shell, sets: &[FavoriteSet]) -> Vec<String> {
    let all = sets.iter().map(|set| set.key.clone());
    if sh.prefs.favorite_groups.is_empty() {
        all.collect()
    } else {
        all.filter(|key| sh.prefs.favorite_groups.contains(key)).collect()
    }
}

/// The selected groups in the stored order, unplaced ones last.
fn ordered(sh: &Shell, sets: &[FavoriteSet]) -> Vec<String> {
    let mut keys = selected(sh, sets);
    keys.sort_by_key(|key| {
        sh.prefs.group_order.iter().position(|it| it == key).unwrap_or(usize::MAX)
    });
    keys
}

fn favorite_rows(k: &Kit, sh: &Shell, sets: &[FavoriteSet]) -> El {
    if sets.is_empty() {
        return text(i18n::display("view.favorite.empty.no_favorite_groups_loaded"))
            .font(k.ty.small)
            .color(k.c.text_muted)
            .wrap();
    }
    let chosen = selected(sh, sets);
    col().w_full().gap(4.0).children(sets.iter().map(|set| {
        let key = set.key.clone();
        let all: Vec<String> = sets.iter().map(|it| it.key.clone()).collect();
        let mut next = chosen.clone();
        match next.iter().position(|it| *it == key) {
            Some(at) => {
                next.remove(at);
            }
            None => next.push(key.clone()),
        }
        // Everything ticked is stored as nothing, so new groups join in.
        if next.len() == all.len() {
            next.clear();
        }
        row()
            .gap(8.0)
            .items_center()
            .child(
                Checkbox::new(chosen.contains(&set.key))
                    .label(set.label.clone())
                    .on_toggle(move |s: &mut State| store_list(s, prefs::FAVORITE_GROUPS, &next))
                    .build(k)
                    .key(format!("favorite-{key}")),
            )
            .child(text(set.label.clone()).font(k.ty.ui).color(k.c.text_base).truncate())
    }))
}

fn button(k: &Kit, key: &'static str, label: String, press: impl Fn(&mut State) + 'static) -> El {
    Button::new(label).variant(ButtonVariant::Neutral).on_press(press).build(k).key(key)
}

fn body(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let sh = slice::snapshot(s);
    let sets = facts::favorite_sets(s);
    let p = &sh.prefs;
    let mut out = col()
        .key("shell-settings-body")
        .w(292.0)
        .max_h(520.0)
        .padding(12.0)
        .gap(4.0)
        .scroll(rune::ScrollSpec::default())
        .child(button(k, "refresh", i18n::display("side_panel.refresh_tooltip"), |s| {
            s.ui.open = None;
            super::actions::refresh_friends(s);
        }))
        .child(heading(k, "side_panel.settings.display"));
    if autohide::offered(s) {
        out = out.child(auto_hide(k));
    }
    out = out
        .child(switch(
            k,
            "side_panel.settings.group_by_instance",
            prefs::GROUP_BY_INSTANCE,
            p.group_by_instance,
            p.group_by_instance,
        ));
    if p.group_by_instance {
        out = out
            .child(switch(
                k,
                "side_panel.settings.show_grouped_friends",
                prefs::HIDE_GROUPED,
                !p.hide_grouped,
                p.hide_grouped,
            ))
            .child(switch(
                k,
                "side_panel.settings.same_instance_above_favorites",
                prefs::INSTANCE_ABOVE,
                p.instance_above,
                p.instance_above,
            ));
    }
    out = out
        .child(switch(
            k,
            "side_panel.settings.split_favorite_friends",
            prefs::SPLIT_FAVORITES,
            p.split_favorites,
            p.split_favorites,
        ))
        .child(switch(
            k,
            "side_panel.settings.compact_rows",
            prefs::COMPACT,
            p.compact,
            p.compact,
        ))
        .child(
            Button::new(i18n::display("side_panel.settings.advanced"))
                .variant(ButtonVariant::Neutral)
                .icon(if sh.advanced_open { &icons::CHEVRON_UP } else { &icons::CHEVRON_DOWN })
                .on_press(|s: &mut State| {
                    slice::edit(s, |sh| sh.advanced_open = !sh.advanced_open);
                })
                .build(k)
                .key("advanced"),
        );
    if sh.advanced_open {
        out = out.child(heading(k, "side_panel.settings.sorting"));
        for at in 0..3 {
            out = out.child(sort_select(k, layer, at, &sh));
        }
        out = out
            .child(heading(k, "side_panel.settings.favorites_section"))
            .child(favorite_rows(k, &sh, &sets));
        if p.split_favorites && !sets.is_empty() {
            let order = ordered(&sh, &sets);
            out = out.child(button(
                k,
                "group-order",
                i18n::display("side_panel.settings.edit_group_order"),
                move |s| {
                    let order = order.clone();
                    slice::edit(s, |sh| sh.order_draft = Some(order));
                    s.ui.open = Some(ORDER.into());
                },
            ));
        }
    }
    out.child(button(
        k,
        "custom-tabs",
        i18n::display("side_panel.settings.custom_tabs.configure"),
        super::tab_dialog::open,
    ))
}

/// The button that opens the settings, with the popover under it.
pub fn button_with_popover(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let open = s.ui.open.as_deref() == Some(POPOVER);
    let label = i18n::display("side_panel.settings.display");
    let busy = slice::read(s, |sh| sh.refreshing);
    let trigger = IconButton::new(if busy { &icons::LOADER_CIRCLE } else { &icons::SLIDERS_HORIZONTAL })
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label.clone())
        .on_press(|s: &mut State| {
            slice::edit(s, |sh| sh.submenu = None);
            s.ui.toggle(POPOVER);
        })
        .build(k)
        .key("shell-settings-button");
    let mut popover = Popover::new(POPOVER)
        .label(label)
        .trigger(trigger)
        .open(open)
        .on_close(|s: &mut State| s.ui.open = None);
    if open {
        let content = body(s, k, layer);
        popover = popover.child(content);
    }
    popover.build(k, layer)
}

/// The dialog that orders favourite groups.
pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if s.ui.open.as_deref() != Some(ORDER) {
        return;
    }
    let Some(draft) = slice::read(s, |sh| sh.order_draft.clone()) else { return };
    let sets = facts::favorite_sets(s);
    let count = draft.len();
    let lines = draft.iter().enumerate().map(|(at, key)| {
        let name = sets
            .iter()
            .find(|set| set.key == *key)
            .map_or_else(|| key.clone(), |set| set.label.clone());
        let step = |up: bool, disabled: bool| {
            let label = i18n::display_with(
                if up { "accessibility.move_item_up" } else { "accessibility.move_item_down" },
                &[("item", &name)],
            );
            let id = format!("order-{}-{key}", if up { "up" } else { "down" });
            IconButton::new(if up { &icons::ARROW_UP } else { &icons::ARROW_DOWN })
                .variant(IconButtonVariant::GhostMuted)
                .label(label.clone())
                .help(label)
                .disabled(disabled)
                .on_press(move |s: &mut State| {
                    slice::edit(s, |sh| {
                        if let Some(draft) = sh.order_draft.as_mut() {
                            let to = if up { at.saturating_sub(1) } else { at + 1 };
                            if to < draft.len() {
                                draft.swap(at, to);
                            }
                        }
                    });
                })
                .build(k)
                .key(id)
        };
        row()
            .key(format!("order-{key}"))
            .w_full()
            .h(34.0)
            .gap(4.0)
            .items_center()
            .child(text(name.clone()).font(k.ty.ui).color(k.c.text_base).grow(1.0).w(0.0).truncate())
            .child(step(true, at == 0))
            .child(step(false, at + 1 == count))
    });
    let reset = button(k, "order-reset", i18n::display("common.actions.reset"), |s| {
        store_list(s, prefs::GROUP_ORDER, &[]);
        let sets = facts::favorite_sets(s);
        slice::edit(s, |sh| sh.order_draft = Some(selected(sh, &sets)));
    });
    let confirm = Button::new(i18n::display("common.actions.confirm"))
        .variant(ButtonVariant::Contrast)
        .on_press(|s: &mut State| {
            let next = slice::edit(s, |sh| {
                let mut next = sh.order_draft.take().unwrap_or_default();
                // Groups not shown here keep their place after these.
                for key in &sh.prefs.group_order {
                    if !next.contains(key) {
                        next.push(key.clone());
                    }
                }
                next
            });
            store_list(s, prefs::GROUP_ORDER, &next);
            s.ui.open = None;
        })
        .build(k)
        .key("order-confirm");
    let lines: Vec<El> = lines.collect();
    Dialog::new(ORDER, i18n::display("side_panel.settings.edit_group_order"))
        .open(true)
        .width(380.0)
        .fit()
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(col().w_full().children(lines))
                .child(row().w_full().gap(8.0).child(reset).child(spacer()).child(confirm)),
        )
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer);
}
