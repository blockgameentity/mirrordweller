//! The send buttons of the selection bar and the dialog that sends to one
//! channel.

use super::share_options::{Change, options};
use std::sync::Arc;

use rune::{El, ScrollSpec, col, row, spacer, text};
use rune_kit::{
    Button, ButtonVariant, Checkbox, ControlSize, Dialog, IconButton, IconButtonVariant, Kit, Menu,
    MenuItem, Select};
use vrcx_0_core::screenshots::{ScreenshotShareMessage,
    ScreenshotShareTarget, ScreenshotShareTargetInput};

use super::share::{self, Send};
use super::{share_manage, share_messages};
use crate::i18n::{display, display_with};
use crate::state::State;
use crate::ui::icons;

const MENU: &str = "media-share-menu";

/// Opens the send dialog for `paths`; with no channel yet, the channel form.
pub fn open(s: &mut State, paths: Vec<String>, target: Option<String>) {
    s.ui.open = None;
    let share = &s.features.media.share;
    let Some(first) = target
        .and_then(|id| share.targets.iter().find(|each| each.id == id))
        .filter(|each| !each.invalid)
        .or_else(|| share.targets.iter().find(|each| !each.invalid))
    else {
        share_manage::open(s);
        return;
    };
    s.features.media.share.send = Some(Send {
        paths: paths.clone(),
        target: first.id.clone(),
        fields: first.fields,
        remember: false,
        facts: Arc::default(),
    });
    s.backend.blocking(
        "app__get_screenshot_share_facts",
        move |host| host.screenshots().share_facts(&paths),
        |s, result, _tx| match result {
            Ok(facts) => {
                if let Some(send) = &mut s.features.media.share.send {
                    send.facts = Arc::new(facts);
                }
            }
            Err(error) => s.ui.toasts.error(share_messages::error_text(&error.to_string())),
        },
    );
}

fn quick(s: &State) -> Vec<ScreenshotShareTarget> {
    let targets = s.features.media.share.targets.iter();
    targets.filter(|target| target.quick && !target.invalid).cloned().collect()
}

fn send_quick(s: &mut State) {
    let paths = s.features.media.library.selected.clone();
    if s.features.media.share.targets.is_empty() {
        return share_manage::open(s);
    }
    let targets = quick(s);
    if targets.is_empty() {
        return open(s, paths, None);
    }
    share::send(s, paths, targets, None);
}

/// "Send to Discord" and its menu.
pub fn buttons(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let share = &s.features.media.share;
    let names: Vec<String> = quick(s).into_iter().map(|target| target.name).collect();
    let mut send = Button::new(display("view.tools.screenshot_share.send"))
        .icon(&icons::SEND)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .disabled(share.sending)
        .on_press(send_quick);
    if !names.is_empty() {
        send = send.help(display_with(
            "view.tools.screenshot_share.quick_tooltip",
            &[("targets", &names.join(", "))],
        ));
    }
    let more = display("view.tools.screenshot_share.more");
    let trigger = IconButton::new(&icons::CHEVRON_UP)
        .label(more.clone())
        .help(more)
        .variant(IconButtonVariant::Ghost)
        .disabled(share.sending)
        .on_press(|s: &mut State| s.ui.toggle(MENU))
        .build(k)
        .key(MENU);
    let mut menu = Menu::new(MENU)
        .trigger(trigger)
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| s.ui.open = None);
    for target in share.targets.iter() {
        let id = target.id.clone();
        let label = format!(
            "{}{}",
            if target.quick { "\u{2605} " } else { "" },
            target.name
        );
        menu = menu.item(MenuItem::new(label).icon(&icons::SEND).disabled(target.invalid).on_select(
            move |s: &mut State| {
                let paths = s.features.media.library.selected.clone();
                open(s, paths, Some(id.clone()));
            },
        ));
    }
    if !share.targets.is_empty() {
        menu = menu.separator();
    }
    menu = menu.item(
        MenuItem::new(display("view.tools.screenshot_share.manage")).icon(&icons::SETTINGS).on_select(share_manage::open),
    );
    let out = vec![send.build(k).key("media-send"), menu.build(k, layer)];
    out
}

/// Progress of a send that is taking a while.
pub fn progress(s: &State) -> Option<(String, f32)> {
    let (target, done, total) = s.features.media.share.progress.as_ref()?;
    let label = display_with(
        "view.tools.screenshot_share.progress",
        &[("target", target), ("done", &done.to_string()), ("total", &total.to_string())],
    );
    Some((label, *done as f32 / (*total).max(1) as f32))
}

fn preview(k: &Kit, at: usize, message: &ScreenshotShareMessage) -> El {
    let mut card = col()
        .key(format!("share-preview-{at}"))
        .w_full()
        .padding(10.0)
        .gap(2.0)
        .radius(8.0)
        .fill(k.c.surface_raised);
    if let Some(embed) = &message.embed {
        if let Some(title) = &embed.title {
            card = card.child(text(title.clone()).font(k.ty.body_medium).color(k.c.text_base));
        }
        for field in &embed.fields {
            card = card.child(
                text(crate::i18n::labelled(&field.name, &field.value))
                    .font(crate::ui::small_print(k))
                    .color(k.c.text_base)
                    .wrap(),
            );
        }
        let when = embed.timestamp.as_ref().and_then(|stamp| {
            chrono::DateTime::parse_from_rfc3339(stamp).ok()
        });
        if let Some(when) = when {
            card = card.child(
                text(super::model::date_time(when.timestamp_millis()))
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            );
        }
    }
    let mut foot = display_with(
        "view.tools.screenshot_share.preview.images",
        &[("count", &message.paths.len().to_string())],
    );
    if message.spoiler {
        foot = format!("{foot} \u{b7} {}", display("view.tools.screenshot_share.spoiler"));
    }
    card.child(text(foot).font(k.ty.small).color(k.c.text_faint))
}

fn confirm(s: &mut State) {
    let Some(send) = s.features.media.share.send.take() else { return };
    let targets = s.features.media.share.targets.iter();
    let Some(target) = targets.clone().find(|target| target.id == send.target).cloned() else {
        return;
    };
    if send.remember {
        share::save(
            s,
            ScreenshotShareTargetInput {
                id: Some(target.id.clone()),
                name: target.name.clone(),
                url: None,
                fields: send.fields,
                quick: target.quick,
            },
            false,
        );
    }
    share::send(s, send.paths, vec![target], Some(send.fields));
}

fn send_dialog(s: &State, k: &Kit, layer: &mut Vec<El>, send: &Send) {
    let targets: Vec<&ScreenshotShareTarget> =
        s.features.media.share.targets.iter().filter(|target| !target.invalid).collect();
    let names: Vec<&str> = targets.iter().map(|target| target.name.as_str()).collect();
    let current = targets.iter().find(|target| target.id == send.target).map(|t| t.name.as_str());
    const TARGET: &str = "share-target";
    let target_label = display("view.tools.screenshot_share.dialog.target");
    let picker = Select::new(TARGET, &names)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&names))
        .appearance(rune_kit::SelectAppearance::Field)
        .label(target_label.clone())
        .width(260.0)
        .current(current)
        .open(s.ui.is_open(TARGET))
        .on_toggle(|s: &mut State| s.ui.toggle(TARGET))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(|s: &mut State, name: &str, _| {
            s.ui.open = None;
            let media = &mut s.features.media;
            let next = media.share.targets.iter().find(|each| each.name == name);
            if let (Some(next), Some(send)) = (next, &mut media.share.send) {
                send.target = next.id.clone();
                send.fields = next.fields;
            }
        })
        .build(k, layer);
    let change: Change = Arc::new(|s, apply| {
        if let Some(send) = &mut s.features.media.share.send {
            apply(&mut send.fields);
        }
    });
    let mut body = vec![
        text(target_label).font(k.ty.small_medium).color(k.c.text_faint),
        picker,
    ];
    body.extend(options(s, k, layer, "send", send.fields, change));
    let messages = share_messages::build(&send.facts, &send.fields);
    if !messages.is_empty() {
        body.push(
            text(display_with(
                "view.tools.screenshot_share.preview.title",
                &[("count", &messages.len().to_string())],
            ))
            .font(k.ty.small_medium)
            .color(k.c.text_faint),
        );
        body.extend(messages.iter().enumerate().map(|(at, message)| preview(k, at, message)));
    }
    body.push(
        Checkbox::new(send.remember)
            .label(display("view.tools.screenshot_share.dialog.remember"))
            .on_toggle(|s: &mut State| {
                if let Some(send) = &mut s.features.media.share.send {
                    send.remember = !send.remember;
                }
            })
            .build(k)
            .key("share-remember"),
    );
    body.push(
        row()
            .w_full()
            .gap(8.0)
            .child(spacer())
            .child(
                Button::new(display("common.actions.cancel"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(|s: &mut State| s.features.media.share.send = None)
                    .build(k),
            )
            .child(
                Button::new(display("view.tools.screenshot_share.dialog.send"))
                    .variant(ButtonVariant::Contrast)
                    .disabled(s.features.media.share.sending)
                    .on_press(confirm)
                    .build(k),
            ),
    );
    let title = display_with(
        "view.tools.screenshot_share.dialog.title",
        &[("count", &send.paths.len().to_string())],
    );
    let dialog = Dialog::new("share-send", title)
        .open(true)
        .fit()
        .width(480.0)
        .child(
            col()
                .key("dialog-body")
                .px(16.0)
                .pt(2.0)
                .pb(20.0)
                .w_full()
                .gap(8.0)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .children(body),
        )
        .on_close(|s: &mut State| s.features.media.share.send = None);
    dialog.build(k, layer);
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if let Some(send) = &s.features.media.share.send {
        send_dialog(s, k, layer, send);
    }
    share_manage::overlays(s, k, layer);
}
