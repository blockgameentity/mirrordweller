//! The upload dialog: the crop frame, zoom, turning, flipping and the options
//! prints and emoji take.

use rune::{El, ScrollSpec, TextEdit, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Checkbox, Dialog, IconButton, Kit, NumberField, NumberFieldState,
    Slider, Spinner, TextInput,
};

use super::editor::{Editor, ZOOM_STEP};
use super::{Job, change, stage};
use super::super::intake;
use crate::gallery::{PRINT_UPLOAD_NOTE_MAX_LENGTH, UploadTarget};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const FRAME_HEIGHT: f32 = 280.0;
/// In a small window, so the controls stay in view.
const FRAME_HEIGHT_SMALL: f32 = 200.0;

fn tool(k: &Kit, id: &str, icon: &'static rune::Icon, label: String, act: impl Fn(&mut State) + 'static) -> El {
    IconButton::new(icon).variant(rune_kit::IconButtonVariant::GhostMuted).label(label.clone()).help(label).on_press(act).build(k).key(format!("crop-{id}"))
}

fn controls(k: &Kit, editor: &Editor) -> El {
    let min = editor.crop.min_zoom(editor.size, editor.aspect);
    let max = stage::most_zoom(min);
    let turn = |by: f32| move |s: &mut State| {
        change(s, |e| e.crop.angle = (e.crop.angle + by + 180.0).rem_euclid(360.0) - 180.0);
    };
    let flip = |horizontal: bool| move |s: &mut State| {
        change(s, |e| {
            if horizontal {
                e.crop.flip_h = !e.crop.flip_h;
            } else {
                e.crop.flip_v = !e.crop.flip_v;
            }
        });
        super::reflip(s);
    };
    let zoom = row()
        .gap(6.0)
        .items_center()
        .child(tool(k, "out", &icons::MINUS, i18n::t("ui.gallery.zoom_out", "Zoom out"), |s| {
            change(s, |e| e.crop.zoom /= ZOOM_STEP);
        }))
        .child(
            Slider::new("crop-zoom", editor.crop.zoom)
                .range(min..=max)
                .step(0.01)
                .label(i18n::display("view.settings.appearance.appearance.zoom"))
                .hide_label()
                .width(200.0)
                .on_change(|s: &mut State, value, _| change(s, |e| e.crop.zoom = value))
                .build(&crate::ui::bright_knobs(k)),
        )
        .child(tool(k, "in", &icons::PLUS, i18n::t("ui.gallery.zoom_in", "Zoom in"), |s| {
            change(s, |e| e.crop.zoom *= ZOOM_STEP);
        }));
    let turns = row()
        .gap(6.0)
        .items_center()
        .child(tool(k, "left", &icons::ROTATE_CCW, i18n::t("ui.gallery.rotate_left", "Rotate left"), turn(-90.0)))
        .child(tool(k, "right", &icons::REFRESH_CW, i18n::t("ui.gallery.rotate_right", "Rotate right"), turn(90.0)))
        .child(
            Button::new(i18n::t("ui.gallery.flip_h", "Flip ↔"))
                .variant(ButtonVariant::Neutral)
                .on_press(flip(true))
                .build(k)
                .key("crop-flip-h"),
        )
        .child(
            Button::new(i18n::t("ui.gallery.flip_v", "Flip ↕"))
                .variant(ButtonVariant::Neutral)
                .on_press(flip(false))
                .build(k)
                .key("crop-flip-v"),
        );
    let angle = row()
        .gap(8.0)
        .items_center()
        .child(
            Slider::new("crop-angle", editor.crop.angle)
                .range(-180.0..=180.0)
                .step(1.0)
                .label(i18n::t("ui.gallery.angle", "Angle"))
                .width(220.0)
                .on_change(|s: &mut State, value, _| change(s, |e| e.crop.angle = value))
                .build(&crate::ui::bright_knobs(k)),
        )
        .child(
            NumberField::new(&editor.angle_field)
                .range(-180.0..=180.0)
                .decimals(0)
                .suffix("°")
                .label(i18n::t("ui.gallery.angle", "Angle"))
                .width(Some(84.0))
                .on_edit(|s: &mut State| -> &mut NumberFieldState {
                    &mut s.features.gallery.editor.as_mut().expect("the editor is open").angle_field
                })
                .on_change(|s: &mut State, value: Option<f64>| {
                    if let Some(value) = value {
                        change(s, |e| e.crop.angle = value as f32);
                    }
                })
                .build(k)
                .key("crop-angle-entry"),
        );
    let mode = Button::new(i18n::display(if editor.crop.fit {
        "dialog.image_crop.mode_free"
    } else {
        "dialog.image_crop.mode_fit"
    }))
    .variant(ButtonVariant::Neutral)
    .on_press(|s: &mut State| change(s, |e| e.crop.fit = !e.crop.fit))
    .build(k)
    .key("crop-mode");
    // In a longer language the second half of a line moves below the first.
    let line = || row().w_full().gap(6.0).items_center().justify_between().flex_wrap();
    col()
        .w_full()
        .gap(8.0)
        .child(line().child(zoom).child(turns))
        .child(line().child(angle).child(mode))
}

fn print_options(k: &Kit, editor: &Editor) -> El {
    let used = editor.note.text.chars().count();
    col()
        .w_full()
        .gap(6.0)
        .child(
            text(format!(
                "{} ({used}/{PRINT_UPLOAD_NOTE_MAX_LENGTH})",
                i18n::display("dialog.gallery_icons.note")
            ))
            .font(k.ty.small_medium)
            .color(k.c.text_muted),
        )
        .child(
            TextInput::new(&editor.note)
                .label(format!(
                    "{} ({used}/{PRINT_UPLOAD_NOTE_MAX_LENGTH})",
                    i18n::display("dialog.gallery_icons.note")
                ))
                .on_edit(|s: &mut State| -> &mut TextEdit {
                    &mut s.features.gallery.editor.as_mut().expect("the editor is open").note
                })
                .build(k)
                .key("gallery-print-note")
                .w_full(),
        )
        .child(
            Checkbox::new(editor.crop_border)
                .label(i18n::display("dialog.gallery_icons.crop_print_border"))
                .on_toggle(|s: &mut State| change(s, |e| e.crop_border = !e.crop_border))
                .build(k),
        )
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(editor) = &s.features.gallery.editor else { return };
    let upload = matches!(editor.job, Job::Upload(_));
    let mut content = col()
        .px(16.0)
        .pt(2.0)
        .pb(12.0)
        .w_full()
        .gap(12.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(
            text(i18n::display("message.image.description.crop_description"))
                .font(k.ty.ui)
                .color(k.c.text_muted)
                .wrap(),
        )
        .child(stage::view(
            k,
            editor,
            if crate::shell::window_width(s) < 900.0 { FRAME_HEIGHT_SMALL } else { FRAME_HEIGHT },
        ))
        .child(controls(k, editor));
    if matches!(editor.job, Job::Upload(UploadTarget::Prints)) {
        content = content.child(print_options(k, editor));
    }
    if matches!(editor.job, Job::Upload(UploadTarget::Emojis)) {
        content = content.child(super::super::emoji_view::options(s, k, layer));
    }
    let buttons = row()
        .px(16.0)
        .pb(20.0)
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            Button::new(i18n::display("common.actions.reset"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut State| {
                    change(s, |e| {
                        e.crop = Default::default();
                        e.shown = e.original.clone();
                    });
                })
                .build(k)
                .key("crop-reset"),
        )
        .child(el().grow(1.0))
        .children(editor.sending.then(|| Spinner::new().build(k)))
        .child(
            Button::new(i18n::t("common.actions.cancel", "Cancel"))
                .variant(ButtonVariant::Neutral)
                .on_press(close)
                .build(k)
                .key("crop-cancel"),
        )
        .child(
            Button::new(i18n::display("message.image.action.upload"))
                .variant(ButtonVariant::Contrast)
                .disabled(editor.sending)
                .on_press(move |s: &mut State| if upload { intake::send(s) } else { super::hand(s) })
                .build(k)
                .key("crop-upload"),
        );
    Dialog::new("crop", i18n::display(if upload { "dialog.change_content_image.upload" } else { "message.image.label.crop_image" }))
        .open(true)
        .fit()
        .width(520.0)
        .child(content)
        .child(buttons)
        .on_close(close)
        .build(k, layer);
}

fn close(s: &mut State) {
    s.features.gallery.editor = None;
}
