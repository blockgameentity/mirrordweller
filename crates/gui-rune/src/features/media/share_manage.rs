//! The webhook channels and the history of what was sent.

use std::sync::Arc;

use rune::{El, ScrollSpec, TextEdit, col, row, spacer, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, Dialog, IconButton, IconButtonVariant, Kit,
    SegmentedControl, Spinner, Switch, TextInput,
};
use vrcx_0_core::screenshots::{
    ScreenshotShareFields, ScreenshotShareRecord, ScreenshotShareTarget, ScreenshotShareTargetInput,
};

use super::share::{self, Draft, Manage};
use crate::i18n::{display, display_with};
use crate::state::State;
use crate::ui::icons;

pub fn open(s: &mut State) {
    s.ui.open = None;
    s.features.media.share.manage = Some(Manage::default());
}

fn close(s: &mut State) {
    s.features.media.share.manage = None;
}

fn draft(s: &mut State) -> Option<&mut Draft> {
    s.features.media.share.manage.as_mut()?.draft.as_mut()
}

fn edit(s: &mut State, draft: Draft) {
    if let Some(manage) = &mut s.features.media.share.manage {
        manage.draft = Some(draft);
    }
}

fn save_draft(s: &mut State) {
    let Some(draft) = draft(s) else { return };
    let name = draft.name.text.trim().to_owned();
    let url = Some(draft.url.text.trim().to_owned()).filter(|url| !url.is_empty());
    if draft.saving || name.is_empty() || draft.id.is_none() && url.is_none() {
        return;
    }
    draft.saving = true;
    draft.error = None;
    let input = ScreenshotShareTargetInput {
        id: draft.id.clone(),
        name,
        url,
        fields: draft.fields,
        quick: draft.quick,
    };
    share::save(s, input, true);
}

fn muted(k: &Kit, value: String) -> El {
    text(value).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap()
}

fn icon_button(
    k: &Kit,
    picture: &'static rune::Icon,
    label: String,
    press: impl Fn(&mut State) + 'static,
) -> El {
    IconButton::new(picture)
        .label(label.clone())
        .help(label)
        .variant(IconButtonVariant::Ghost)
        .on_press(press)
        .build(k)
}

fn target_row(k: &Kit, target: &ScreenshotShareTarget) -> El {
    let (star, change, gone) = (target.clone(), target.clone(), target.id.clone());
    let mut words = col()
        .grow(1.0)
        .min_w(0.0)
        .child(text(target.name.clone()).font(k.ty.ui).color(k.c.text_base).truncate())
        .child(text(target.url_hint.clone()).font(k.ty.small).color(k.c.text_faint).truncate());
    if target.invalid {
        words = words.child(
            text(display("view.tools.screenshot_share.targets.invalid"))
                .font(k.ty.small)
                .color(k.c.danger.fg),
        );
    }
    let picture = if target.quick { &icons::STAR } else { &icons::STAR_OFF };
    row()
        .key(format!("share-target-{}", target.id))
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            icon_button(k, picture, display("view.tools.screenshot_share.targets.quick"), move |s| {
                let input = ScreenshotShareTargetInput {
                    id: Some(star.id.clone()),
                    name: star.name.clone(),
                    url: None,
                    fields: star.fields,
                    quick: !star.quick,
                };
                share::save(s, input, false);
            })
            .key("quick"),
        )
        .child(words)
        .child(
            icon_button(
                k,
                &icons::PENCIL,
                display("view.tools.screenshot_share.targets.edit"),
                move |s| {
                    edit(
                        s,
                        Draft {
                            id: Some(change.id.clone()),
                            name: TextEdit::new(change.name.clone()),
                            fields: change.fields,
                            quick: change.quick,
                            ..Draft::default()
                        },
                    );
                },
            )
            .key("edit"),
        )
        .child(
            icon_button(k, &icons::TRASH2, display("common.actions.delete"), move |s| {
                share::delete_target(s, gone.clone());
            })
            .key("delete"),
        )
}

fn add_button(k: &Kit, first: bool) -> El {
    Button::new(display("view.tools.screenshot_share.targets.add"))
        .icon(&icons::PLUS)
        .variant(if first { ButtonVariant::Contrast } else { ButtonVariant::Neutral })
        .control_size(ControlSize::Small)
        .on_press(move |s: &mut State| {
            edit(
                s,
                Draft { fields: ScreenshotShareFields::default(), quick: first, ..Draft::default() },
            );
        })
        .build(k)
        .key("share-add")
        .self_start()
}

fn history_row(k: &Kit, record: &ScreenshotShareRecord, busy: bool) -> El {
    let date = chrono::DateTime::parse_from_rfc3339(&record.sent_at).map_or_else(
        |_| record.sent_at.clone(),
        |when| super::model::date_time(when.timestamp_millis()),
    );
    let summary = display_with(
        "view.tools.screenshot_share.history.summary",
        &[("date", &date), ("count", &record.file_names.len().to_string())],
    );
    let retract = record.clone();
    let open = record.message_url.clone().map(|url| {
        let label = display("view.tools.screenshot_share.history.open");
        IconButton::new(&icons::EXTERNAL_LINK)
            .label(label.clone())
            .help(label)
            .variant(IconButtonVariant::Ghost)
            .on_press_tx(move |s: &mut State, tx| {
                if let Err(error) = tx.open_url(&url) {
                    s.ui.toasts.error(error.to_string());
                }
            })
            .build(k)
            .key("open")
    });
    row()
        .key(format!("share-record-{}", record.id))
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(record.target_name.clone()).font(k.ty.ui).color(k.c.text_base))
                .child(muted(k, summary)),
        )
        .children(open)
        .child(
            Button::new(display("view.tools.screenshot_share.history.retract"))
                .icon(&icons::UNDO2)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .disabled(busy)
                .on_press(move |s: &mut State| share::retract(s, vec![retract.clone()], false))
                .build(k)
                .key("retract"),
        )
}

fn history(k: &Kit, manage: &Manage) -> Vec<El> {
    if manage.history_failed {
        return vec![
            muted(k, display("view.tools.screenshot_share.history.load_failed")),
            Button::new(display("common.action.retry"))
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(share::load_history)
                .build(k),
        ];
    }
    match &manage.history {
        None => vec![Spinner::new().build(k)],
        Some(records) if records.is_empty() => {
            vec![muted(k, display("view.tools.screenshot_share.history.empty"))]
        }
        Some(records) => records
            .iter()
            .map(|record| history_row(k, record, manage.retracting.is_some()))
            .collect(),
    }
}

fn form(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Draft) -> Vec<El> {
    let name_label = display("view.tools.screenshot_share.targets.name");
    let url_label = display("view.tools.screenshot_share.targets.url");
    let name = TextInput::new(&draft.name)
        .label(name_label.clone())
        .placeholder(display("view.tools.screenshot_share.targets.name_placeholder"))
        .on_edit(|s: &mut State| -> &mut TextEdit {
            &mut s.features.media.share.manage.as_mut().expect("open").draft.as_mut().expect("form").name
        })
        .on_submit(|s: &mut State, _| save_draft(s))
        .build(k)
        .key("share-name")
        .w_full();
    let url = TextInput::new(&draft.url)
        .label(url_label.clone())
        .secure()
        .placeholder(if draft.id.is_some() {
            display("view.tools.screenshot_share.targets.url_keep")
        } else {
            "https://discord.com/api/webhooks/\u{2026}".to_owned()
        })
        .on_edit(|s: &mut State| -> &mut TextEdit {
            &mut s.features.media.share.manage.as_mut().expect("open").draft.as_mut().expect("form").url
        })
        .on_submit(|s: &mut State, _| save_draft(s))
        .build(k)
        .key("share-url")
        .w_full();
    let head = |value: String| text(value).font(k.ty.small_medium).color(k.c.text_faint);
    let mut body = vec![
        head(name_label),
        name,
        head(url_label),
        url,
        muted(k, display("view.tools.screenshot_share.targets.url_hint")),
    ];
    let change: super::share_options::Change =
        Arc::new(|s, apply| {
            if let Some(draft) = self::draft(s) {
                apply(&mut draft.fields);
            }
        });
    body.extend(super::share_options::options(s, k, layer, "draft", draft.fields, change));
    let quick = display("view.tools.screenshot_share.targets.quick");
    body.push(
        row()
            .w_full()
            .gap(12.0)
            .items_center()
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(text(quick.clone()).font(k.ty.ui).color(k.c.text_base))
                    .child(muted(k, display("view.tools.screenshot_share.targets.quick_hint"))),
            )
            .child(
                Switch::new(draft.quick)
                    .label(quick)
                    .hide_label()
                    .on_toggle_tx(|s: &mut State, _| {
                        if let Some(draft) = self::draft(s) {
                            draft.quick = !draft.quick;
                        }
                    })
                    .build(k),
            ),
    );
    if let Some(error) = &draft.error {
        body.push(text(error.clone()).font(crate::ui::small_print(k)).color(k.c.danger.fg).wrap());
    }
    let ready = !draft.name.text.trim().is_empty()
        && (draft.id.is_some() || !draft.url.text.trim().is_empty());
    body.push(
        row()
            .w_full()
            .gap(8.0)
            .child(spacer())
            .child(
                Button::new(display("common.actions.cancel"))
                    .variant(ButtonVariant::Neutral)
                    .disabled(draft.saving)
                    .on_press(|s: &mut State| {
                        if let Some(manage) = &mut s.features.media.share.manage {
                            manage.draft = None;
                        }
                    })
                    .build(k),
            )
            .child(
                Button::new(display("common.actions.save"))
                    .variant(ButtonVariant::Contrast)
                    .disabled(draft.saving || !ready)
                    .on_press(save_draft)
                    .build(k),
            ),
    );
    body
}

fn list(s: &State, k: &Kit, manage: &Manage) -> Vec<El> {
    let targets = &s.features.media.share.targets;
    let labels = [
        display("view.tools.screenshot_share.targets.tab_targets"),
        display("view.tools.screenshot_share.targets.tab_history"),
    ];
    let labels = [labels[0].as_str(), labels[1].as_str()];
    let mut body = vec![
        muted(k, display("view.tools.screenshot_share.targets.description")),
        SegmentedControl::new(&labels, Some(usize::from(manage.history_tab)))
            .label(display("view.tools.screenshot_share.targets.title"))
            .fit()
            .on_pick(|s: &mut State, at, _| {
                if let Some(manage) = &mut s.features.media.share.manage {
                    manage.history_tab = at == 1;
                }
                if at == 1 {
                    share::load_history(s);
                }
            })
            .build(k),
    ];
    if manage.history_tab {
        body.extend(history(k, manage));
    } else if targets.is_empty() {
        body.push(muted(k, display("view.tools.screenshot_share.targets.empty")));
        body.push(add_button(k, true));
    } else {
        body.extend(targets.iter().map(|target| target_row(k, target)));
        body.push(add_button(k, false));
    }
    body
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(manage) = &s.features.media.share.manage else { return };
    let (title, body) = match &manage.draft {
        Some(draft) => (
            if draft.id.is_some() {
                "view.tools.screenshot_share.targets.edit_title"
            } else {
                "view.tools.screenshot_share.targets.add_title"
            },
            form(s, k, layer, draft),
        ),
        None => ("view.tools.screenshot_share.targets.title", list(s, k, manage)),
    };
    let dialog = Dialog::new("share-manage", display(title))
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
        .on_close(close);
    dialog.build(k, layer);
}
