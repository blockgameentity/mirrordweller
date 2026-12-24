//! The VRChat configuration dialog.

use rune::{El, col, row, text};
use rune_kit::{ButtonVariant, Checkbox, Kit, TextInput};

use super::common::{self, Frame, button, words, with};
use super::config::{self, FIELDS};
use super::config_model::{self, CAMERA_EXTRA, SCREENSHOT};
use crate::state::State;

fn label(key: &str) -> String {
    words(&format!("dialog.config_json.{key}"))
}

fn input(s: &State, k: &Kit, index: usize, title: &str, placeholder: &str) -> El {
    let field = TextInput::new(&s.features.maintenance.config.edits[index])
        .label(label(title))
        .placeholder(placeholder)
        .width(None)
        .on_edit(move |s: &mut State| &mut s.features.maintenance.config.edits[index])
        .build(k)
        .key(FIELDS[index]);
    // The input's own label is only read aloud.
    let name = text(label(title)).font(k.ty.small).color(k.c.text_base);
    col().w_full().gap(4.0).child(name).child(field)
}

/// A folder field with its browse button.
fn folder(s: &State, k: &Kit, index: usize, title: &str) -> El {
    let key = FIELDS[index];
    row()
        .w_full()
        .gap(8.0)
        .items_end()
        .child(col().grow(1.0).child(input(s, k, index, title, "")))
        .child(button(
            k,
            &format!("config-browse-{index}"),
            &words("dialog.screenshot_metadata.browse"),
            ButtonVariant::Outline,
            move |s, tx| config::browse(s, tx, key),
        ))
}

fn resolution(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &'static str,
    prefix: &'static str,
    title: &str,
    camera: bool,
) -> El {
    let mut items: Vec<(String, String)> = SCREENSHOT
        .iter()
        .map(|(name, _)| ((*name).to_owned(), (*name).to_owned()))
        .collect();
    if camera {
        items.push((CAMERA_EXTRA.0.to_owned(), CAMERA_EXTRA.0.to_owned()));
    }
    let chosen = config_model::resolution(&s.features.maintenance.config.config, prefix);
    let chosen = if chosen.is_empty() { SCREENSHOT[1].0 } else { chosen };
    let select = common::select(
        s,
        k,
        layer,
        (key, &label(title), 230.0),
        (items, chosen),
        move |s, name, _tx| {
            let form = &mut s.features.maintenance.config;
            config_model::set_resolution(&mut form.config, prefix, &name);
        },
    );
    common::line(k, &label(title), None, select)
}

fn check(s: &State, k: &Kit, key: &'static str, title: &str) -> El {
    let on = s.features.maintenance.config.config.get(key) == Some(&true.into());
    let check = Checkbox::new(on).on_toggle_tx(move |s: &mut State, _tx| {
        let form = &mut s.features.maintenance.config;
        form.config.insert(key.to_owned(), (!on).into());
    });
    common::wrapping_check(k, check, &label(title)).key(key)
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.maintenance.config;
    let mut body = Vec::new();
    if data.loading {
        body.push(common::note(k, words("common.loading")));
    } else if data.loaded {
        body.push(common::note(k, label("description2")));
        body.push(common::heading(k, label("section_cache")));
        body.push(input(s, k, 0, "max_cache_size", "30"));
        body.push(input(s, k, 1, "cache_expiry_delay", "30"));
        body.push(folder(s, k, 2, "cache_directory"));
        body.push(common::note(
            k,
            format!("{}: {}", label("cache_size"), config::size_words(data.cache_bytes)),
        ));
        body.push(common::actions([
            button(
                k,
                "config-refresh",
                &label("refresh"),
                ButtonVariant::Neutral,
                |s, _tx| config::refresh_size(s),
            ),
            button(
                k,
                "config-sweep",
                &label("sweep_cache"),
                ButtonVariant::Outline,
                config::sweep,
            ),
            button(
                k,
                "config-delete",
                &label("delete_cache"),
                ButtonVariant::Danger,
                config::ask_delete_cache,
            ),
        ]));
        body.push(common::heading(k, label("section_pictures")));
        body.push(folder(s, k, 3, "picture_directory"));
        body.push(resolution(
            s,
            k,
            layer,
            "config-screenshot",
            "screenshot_res",
            "screenshot_resolution",
            false,
        ));
        body.push(check(s, k, "picture_output_split_by_date", "picture_sort_by_date"));
        body.push(common::heading(k, label("section_camera")));
        body.push(input(s, k, 4, "fpv_steadycam_fov", "50"));
        body.push(resolution(
            s,
            k,
            layer,
            "config-camera",
            "camera_res",
            "camera_resolution",
            true,
        ));
        body.push(resolution(
            s,
            k,
            layer,
            "config-spout",
            "camera_spout_res",
            "spout_resolution",
            false,
        ));
        body.push(check(s, k, "disableRichPresence", "disable_discord_presence"));
    }
    let mut footer = vec![
        common::link(
            k,
            "config-docs",
            &label("vrchat_docs"),
            "https://docs.vrchat.com/docs/configuration-file",
        ),
        button(
            k,
            "config-cancel",
            &label("cancel"),
            ButtonVariant::Neutral,
            |s, _tx| super::close(s),
        ),
    ];
    if data.loaded && !data.saving {
        footer.push(button(
            k,
            "config-save",
            &label("save"),
            ButtonVariant::Contrast,
            config::save,
        ));
    }
    Frame {
        name: "vrchat-config",
        title: label("header"),
        detail: Some(label("description1")),
        width: 640.0,
        body,
        footer,
        close: Some(&common::closes),
    }
    .build(k, layer);
    if data.moving.is_some() {
        moved(s, k, layer);
    }
}

/// The three-way question asked when the cache folder changed.
fn moved(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let size = config::size_words(s.features.maintenance.config.cache_bytes);
    let cancel = |dialog: rune_kit::Dialog| {
        dialog.on_close(|s: &mut State| s.features.maintenance.config.moving = None)
    };
    Frame {
        name: "cache-move",
        title: label("cache_location_changed"),
        detail: Some(with(
            "dialog.config_json.old_cache_cleanup_description",
            &[("size", &size)],
        )),
        width: 460.0,
        body: Vec::new(),
        footer: vec![
            button(k, "move-cancel", &label("cancel"), ButtonVariant::Neutral, |s, _tx| {
                s.features.maintenance.config.moving = None;
            }),
            button(k, "move-keep", &label("keep_old_cache"), ButtonVariant::Outline, |s, _tx| {
                config::move_cache(s, false);
            }),
            button(k, "move-clean", &label("clean_old_cache"), ButtonVariant::Danger, |s, _tx| {
                config::move_cache(s, true);
            }),
        ],
        close: Some(&cancel),
    }
    .build(k, layer);
}
