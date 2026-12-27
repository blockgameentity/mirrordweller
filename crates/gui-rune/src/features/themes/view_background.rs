//! The background picture: its source, the picture in use and how dim it is.

use rune::{El, SurfaceFit, TextEdit, col, el, icon, row, text};
use rune_kit::{ButtonVariant, Kit, Select, SelectAppearance, TextInput};

use super::model::{file_name, texture_label, Scrim, PROVIDERS, ROTATIONS};
use super::view::{button, hint, mode, segmented, warning};
use super::{background, derive};
use crate::i18n::{self, display, display_with};
use crate::profilebackgrounds::{background_keys, background_url};
use crate::state::State;
use crate::ui::icons;

const PICTURE: f32 = 320.0;

fn chosen(s: &State) -> &'static str {
    let slice = &s.features.themes;
    if !slice.decoration.is_empty() {
        return "decoration";
    }
    match slice.background.as_ref().map(|b| b.mode.as_str()) {
        Some("custom") => "custom",
        _ => "daily",
    }
}

#[allow(clippy::too_many_arguments)]
fn select(
    k: &Kit,
    s: &State,
    layer: &mut Vec<El>,
    key: &'static str,
    label: &str,
    items: Vec<(String, String)>,
    current: &str,
    choose: impl Fn(&mut State, &str) + Clone + 'static,
) -> El {
    let labels: Vec<String> = items.iter().map(|(_, shown)| shown.clone()).collect();
    let shown = items.iter().find(|(value, _)| value == current).map(|(_, shown)| shown.clone());
    let select = Select::new(key, &labels)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&labels))
        .label(label.to_owned())
        .appearance(SelectAppearance::Field)
        .width(220.0)
        .current(shown.as_deref())
        .open(s.ui.is_open(key))
        .on_toggle(move |s: &mut State| s.ui.toggle(key))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, picked: &str, _tx| {
            s.ui.open = None;
            if let Some((value, _)) = items.iter().find(|(_, shown)| shown == picked) {
                choose(s, value);
            }
        })
        .build(k, layer);
    line(k, label, select)
}

/// A setting: its name, then its control.
fn line(k: &Kit, label: &str, control: El) -> El {
    row()
        .w_full()
        .gap(12.0)
        .items_center()
        .flex_wrap()
        .child(text(label.to_owned()).font(k.ty.ui).color(k.c.text_base).grow(1.0).min_w(120.0))
        .child(control)
}

pub fn block(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let slice = &s.features.themes;
    let mode_now = chosen(s);
    const MODES: [&str; 3] = ["daily", "custom", "decoration"];
    let labels: Vec<String> =
        MODES.iter().map(|m| display(&format!("view.background_image.mode.{m}"))).collect();
    let title = display("view.background_image.settings.header");
    let at = MODES.iter().position(|m| *m == mode_now);
    let tabs = segmented(k, "bg-mode", &title, &labels, at, |s, at, _tx| {
        if let Some(mode) = MODES.get(at) {
            if !s.features.themes.background_busy {
                background::set_mode(s, mode);
            }
        }
    });
    let mut block = col().key("themes-background").w_full().gap(10.0).child(row().child(tabs));
    if !derive::background_active(slice) {
        block = block.child(line(k, &i18n::t("ui.themes.mode", "Light or dark"), mode(s, k)).key("bg-light"));
    }
    if let Some(error) = slice.background.as_ref().and_then(|b| b.error.as_deref()) {
        block = block.child(warning(k, error).key("bg-error"));
    }
    block = block.child(current(s, k).key("bg-current"));
    block = match mode_now {
        "daily" => {
            let provider = slice.background.as_ref().map_or("nasa-epic", |b| b.provider_id.as_str());
            let items = PROVIDERS.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect();
            let label = i18n::t("ui.themes.provider", "Picture from");
            let note = (provider == "nasa-apod-safe").then(|| hint(k, &display("view.background_image.settings.apod_note")));
            block.child(select(k, s, layer, "bg-provider", &label, items, provider, background::set_provider)).children(note)
        }
        "custom" => custom(s, k, layer, block),
        _ => decorations(s, k, block),
    };
    let scrim_labels: Vec<String> = Scrim::ALL
        .iter()
        .map(|scrim| display(&format!("view.background_image.scrim.{}", scrim.key())))
        .collect();
    let scrim_label = display("view.background_image.settings.scrim");
    let selected = Scrim::ALL.iter().position(|scrim| *scrim == slice.scrim);
    let scrim = segmented(k, "bg-scrim", &scrim_label, &scrim_labels, selected, |s, at, _tx| {
        if let Some(scrim) = Scrim::ALL.get(at) {
            background::set_scrim(s, *scrim);
        }
    });
    block.child(line(k, &scrim_label, scrim).key("bg-scrim-line"))
}

/// The picture in use, what it is and what can be done with it.
fn current(s: &State, k: &Kit) -> El {
    let slice = &s.features.themes;
    let snapshot = slice.background.as_ref().and_then(|b| b.snapshot.as_ref());
    let source = slice.background.as_ref().and_then(|b| b.custom_source.as_ref());
    let decoration = !slice.decoration.is_empty();
    let enabled = slice.background.as_ref().is_some_and(|b| b.enabled);
    let frame = el().w(PICTURE).h(PICTURE * 9.0 / 16.0).clip_rounded(8.0);
    let pixels = if decoration {
        s.ui.images.get(&s.backend, &slice.decoration, PICTURE)
    } else {
        let local = snapshot.and_then(|snap| snap.image_path.as_deref());
        let decoded = slice
            .picture
            .as_ref()
            .filter(|p| Some(p.path.as_str()) == local && p.image.is_ready() && p.image.error().is_none())
            .map(|p| p.image.pixels().clone());
        decoded.or_else(|| {
            snapshot.and_then(|snap| s.ui.images.get(&s.backend, &snap.image_url, PICTURE))
        })
    };
    let picture = match pixels {
        Some(pixels) => frame.pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame.fill(k.c.surface_raised).center().child(icon(&icons::IMAGE, 28.0).color(k.c.icon_faint)),
    };

    let custom = chosen(s) == "custom";
    let count = snapshot
        .and_then(|snap| snap.image_count)
        .map_or_else(|| source.map_or(0, |c| c.paths.len()), |n| n as usize);
    let title = if decoration {
        background_keys()
            .into_iter()
            .find(|key| background_url(key).as_deref() == Some(slice.decoration.as_str()))
            .map(texture_label)
    } else {
        snapshot.map(|snap| {
            if snap.title.is_empty() {
                file_name(snap.image_path.as_deref().unwrap_or_default()).to_owned()
            } else {
                snap.title.clone()
            }
        })
    };
    let folder = custom && source.is_some_and(|c| c.kind == "folder");
    let kind = if decoration {
        display("view.background_image.mode.decoration")
    } else if !custom {
        let id = snapshot
            .and_then(|snap| snap.provider_id.as_deref())
            .or_else(|| slice.background.as_ref().map(|b| b.provider_id.as_str()))
            .unwrap_or_default();
        PROVIDERS.iter().find(|(key, _)| *key == id).map_or(id, |(_, name)| name).to_owned()
    } else if folder {
        display("view.background_image.settings.source_type_folder")
    } else if count > 1 {
        display("view.background_image.settings.source_type_files")
    } else {
        display("view.background_image.settings.source_type_file")
    };
    let mut words = col()
        .gap(3.0)
        .grow(1.0)
        .min_w(220.0)
        .child(
            text(title.unwrap_or_else(|| display("view.background_image.settings.no_image")))
                .font(k.ty.ui_medium)
                .color(k.c.text_base)
                .truncate(),
        )
        .child(hint(k, &kind));
    if let Some(snap) = snapshot.filter(|_| !decoration) {
        let resolved = crate::i18n::moment::written(&snap.resolved_at, crate::i18n::moment::recent);
        let facts = if custom {
            let many = if count > 1 {
                display_with("view.background_image.settings.image_count", &[("count", &count.to_string())])
            } else {
                String::new()
            };
            vec![many, resolved]
        } else {
            vec![snap.author.clone(), snap.license.clone(), snap.source.clone(), resolved]
        };
        let joined: Vec<String> = facts.into_iter().filter(|f| !f.is_empty() && *f != kind).collect();
        words = words.child(hint(k, &joined.join(" · ")));
        let path = snap
            .image_path
            .clone()
            .filter(|_| custom)
            .or_else(|| source.filter(|_| custom).map(|c| c.folder_path.clone()));
        if let Some(path) = path.filter(|p| !p.is_empty()) {
            words = words.child(text(path).font(k.ty.small).color(k.c.text_faint).truncate_middle());
        }
    } else if !decoration {
        words = words.child(hint(k, &display("view.background_image.settings.no_image_description")));
    }
    if enabled && !decoration {
        let mut actions = Vec::new();
        if folder && snapshot.is_some_and(|snap| snap.image_path.is_some()) {
            actions.push(button(k, "bg-show", &display("view.background_image.action.show_in_folder"), ButtonVariant::Neutral, |s, _tx| {
                background::show_in_folder(s);
            }));
        }
        let refresh = display(if folder {
            "view.background_image.action.change_image"
        } else {
            "view.background_image.action.refresh"
        });
        actions.push(button(k, "bg-refresh", &refresh, ButtonVariant::Neutral, |s, _tx| {
            if !s.features.themes.background_busy {
                background::refresh(s);
            }
        }));
        words = words.child(row().pt(4.0).gap(6.0).flex_wrap().children(actions));
    }
    row().w_full().gap(12.0).flex_wrap().items_start().child(picture).child(words)
}

fn custom(s: &State, k: &Kit, layer: &mut Vec<El>, block: El) -> El {
    let slice = &s.features.themes;
    let source = slice.background.as_ref().and_then(|b| b.custom_source.as_ref());
    let pick = row()
        .gap(6.0)
        .flex_wrap()
        .child(button(k, "bg-files", &display("view.background_image.action.select_images"), ButtonVariant::Neutral, background::choose_files))
        .child(button(k, "bg-folder", &display("view.background_image.action.select_folder"), ButtonVariant::Neutral, background::choose_folder));
    let mut block = block.child(pick);
    let images = slice.background.as_ref().and_then(|b| b.snapshot.as_ref()).and_then(|snap| snap.image_count);
    let rotates = source.is_some_and(|c| {
        images.map_or(c.kind == "folder" || c.paths.len() > 1, |n| n > 1)
    });
    if source.is_some_and(|c| c.kind == "folder") {
        block = block.child(hint(k, &display("view.background_image.settings.folder_recursive_note")));
    }
    let Some(source) = source.filter(|_| rotates) else { return block };
    let minutes = source.rotation_interval_minutes;
    let mut items: Vec<(String, String)> = ROTATIONS
        .iter()
        .map(|m| {
            let label = format!("{m} {}", display("view.background_image.rotation.minutes"));
            (m.to_string(), label)
        })
        .collect();
    items.push(("custom".to_owned(), display("view.background_image.rotation.custom")));
    let is_preset = ROTATIONS.contains(&minutes);
    let current = if is_preset && !s.ui.is_open("bg-rotation-typed") {
        minutes.to_string()
    } else {
        "custom".to_owned()
    };
    let label = display("view.background_image.settings.rotation");
    block = block.child(select(k, s, layer, "bg-rotation", &label, items, &current, |s, value| {
        match value.parse() {
            Ok(minutes) => background::set_rotation(s, minutes),
            Err(_) => s.ui.open = Some("bg-rotation-typed".to_owned()),
        }
    }));
    if current == "custom" {
        let field = TextInput::new(&slice.minutes)
            .label(label.clone())
            .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.themes.minutes })
            .on_submit(|s: &mut State, _tx| background::commit_rotation(s))
            .build(k)
            .key("bg-minutes")
            .w(90.0);
        let apply = button(k, "bg-minutes-apply", &i18n::display("view.settings.integrations.integration_api.port_apply"), ButtonVariant::Neutral, |s, _tx| {
            background::commit_rotation(s);
        });
        block = block.child(row().w_full().gap(6.0).justify_end().child(field).child(apply));
    }
    block
}

fn decorations(s: &State, k: &Kit, block: El) -> El {
    let tiles = background_keys().into_iter().filter_map(|key| {
        let url = background_url(key)?;
        let on = s.features.themes.decoration == url;
        let label = texture_label(key);
        let frame = el().w(128.0).h(72.0).clip_rounded(6.0);
        let picture = match s.ui.images.get(&s.backend, &url, 128.0) {
            Some(pixels) => frame.pixels_fit(&pixels, SurfaceFit::Fill),
            None => frame.fill(k.c.surface_raised),
        };
        Some(
            col()
                .key(format!("decoration:{key}"))
                .role("button")
                .label(label.clone())
                .focusable(true)
                .padding(4.0)
                .radius(10.0)
                .gap(4.0)
                .border(2.0, if on { k.c.bg_accent } else { rune::Color::TRANSPARENT })
                .hover_fill(k.c.hover)
                .on_press(move |s: &mut State| background::decorate(s, url.clone()))
                .child(picture)
                .child(text(label).font(k.ty.small).color(k.c.text_muted).truncate().w(128.0)),
        )
    });
    block
        .child(row().w_full().gap(4.0).flex_wrap().children(tiles))
}

