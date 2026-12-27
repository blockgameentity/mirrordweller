//! Startup, window and network rows that are more than a switch.

use rune::{El, text};
use rune_kit::Kit;

use crate::features::settings::{change, rows};
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::{Renderer, State};

#[must_use]
pub fn row(s: &State, k: &Kit, entry: &Entry) -> Option<El> {
    let label = i18n::display(entry.label_key);
    let detail = entry.description_key.map(i18n::display);
    let control = match entry.id {
        "system.window.privacy-lock" => privacy(s, k),
        "system.window.linux-rendering" => return Some(renderer(s, k, entry.id)),
        "system.updates.update-check-disabled" => {
            text(i18n::display("view.settings.general.application.update_check_disabled"))
                .font(k.ty.ui)
                .color(k.c.text_muted)
        }
        "system.network.proxy" => proxy(s, k),
        // As in React, which only offered it on Windows.
        "system.window.tray-shortcut" if cfg!(windows) => {
            return Some(crate::features::desktop::tray_shortcut_row(s, k, entry.id))
        }
        _ => return None,
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

fn privacy(s: &State, k: &Kit) -> El {
    let has = s.privacy_lock.has_password;
    let (status, action) = if has {
        ("privacy_lock.settings.status_set", "privacy_lock.action.change")
    } else {
        ("privacy_lock.settings.status_unset", "privacy_lock.action.set")
    };
    rows::controls([
        text(i18n::display(status)).font(k.ty.small).color(k.c.text_muted),
        rows::button(k, "privacy-lock", &i18n::display(action), |s, _tx| {
            s.privacy_lock.open = true;
        }),
    ])
}

fn proxy(s: &State, k: &Kit) -> El {
    let prefs = &s.features.settings.prefs;
    let on = prefs.bool("VRCX_ProxyEnabled");
    let label = i18n::display("view.settings.general.application.proxy");
    let action = if prefs.str("VRCX_ProxyServer").is_empty() {
        "prompt.proxy_settings.configure_empty"
    } else {
        "prompt.proxy_settings.configure"
    };
    let both = rows::controls([
        rows::button(k, "proxy-configure", &i18n::display(action), |s, _tx| {
            crate::features::login::open_proxy_settings(s);
        }),
        rows::switch(k, "switch:proxy", &label, on, |s, value, tx| {
            change::set(s, "VRCX_ProxyEnabled", value.to_string(), tx);
        }),
    ]);
    // On a phone they stand under the name, the switch in line with the others.
    if crate::ui::phone() { both.w_full().justify_between() } else { both }
}

/// Hardware or software drawing. The window picks its painter when it starts.
fn renderer(s: &State, k: &Kit, id: &str) -> El {
    let label = i18n::t("ui.settings.renderer", "Rendering");
    let detail = if s.gpu_available {
        i18n::t(
            "ui.settings.renderer_detail",
            "Software rendering avoids graphics driver problems. Applies after a restart.",
        )
    } else {
        i18n::t("ui.settings.renderer_no_gpu", "This computer has no usable graphics card.")
    };
    let software = s.features.settings.prefs.raw(super::super::RENDERER_KEY) == Some("software");
    let control = if s.gpu_available {
        let labels = [
            i18n::t("ui.settings.renderer_hardware", "Hardware"),
            i18n::t("ui.settings.renderer_software", "Software"),
        ];
        rune_kit::SegmentedControl::new(&labels, Some(usize::from(software)))
            .label(label.clone())
            .fit()
            .on_pick(|s: &mut State, index, tx| {
                let choice = if index == 1 { Renderer::Cpu } else { Renderer::Gpu };
                let value = if choice == Renderer::Cpu { "software" } else { "hardware" };
                change::set(s, super::super::RENDERER_KEY, value.to_owned(), tx);
                change::restart_pending(s);
            })
            .build(k)
            .key("renderer")
    } else {
        text(crate::i18n::t("ui.settings.renderer_software", "Software rendering")).font(k.ty.ui).color(k.c.text_muted)
    };
    rows::line(k, s, id, &label, Some(&detail), control)
}

/// The renderer row where the manifest only lists it for Linux.
#[must_use]
pub fn window_extra(s: &State, k: &Kit, _layer: &mut Vec<El>) -> Vec<El> {
    if cfg!(target_os = "linux") {
        Vec::new()
    } else {
        vec![renderer(s, k, "system.window.renderer")]
    }
}
