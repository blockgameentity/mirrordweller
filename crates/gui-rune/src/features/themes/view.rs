//! The themes page: which look, its accent, the override and theme folders.

use rune::{El, ScrollSpec, TextEdit, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Hsv, Kit, SegmentedControl, Switch};

use super::view_extra::{custom_css, developer};
use super::{background, community, derive, load, local, view_background, view_community};
use crate::features::settings::rows::card;
use crate::i18n::{self, display, display_with};
use crate::state::{Route, State};
use crate::themes::Source;
use crate::themes::{theme_color_label_key, theme_colors, THEME_MODE_OPTIONS};
use crate::ui::{self, icons};

const DEFAULT_CUSTOM: &str = "#2563eb";

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    if route != Route::Themes {
        return None;
    }
    let active = derive::active_source(&s.features.themes);
    let shown = match active {
        Source::BuiltIn => s.features.themes.picked.unwrap_or(Source::BuiltIn),
        other => other,
    };
    let mut blocks: Vec<(f32, El)> = Vec::new();
    let mut add = |tall: f32, block: El| blocks.push((tall, block));
    if s.theme_safe_mode {
        add(1.0, warning(k, &display("shortcuts.theme_safe_mode_on")).pb(20.0));
    }
    let title = display("view.themes.summary.header");
    let mut current = vec![inset(source(k, shown))];
    match shown {
        Source::BuiltIn => current.push(inset(built_in(s, k))),
        Source::Background => current.push(inset(view_background::block(s, k, layer))),
        Source::Community => {}
    }
    add(6.0, card(k, &title, current));
    // Its themes are cards themselves, so they stand on the page.
    if shown == Source::Community {
        add(12.0, view_community::block(s, k).pb(20.0));
    }
    add(2.0, card(k, &display("view.themes.accent.header"), vec![inset(accent(s, k))]));
    let mut more = vec![inset(custom_css(s, k))];
    if local::available() {
        more.push(inset(developer(s, k)));
    }
    add(3.0, card(k, &display("view.settings.category.advanced"), more));
    let body = col()
        .key("themes-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(
            ui::flow::columns(crate::shell::page_width(s) - 40.0, 720.0, blocks)
                .key("themes-blocks")
                .px(crate::ui::edge())
                .pb(20.0),
        );
    // It is opened from Settings.
    let back = ui::back_button(k, "themes-back", &display("nav_tooltip.settings"), |s, tx| {
        crate::features::settings::open_tab(s, "interface", tx);
        crate::shell::go(s, Route::Settings, tx);
    });
    Some(ui::page("themes", Some(ui::filter_bar([back.ml(-6.0)])), body))
}

/// The margins of a row in a card.
fn inset(content: El) -> El {
    let side = if ui::phone() { 8.0 } else { 12.0 };
    col().w_full().px(side).py(10.0).child(content)
}

/// The name of a row in a card.
pub(super) fn heading(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(k.ty.ui).color(k.c.text_base)
}

pub(super) fn hint(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap()
}

pub(super) fn warning(k: &Kit, words: &str) -> El {
    row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(icon(&icons::CIRCLE_ALERT, 14.0).color(k.c.danger.icon))
        .child(text(words.to_owned()).font(crate::ui::small_print(k)).color(k.c.danger.fg).wrap().grow(1.0).min_w(0.0))
}

pub(super) fn button(k: &Kit, key: &str, words: &str, variant: ButtonVariant, press: impl Fn(&mut State, &mut rune::Tx) + 'static) -> El {
    Button::new(words.to_owned()).variant(variant).on_press_tx(press).build(k).key(key.to_owned())
}

/// One of a few, side by side; on a phone, names too long for that stand on as many lines
/// as they need.
pub(super) fn segmented(
    k: &Kit,
    key: &str,
    label: &str,
    labels: &[String],
    selected: Option<usize>,
    pick: impl Fn(&mut State, usize, &mut rune::Tx) + Clone + 'static,
) -> El {
    if ui::phone() && labels.iter().map(|label| label.chars().count()).sum::<usize>() > 26 {
        let chips = labels.iter().enumerate().map(|(at, name)| {
            let pick = pick.clone();
            ui::chip(k, &format!("{key}:{at}"), name, selected == Some(at), move |s, tx| pick(s, at, tx))
        });
        return row().key(key.to_owned()).w_full().gap(6.0).flex_wrap().children(chips);
    }
    SegmentedControl::new(labels, selected)
        .label(label.to_owned())
        .fit()
        .on_pick(pick)
        .build(k)
        .key(key.to_owned())
}

fn pick_source(s: &mut State, source: Source) {
    s.features.themes.picked = Some(source);
    match source {
        Source::BuiltIn => {
            if derive::background_active(&s.features.themes) {
                background::disable(s);
            }
            community::disable_quietly(s);
            if s.features.themes.preview.is_some() {
                local::stop(s);
            }
        }
        Source::Background => background::resume(s),
        Source::Community => {
            background::stop_for_community(s);
            let next = s.features.themes.community.as_ref().filter(|c| !c.enabled);
            if let Some(id) = next.and_then(|c| c.installed_theme.as_ref()).map(|t| t.theme_id.clone()) {
                community::enable(s, Some(id));
            }
        }
    }
}

fn source(k: &Kit, shown: Source) -> El {
    const SOURCES: [(Source, &str); 3] = [
        (Source::BuiltIn, "view.themes.source.built_in"),
        (Source::Background, "view.themes.source.background"),
        (Source::Community, "view.themes.source.community"),
    ];
    let labels: Vec<String> = SOURCES.iter().map(|(_, key)| display(key)).collect();
    let selected = SOURCES.iter().position(|(source, _)| *source == shown);
    let title = display("view.themes.summary.header");
    let choice = segmented(k, "source", &title, &labels, selected, |s, at, _tx| {
            if let Some((source, _)) = SOURCES.get(at) {
                pick_source(s, *source);
            }
        });
    let line = col().key("themes-source").w_full().child(choice);
    // As wide as its words, except on a phone, where they need all of it.
    if ui::phone() { line } else { line.items_start() }
}

fn built_in(s: &State, k: &Kit) -> El {
    col()
        .key("themes-built-in")
        .w_full()
        .gap(8.0)
        .items_start()
        .child(hint(k, &display("view.themes.source.built_in_description")))
        .child(mode(s, k))
}

/// System, light and dark; only while nothing else decides the scheme.
pub fn mode(s: &State, k: &Kit) -> El {
    let labels: Vec<String> = THEME_MODE_OPTIONS
        .iter()
        .map(|mode| display(&crate::themes::theme_mode_label_key(mode)))
        .collect();
    let selected = THEME_MODE_OPTIONS.iter().position(|mode| *mode == s.features.themes.mode);
    let label = i18n::t("ui.themes.mode", "Light or dark");
    segmented(k, "mode", &label, &labels, selected, |s, at, tx| {
        let Some(mode) = THEME_MODE_OPTIONS.get(at) else { return };
        super::chose_mode(s, mode);
        load::appearance(s);
        tx.set_color_scheme(match *mode {
            "light" => rune::ColorScheme::Light,
            "dark" => rune::ColorScheme::Dark,
            _ => rune::ColorScheme::System,
        });
        load::save(s, load::MODE, (*mode).to_owned());
    })
}

fn choose_color(s: &mut State, key: &str) {
    s.theme_color = key.to_owned();
    load::save(s, load::COLOR, key.to_owned());
}

fn swatch_chip(
    k: &Kit,
    key: &str,
    label: &str,
    color: rune::Color,
    on: bool,
    press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .h(28.0)
        .px(10.0)
        .gap(6.0)
        .items_center()
        .radius(14.0)
        .border(1.0, if on { k.c.border_strong } else { k.c.border_muted })
        .fill(if on { k.c.surface_raised } else { rune::Color::TRANSPARENT })
        .hover_fill(k.c.hover)
        .on_press_tx(press)
        .child(el().size(10.0, 10.0).radius(5.0).fill(color))
        .child(text(label.to_owned()).font(k.ty.ui_compact).color(if on { k.c.text_base } else { k.c.text_muted }))
}

fn accent(s: &State, k: &Kit) -> El {
    let slice = &s.features.themes;
    let mut block = col().key("themes-accent").w_full().gap(8.0);
    let themed = derive::theme_controls_accent(slice);
    if themed {
        let name = slice
            .preview
            .as_ref()
            .map(|p| p.name.clone())
            .or_else(|| derive::active_theme(slice).map(|t| t.theme_name.clone()))
            .unwrap_or_default();
        let words = if slice.accent_override {
            display("view.themes.accent.override_hint")
        } else {
            display_with("view.themes.accent.provided_by_theme", &[("name", &name)])
        };
        let on = slice.accent_override;
        let label = display("view.themes.accent.override_theme");
        block = block.child(
            row()
                .w_full()
                .gap(12.0)
                .items_center()
                .child(hint(k, &words).grow(1.0).min_w(0.0))
                .child(
                    Switch::new(on)
                        .label(label)
                        .on_toggle_tx(move |s: &mut State, _tx| {
                            s.features.themes.accent_override = !on;
                            derive::rebuild(&mut s.features.themes);
                            load::save(s, load::ACCENT_OVERRIDE, (!on).to_string());
                        })
                        .build(k)
                        .key("accent-override"),
                ),
        );
    }
    if themed && !slice.accent_override {
        return block;
    }
    let mut chips: Vec<El> = theme_colors()
        .into_iter()
        .map(|(key, _, _)| {
            let color = ui::kit::accent(key, s.dark);
            let label = display(&theme_color_label_key(key));
            swatch_chip(k, &format!("accent:{key}"), &label, color, s.theme_color == key, move |s, _tx| {
                choose_color(s, key);
            })
        })
        .collect();
    let custom = s.theme_color.starts_with('#');
    let shown = if custom { s.theme_color.as_str() } else { DEFAULT_CUSTOM };
    let label = if custom {
        format!("{} {}", display("view.themes.accent.custom"), s.theme_color.to_uppercase())
    } else {
        display("view.themes.accent.custom")
    };
    let start = shown.to_owned();
    chips.push(swatch_chip(k, "accent:custom", &label, ui::kit::accent(shown, s.dark), custom, move |s, _tx| {
        s.features.themes.hsv = Hsv::from_hex(&start);
        s.features.themes.hex = TextEdit::new(start.clone());
        s.ui.toggle("themes-color");
    }));
    block.child(row().w_full().gap(6.0).flex_wrap().children(chips))
}

fn apply_custom(s: &mut State) {
    let typed = crate::trust::normalize_custom_theme_color(&s.features.themes.hex.text);
    let picked = typed.or_else(|| s.features.themes.hsv.map(Hsv::hex));
    if let Some(color) = picked {
        s.ui.open = None;
        choose_color(s, &color);
    }
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !s.ui.is_open("themes-color") {
        return;
    }
    let Some(hsv) = s.features.themes.hsv else { return };
    let picker = rune_kit::ColorPicker::new(hsv)
        .label(display("view.themes.accent.hex_label"))
        .hex_field(&s.features.themes.hex, |s: &mut State| &mut s.features.themes.hex)
        .on_change(|s: &mut State, hsv, _tx| s.features.themes.hsv = Some(hsv))
        .build(k)
        .key("accent-picker");
    let apply = button(k, "accent-apply", &i18n::display("view.settings.integrations.integration_api.port_apply"), ButtonVariant::Contrast, |s, _tx| {
        apply_custom(s);
    });
    Dialog::new("themes-color", display("view.themes.accent.custom"))
        .open(true)
        .width(300.0)
        .fit()
        .child(col().key("accent-body").px(16.0).pb(16.0).gap(12.0).items_center().child(picker).child(apply))
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer);
}
