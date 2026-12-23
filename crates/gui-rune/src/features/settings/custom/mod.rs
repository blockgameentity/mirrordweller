//! The settings that are more than a switch, a choice or a number.

pub mod advanced;
pub mod ai;
pub mod api;
pub mod deeplink;
pub mod feedback;
pub mod import;
pub mod maintenance;
pub mod filters;
pub mod fonts;
pub mod integrations;
pub mod interface;
pub mod mcp;
pub mod media;
pub mod notify;
mod prompts;
pub mod social;
pub mod system;
pub mod tables;
pub mod translation;
mod translation_view;
mod translation_port;
pub mod trust;
pub mod webhook;

use rune::{El, Tx, col, text};
use rune_kit::{Dialog, Kit};

use super::rows;
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;

/// The dialog of this page that is open.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Open {
    #[default]
    None,
    PageSizes,
    TableLimits,
    Font,
    Translation,
    Youtube,
    Providers,
    Wrist,
    GameLogImport,
    Purge,
    ApiTypes,
    Connect,
    CropPrints,
    VrcxRunning,
    Filters(filters::Surface),
}

/// What the custom rows hold.
#[derive(Debug, Clone, Default)]
pub struct Data {
    pub open: Open,
    pub notify: notify::Data,
    pub social: social::Data,
    pub tables: tables::Data,
    pub font: fonts::Data,
    pub filters: filters::Data,
    pub webhook: webhook::Data,
    pub integrations: integrations::Data,
    pub ai: ai::Data,
    pub api: api::Data,
    pub mcp: mcp::Data,
    pub advanced: advanced::Data,
    pub feedback: feedback::Data,
}

pub fn sync(s: &mut State) {
    webhook::sync(s);
    social::sync(s);
}

/// Loads what only one category needs.
pub fn load_tab(s: &mut State, tab: &str, tx: &mut Tx) {
    match tab {
        "social" => social::load(s),
        "notifications" => {
            notify::load(s);
            filters::load(s);
            webhook::load(s);
        }
        "vr" => filters::load(s),
        "ai" => ai::load(s, tx),
        "interface" => interface::load(s),
        "integrations" => {
            integrations::load(s);
            api::load(s);
        }
        "advanced" => advanced::load(s),
        _ => {}
    }
}

#[must_use]
pub fn restart_banner(k: &Kit) -> El {
    rune::row()
        .key("restart-pending")
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(12.0)
        .items_center()
        .child(
            text(i18n::t("ui.settings.restart_pending", "Some changes apply after a restart."))
                .font(k.ty.ui)
                .color(k.c.text_base)
                .grow(1.0)
                .wrap(),
        )
        .child(rows::button(
            k,
            "restart-now",
            &i18n::display("view.settings.restart_pending.restart_now"),
            crate::features::login::restart,
        ))
}

/// The row of an entry that has no plain control.
#[must_use]
pub fn row(s: &State, k: &Kit, layer: &mut Vec<El>, entry: &Entry) -> Option<El> {
    let prefix = entry.id.split('.').next().unwrap_or_default();
    match prefix {
        "system" => system::row(s, k, entry),
        "interface" => interface::row(s, k, layer, entry),
        "social" => social::row(s, k, entry),
        "notifications" if entry.id.starts_with("notifications.webhook") => {
            webhook::row(s, k, entry)
        }
        "notifications" => notify::row(s, k, layer, entry),
        "vr" => notify::vr_row(s, k, entry),
        "media" => media::row(s, k, entry),
        "ai" => ai::row(s, k, layer, entry),
        "integrations" if entry.id.starts_with("integrations.api") => api::row(s, k, entry),
        "integrations" => integrations::row(s, k, entry),
        "advanced" => advanced::row(s, k, layer, entry),
        _ => None,
    }
}

/// Rows a card has beyond its manifest entries.
#[must_use]
pub fn card_extra(s: &State, k: &Kit, layer: &mut Vec<El>, card: &str) -> Vec<El> {
    match card {
        "system.window" => system::window_extra(s, k, layer),
        "interface.user-colors" => trust::rows(s, k),
        "advanced.storage" => advanced::storage_extra(s, k),
        "advanced.troubleshooting" => advanced::troubleshooting_extra(s, k),
        "advanced.import-recovery" => advanced::recovery_extra(k),
        "ai.endpoints" => ai::endpoints_extra(k),
        _ => Vec::new(),
    }
}

/// What a category has below its cards.
#[must_use]
pub fn tab_extra(s: &State, k: &Kit, _layer: &mut Vec<El>, tab: &str) -> Option<El> {
    match tab {
        "media" => Some(media::folder_card(s, k)),
        "feedback" => Some(feedback::view(s, k)),
        _ => None,
    }
}

/// A dialog of this page around `body`.
pub fn dialog(k: &Kit, layer: &mut Vec<El>, key: &str, title: String, width: f32, body: Vec<El>) {
    Dialog::new(key.to_owned(), title)
        .open(true)
        .width(width)
        .fit()
        .child(
            col()
                .key("settings-dialog-body")
                .px(16.0)
                .pb(16.0)
                .w_full()
                .max_h(520.0)
                .gap(10.0)
                .scroll(rune::ScrollSpec::default())
                .children(body),
        )
        .on_close(|s: &mut State| {
            s.features.settings.custom.open = Open::None;
            s.ui.open = None;
        })
        .build(k, layer);
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    crate::features::desktop::tray_shortcut_dialog(s, k, layer);
    match &s.features.settings.custom.open {
        Open::None => {}
        Open::PageSizes => tables::page_sizes(s, k, layer),
        Open::TableLimits => tables::limits(s, k, layer),
        Open::Font => fonts::overlay(s, k, layer),
        Open::Translation => integrations::translation(s, k, layer),
        Open::Youtube => integrations::youtube(s, k, layer),
        Open::Providers => integrations::providers(s, k, layer),
        Open::Wrist => filters::overlay(s, k, layer, filters::Surface::Wrist),
        Open::GameLogImport => import::overlay(s, k, layer),
        Open::Purge => maintenance::purge(s, k, layer),
        Open::ApiTypes => api::types(k, layer),
        Open::Connect => mcp::connect(s, k, layer),
        Open::CropPrints => prompts::crop(k, layer),
        Open::VrcxRunning => prompts::vrcx_running(k, layer),
        Open::Filters(surface) => filters::overlay(s, k, layer, *surface),
    }
}
