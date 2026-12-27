//! The catalog and what is installed.

use rune::{El, SurfaceFit, col, el, icon, row, text};
use rune_kit::{ButtonVariant, Kit};
use vrcx_0_application::profile::CommunityThemeManifest;

use super::model::{tested_with_older, Tab};
use super::view::{button, hint, segmented, warning};
use super::view_extra::swatches;
use super::{community, derive, load};
use crate::i18n::{self, display, display_with};
use crate::state::State;
use crate::ui::{self, icons};

const REPOSITORY: &str = "https://github.com/Map1en/VRCX-0-Community-Themes";
const CARD: f32 = 250.0;

pub fn block(s: &State, k: &Kit) -> El {
    let slice = &s.features.themes;
    let updates = slice.community.as_ref().map_or(0, |c| c.updates.len());
    let mut installed_label = display("view.community_themes.tabs.installed");
    if updates > 0 {
        installed_label = format!("{installed_label} ({updates})");
    }
    let labels = [display("view.community_themes.tabs.browse"), installed_label];
    let selected = usize::from(slice.tab == Tab::Installed);
    let tabs = segmented(k, "community-tab", &display("view.themes.source.community"), &labels, Some(selected), |s, at, _tx| {
        s.features.themes.tab = if at == 1 { Tab::Installed } else { Tab::Browse };
    });
    let contribute = button(k, "contribute", &display("view.community_themes.action.contribute"), ButtonVariant::Neutral, |s, tx| {
        if let Err(error) = tx.open_url(REPOSITORY) {
            s.ui.toasts.error(error.to_string());
        }
    })
    .help(display("view.community_themes.action.contribute_tooltip"));
    let mut block = col()
        .key("themes-community")
        .w_full()
        .gap(12.0)
        .child(row().w_full().gap(8.0).items_center().flex_wrap().child(tabs).child(rune::spacer()).child(contribute))
        .child(hint(k, &i18n::t(
            "ui.themes.limits",
            "A community theme is a CSS file. Here it changes the colours: background, text, accent, cards, sidebar, borders and status colours. Its layout, fonts, pictures and effects are not applied.",
        )));
    if let Some(error) = &slice.error {
        block = block.child(warning(k, error));
    }
    if let Some(palette) = super::palette(s).filter(|p| !p.set().is_empty()) {
        block = block.child(swatches(k, &palette));
    }
    match slice.tab {
        Tab::Browse => block.child(browse(s, k)),
        Tab::Installed => block.child(installed(s, k)),
    }
}

fn browse(s: &State, k: &Kit) -> El {
    let slice = &s.features.themes;
    if let Some(state) = ui::loading(k, &slice.catalog_load, |s, _tx| load::catalog(s)) {
        if slice.catalog.is_empty() {
            return state.h(200.0);
        }
    }
    if slice.catalog.is_empty() {
        return ui::empty(
            k,
            &icons::PALETTE,
            &display("empty_state.theme_catalog_title"),
            &display("empty_state.theme_catalog_description"),
            Some(button(k, "catalog-retry", &display("common.actions.refresh"), ButtonVariant::Neutral, |s, _tx| {
                load::catalog(s);
            })),
        )
        .h(220.0);
    }
    let width = card_width(s);
    row()
        .key("catalog")
        .w_full()
        .gaps(20.0, 12.0)
        .flex_wrap()
        .items_stretch()
        .children(slice.catalog.iter().map(|theme| card(s, k, theme, width)))
}

/// The cards fill the page's column. On a phone one card is as wide as the page.
fn card_width(s: &State) -> f32 {
    let page = crate::shell::page_width(s);
    if ui::phone() {
        return page - 2.0 * ui::edge();
    }
    let room = ui::flow::column_width(page - 40.0, 720.0, 4);
    let count = ((room + 12.0) / (CARD + 12.0)).floor().max(1.0);
    ((room - 12.0 * (count - 1.0)) / count).floor()
}

fn card(s: &State, k: &Kit, theme: &CommunityThemeManifest, width: f32) -> El {
    let slice = &s.features.themes;
    let projection = slice.community.as_ref();
    let installed = projection.is_some_and(|c| c.installed_themes.iter().any(|t| t.theme_id == theme.id));
    let active = derive::active_theme(slice).is_some_and(|t| t.theme_id == theme.id);
    let update = projection.is_some_and(|c| c.updates.iter().any(|u| u.theme_id == theme.id));
    let frame = el().w(width).h(width * 9.0 / 16.0).clip_rounded(8.0);
    let picture = match s.ui.images.get(&s.backend, &theme.preview_url, width) {
        Some(pixels) => frame.pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame.fill(k.c.surface_raised).center().child(icon(&icons::PALETTE, 28.0).color(k.c.icon_faint)),
    };
    let status = if active {
        Some("view.community_themes.status.active")
    } else if installed {
        Some("view.community_themes.status.installed")
    } else {
        None
    };
    let url = crate::themes::theme_author_url(theme.author.url.as_deref(), &theme.author.github);
    let author = text(crate::i18n::labelled(display("view.community_themes.field.author"), &theme.author.name))
        .font(k.ty.small)
        .color(k.c.text_accent)
        .truncate();
    let author = row()
        .key(format!("author:{}", theme.id))
        .role("link")
        .label(theme.author.name.clone())
        .help(url.clone())
        .focusable(true)
        .on_press_tx(move |s: &mut State, tx| {
            if let Err(error) = tx.open_url(&url) {
                s.ui.toasts.error(error.to_string());
            }
        })
        .child(author);
    let downloads = slice.downloads.get(&theme.id).copied().unwrap_or(0);
    let mut facts = col()
        .w_full()
        .gap(3.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(text(theme.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate().grow(1.0).min_w(0.0))
                .children(status.map(|key| text(display(key)).font(k.ty.small_medium).color(k.c.text_accent))),
        )
        .child(text(theme.description.clone()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().max_lines(2))
        .child(author)
        .child(hint(k, &format!(
            "{} {} · {}: {downloads}",
            display("view.community_themes.field.version"),
            theme.version,
            display("view.community_themes.field.downloads"),
        )));
    // Most themes were made for an older version: worth a word, not a warning.
    facts = facts.child(hint(k, &if tested_with_older(&theme.tested_with, crate::VERSION) {
        display_with("view.community_themes.status.tested_with_older", &[("version", &theme.tested_with)])
    } else {
        crate::i18n::labelled(display("view.community_themes.field.tested_with"), &theme.tested_with)
    }));
    if !theme.tags.is_empty() {
        facts = facts.child(text(theme.tags.join(" · ")).font(k.ty.small).color(k.c.text_faint).truncate());
    }
    let id = theme.id.clone();
    let action = if update {
        Some(("view.community_themes.action.update", 0))
    } else if active {
        None
    } else if installed {
        Some(("view.community_themes.action.enable_theme", 1))
    } else {
        Some(("view.community_themes.action.install", 2))
    };
    let action = action.map(|(key, kind)| {
        button(k, &format!("card:{}", theme.id), &display(key), ButtonVariant::Neutral, move |s, _tx| {
            if s.features.themes.busy {
                return;
            }
            match kind {
                0 => community::update(s, &id),
                1 => community::enable(s, Some(id.clone())),
                _ => community::install(s, &id),
            }
        })
    });
    col()
        .key(format!("theme:{}", theme.id))
        .w(width)
        .gap(8.0)
        .items_start()
        .child(picture)
        .child(facts)
        .child(rune::spacer())
        .children(action)
}

fn installed(s: &State, k: &Kit) -> El {
    let slice = &s.features.themes;
    let Some(projection) = slice.community.as_ref().filter(|c| !c.installed_themes.is_empty()) else {
        return ui::empty(
            k,
            &icons::PALETTE,
            &display("empty_state.installed_themes_title"),
            &display("empty_state.installed_themes_description"),
            Some(button(k, "browse-themes", &display("empty_state.browse_themes"), ButtonVariant::Neutral, |s, _tx| {
                s.features.themes.tab = Tab::Browse;
            })),
        )
        .h(220.0);
    };
    let rows = projection.installed_themes.iter().map(|theme| {
        let active = derive::active_theme(slice).is_some_and(|t| t.theme_id == theme.theme_id);
        let update = projection.updates.iter().find(|u| u.theme_id == theme.theme_id);
        let mut version = crate::i18n::labelled(display("view.community_themes.field.version"), &theme.version);
        if let Some(update) = update {
            version = format!("{version} → {}", update.latest_version);
        }
        let accent = display(if theme.accent_mode {
            "view.community_themes.value.yes"
        } else {
            "view.community_themes.value.no"
        });
        let mut detail = format!("{version} · {}: {accent}", display("view.community_themes.field.accent_mode"));
        if active {
            detail = format!("{} · {detail}", display("view.community_themes.status.active"));
        }
        let id = theme.theme_id.clone();
        let mut actions = Vec::new();
        if update.is_some() {
            let id = id.clone();
            actions.push(button(k, &format!("update:{id}"), &display("view.community_themes.action.update"), ButtonVariant::Neutral, move |s, _tx| {
                community::update(s, &id);
            }));
        }
        actions.push(if active {
            button(k, &format!("off:{id}"), &display("view.community_themes.action.disable_theme"), ButtonVariant::Neutral, |s, _tx| {
                community::disable(s);
            })
        } else {
            let id = id.clone();
            button(k, &format!("on:{id}"), &display("view.community_themes.action.enable_theme"), ButtonVariant::Neutral, move |s, _tx| {
                community::enable(s, Some(id.clone()));
            })
        });
        let remove = id.clone();
        actions.push(button(k, &format!("delete:{id}"), &display("view.community_themes.action.delete_theme"), ButtonVariant::Danger, move |s, _tx| {
            community::delete(s, remove.clone());
        }));
        let mut words = col()
            .gap(2.0)
            .grow(1.0)
            .min_w(180.0)
            .child(text(theme.theme_name.clone()).font(k.ty.ui_medium).color(k.c.text_base))
            .child(hint(k, &detail));
        if active && derive::theme_controls_accent(slice) && !slice.accent_override {
            words = words.child(hint(k, &display("view.community_themes.installed.accent_controlled")));
        }
        row()
            .key(format!("installed:{}", theme.theme_id))
            .w_full()
            .gap(8.0)
            .py(8.0)
            .items_center()
            .flex_wrap()
            .child(words)
            .children(actions)
    });
    col().key("installed").w_full().gap(4.0).children(rows)
}
