//! The filter bar, the type chips and the "new rows" pill.

use rune::{El, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, SegmentedControl, Spinner, TextInput};

use crate::features::invites::config;
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

use super::model::{Note, SECTIONS};
use super::view::quick_match;
use super::{Quick, load, ops};

fn save(s: &mut State, key: &'static str, value: String) {
    config::save(s, key, value);
}

fn set_types(s: &mut State, types: Vec<String>) {
    let value = serde_json::Value::from(types.clone()).to_string();
    s.features.inbox.types = types;
    s.features.inbox.more = 0;
    save(s, "VRCX_notificationTableFilters", value);
}

fn set_quick(s: &mut State, quick: Quick) {
    s.features.inbox.quick = quick;
    s.features.inbox.more = 0;
    save(s, "VRCX_notificationQuickFilter", quick.key().to_owned());
}

pub(super) fn filtered(s: &State) -> bool {
    let inbox = &s.features.inbox;
    !inbox.types.is_empty() || inbox.quick != Quick::All || !inbox.query.text.trim().is_empty()
}

pub(super) fn clear(s: &mut State) {
    s.features.inbox.query = rune::TextEdit::default();
    set_quick(s, Quick::All);
    set_types(s, Vec::new());
}

/// The width from which everything shares a line.
const ONE_LINE: f32 = 960.0;

pub(super) fn bar(s: &State, k: &Kit, all: &[Note], now: i64) -> El {
    let inbox = &s.features.inbox;
    let wide = crate::shell::page_width(s) >= ONE_LINE;
    let count = |quick| all.iter().filter(|n| quick_match(**n, quick, s.store.me(), now)).count();
    let labels = [
        i18n::display("view.notification.feed.all"),
        format!(
            "{} {}",
            i18n::display("side_panel.notification_center.group_action"),
            count(Quick::Action)
        ),
        format!("{} {}", i18n::display("view.notification.feed.unread"), count(Quick::Unread)),
    ];
    let quick = Quick::ALL.iter().position(|q| *q == inbox.quick);
    let mut types = i18n::display("view.feed.columns.types");
    if !inbox.types.is_empty() {
        types = format!("{types} {}", inbox.types.len());
    }
    let mut top = if ui::phone() {
        // In a long language the three together are wider than a phone.
        Vec::new()
    } else {
        vec![
            SegmentedControl::new(&labels, quick)
                .label(i18n::t("ui.inbox.show", "Show"))
                .fit()
                .on_pick(|s: &mut State, i, _tx| set_quick(s, Quick::ALL[i.min(2)]))
                .build(k)
                .key("quick"),
        ]
    };
    let types = ui::chip(k, "types", &types, inbox.types_open || !inbox.types.is_empty(), |s, _tx| {
        s.features.inbox.types_open = !s.features.inbox.types_open;
    });
    let search = TextInput::new(&inbox.query)
        .width(None)
        .label(i18n::display("common.actions.search"))
        .placeholder(i18n::display("common.actions.search"))
        .leading_icon(&icons::SEARCH)
        .on_edit(|s: &mut State| &mut s.features.inbox.query)
        .build(k)
        .key("search");
    let mut under = vec![if ui::phone() {
        ui::search_box(search, 0.0)
    } else {
        search.grow(1.0).max_w(if wide { 300.0 } else { f32::INFINITY })
    }];
    if filtered(s) {
        under.push(
            Button::new(i18n::display("common.actions.clear"))
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(clear)
                .build(k)
                .key("clear"),
        );
    }
    let views = [i18n::display("dialog.user.mutual_friends.view.list"), i18n::display("view.feed.modes.table")];
    let view =
        SegmentedControl::new(&views, Some(usize::from(inbox.table)))
            .label(i18n::display("view.feed.toolbar.view_label"))
            .fit()
            .on_pick(|s: &mut State, i, _tx| {
                s.features.inbox.table = i == 1;
                save(s, "VRCX_notificationView", if i == 1 { "table" } else { "list" }.to_owned());
            })
            .build(k)
            .key("view");
    let mut tools = Vec::new();
    let refresh = i18n::display("view.notification.refresh_tooltip");
    tools.push(
        IconButton::new(&icons::REFRESH_CW)
            .variant(IconButtonVariant::GhostMuted)
            .label(refresh.clone())
            .help(refresh)
            .on_press(load::refresh)
            .build(k)
            .key("refresh"),
    );
    match inbox.progress {
        Some((done, total)) => {
            tools.push(Spinner::new().build(k));
            tools.push(text(format!("{done} / {total}")).font(k.ty.small).color(k.c.text_muted));
        }
        None => {
            let label = i18n::display("side_panel.notification_center.mark_all_read");
            tools.push(
                IconButton::new(&icons::CHECK_CHECK)
                    .variant(IconButtonVariant::GhostMuted)
                    .label(label.clone())
                    .help(label)
                    .disabled(ops::markable(s).is_empty())
                    .on_press(ops::mark_all)
                    .build(k)
                    .key("mark-all"),
            );
        }
    }
    if wide {
        top.push(types);
        top.append(&mut under);
        top.extend([rune::spacer(), view]);
        top.append(&mut tools);
    } else if ui::phone() {
        // There is no room for the table here, so nothing to choose.
        under.push(types);
        under.append(&mut tools);
    } else {
        top.extend([types, rune::spacer()]);
        top.append(&mut tools);
        under.push(view);
    }
    let mut bar = col().w_full().child(if ui::phone() {
        let chips = Quick::ALL.iter().zip(&labels).enumerate().map(|(i, (pick, label))| {
            ui::chip(k, &format!("quick-{i}"), label, quick == Some(i), |s, _tx| set_quick(s, *pick))
        });
        col().w_full().child(ui::filter_bar(under)).child(ui::chip_bar("quick", chips))
    } else {
        ui::filter_bars(wide, top, under)
    });
    if let Some((done, total)) = inbox.progress {
        let part = |share: usize| el().h(2.0).w(0.0).grow(share as f32);
        bar = bar.child(
            row()
                .key("progress")
                .w_full()
                .px(crate::ui::edge())
                .role("progressbar")
                .label(format!("{done} / {total}"))
                .child(part(done.min(total)).fill(k.c.text_base))
                .child(part(total.saturating_sub(done)).fill(k.c.hover)),
        );
    }
    if !inbox.held.is_empty() {
        let label = i18n::display_with(
            "view.notification.feed.pending_count",
            &[("count", &inbox.held.len().to_string())],
        );
        bar = bar.child(
            el().key("held").w_full().pt(6.0).pb(6.0).center().child(
                Button::new(label)
                    .variant(ButtonVariant::Contrast)
                    .control_size(ControlSize::Small)
                    .icon(&icons::ARROW_UP)
                    .on_press_tx(show_held)
                    .build(k)
                    .key("show-held"),
            ),
        );
    }
    bar
}

fn show_held(s: &mut State, tx: &mut Tx) {
    s.features.inbox.held.clear();
    tx.scroll_to_y("inbox-scroll", 0.0);
}

/// The type chips, one line per section.
pub(super) fn type_panel(s: &State, k: &Kit) -> El {
    let active = &s.features.inbox.types;
    let mut panel = col().key("type-panel").w_full().px(crate::ui::edge()).pb(12.0).gap(6.0);
    for (section, types) in SECTIONS {
        let chips: Vec<El> = types
            .iter()
            .map(|kind| {
                let kind: &'static str = kind;
                let on = active.iter().any(|it| it == kind);
                ui::chip(k, kind, &ops::type_label(kind), on, move |s, _tx| {
                    let mut types = s.features.inbox.types.clone();
                    match types.iter().position(|it| it == kind) {
                        Some(index) => {
                            types.remove(index);
                        }
                        None => types.push(kind.to_owned()),
                    }
                    set_types(s, types);
                })
            })
            .collect();
        let title = i18n::display(&format!("view.notification.feed.section.{section}"));
        panel = panel
            .child(text(title).font(k.ty.small_medium).color(k.c.text_faint))
            .child(row().w_full().gap(6.0).flex_wrap().children(chips));
    }
    panel
}

