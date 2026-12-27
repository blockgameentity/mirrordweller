//! The VRChat configuration dialog.

use rune::{El, row, text};
use rune_kit::{ButtonVariant, Checkbox, Kit, TextInput};

use super::common::{self, Frame, button, words, with};
use super::config::{self, FIELDS};
use super::config_model::{self, CAMERA_EXTRA, SCREENSHOT};
use crate::state::State;

fn label(key: &str) -> String {
    words(&format!("dialog.config_json.{key}"))
}

fn bare(s: &State, k: &Kit, index: usize, title: &str, placeholder: &str) -> El {
    TextInput::new(&s.features.maintenance.config.edits[index])
        .label(label(title))
        .placeholder(placeholder)
        .width(None)
        .on_edit(move |s: &mut State| &mut s.features.maintenance.config.edits[index])
        .build(k)
        .key(FIELDS[index])
}

fn input(s: &State, k: &Kit, index: usize, title: &str, placeholder: &str) -> El {
    common::field(k, &label(title), bare(s, k, index, title, placeholder))
}

/// A folder field with its browse button.
fn folder(s: &State, k: &Kit, index: usize, title: &str) -> El {
    let key = FIELDS[index];
    let field = bare(s, k, index, title, "");
    let name = format!("config-browse-{index}");
    common::path_field(k, &label(title), field, &name, move |s, tx| config::browse(s, tx, key))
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
        .map(|(name, size)| {
            let shown = match size {
                Some(_) => (*name).to_owned(),
                None => crate::i18n::t("ui.maintenance.size_default", "{size}, default").replace("{size}", name),
            };
            ((*name).to_owned(), shown)
        })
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
    common::field(k, &label(title), row().child(select))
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
        body.push(common::loading(k));
    } else if data.loaded {
        body.push(common::note(k, label("description2")));
        body.push(common::heading(k, label("section_cache")));
        body.push(input(s, k, 0, "max_cache_size", "30"));
        body.push(input(s, k, 1, "cache_expiry_delay", "30"));
        body.push(folder(s, k, 2, "cache_directory"));
        let size = crate::i18n::labelled(label("cache_size"), config::size_words(data.cache_bytes));
        let refresh =
            crate::ui::refresh_button(k, "config-refresh", false, |s, _tx| config::refresh_size(s));
        let size = text(size).font(k.ty.ui).color(k.c.text_base);
        let tools = row().w_full().gap(8.0).flex_wrap().items_center();
        body.push(tools.child(row().gap(4.0).items_center().child(size).child(refresh)).child(row().gap(8.0).grow(1.0).justify_end().children([
            button(
                k,
                "config-sweep",
                &label("sweep_cache"),
                ButtonVariant::Neutral,
                config::sweep,
            ),
            button(
                k,
                "config-delete",
                &label("delete_cache"),
                ButtonVariant::Danger,
                config::ask_delete_cache,
            ),
        ])));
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
    // The two stay side by side where the link beside them does not fit.
    let mut buttons = vec![
        button(
            k,
            "config-cancel",
            &label("cancel"),
            ButtonVariant::Neutral,
            |s, _tx| super::close(s),
        ),
    ];
    if data.loaded && !data.saving {
        buttons.push(button(
            k,
            "config-save",
            &label("save"),
            ButtonVariant::Contrast,
            config::save,
        ));
    }
    let docs = common::link(
        k,
        "config-docs",
        &label("vrchat_docs"),
        "https://docs.vrchat.com/docs/configuration-file",
    );
    let footer = vec![docs, row().gap(8.0).items_center().children(buttons)];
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
            button(k, "move-keep", &label("keep_old_cache"), ButtonVariant::Neutral, |s, _tx| {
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
