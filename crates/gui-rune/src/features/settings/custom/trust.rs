//! The colour each trust rank is drawn with.

use std::collections::HashMap;

use rune::{El, TextEdit, Tx, el, row};
use rune_kit::{Kit, TextInput};

use crate::features::settings::{rows as line, save, text as drafts};
use crate::i18n;
use crate::state::State;
use crate::trust::{is_valid_trust_color, normalize_trust_colors, trust_color};

const KEY: &str = "VRCX_trustColor";

const RANKS: &[(&str, &str)] = &[
    ("untrusted", "visitor"),
    ("basic", "new_user"),
    ("known", "user"),
    ("trusted", "known_user"),
    ("veteran", "trusted_user"),
    ("vip", "vrchat_team"),
    ("troll", "nuisance"),
];

/// Every rank's colour as stored, with the defaults filled in.
#[must_use]
pub fn colors(s: &State) -> Vec<(&'static str, String)> {
    let stored = s
        .features
        .settings
        .prefs
        .raw(KEY)
        .and_then(|value| serde_json::from_str::<serde_json::Value>(value).ok());
    normalize_trust_colors(stored.as_ref())
}

fn store(s: &mut State, colors: Vec<(&'static str, String)>) {
    let map: HashMap<&str, String> = colors.into_iter().collect();
    match serde_json::to_string(&map) {
        Ok(json) => save::save(s, KEY, json),
        Err(error) => s.ui.toasts.error(error.to_string()),
    }
}

fn set_color(s: &mut State, rank: &'static str, color: &str) {
    let color = color.trim();
    if !is_valid_trust_color(color) {
        s.ui.toasts.error(i18n::t("ui.settings.bad_color", "Write the colour as #RRGGBB."));
        return;
    }
    let mut next = colors(s);
    for (name, value) in &mut next {
        if *name == rank {
            *value = color.to_uppercase();
        }
    }
    store(s, next);
    s.features.settings.drafts.insert(rank, TextEdit::new(color.to_uppercase()));
}

fn parse(color: &str) -> Option<rune::Color> {
    rune::color::hex(color)
}

fn swatch(k: &Kit, color: &str) -> El {
    let fill = parse(color).unwrap_or(rune::Color::TRANSPARENT);
    el().w(16.0).h(16.0).radius(8.0).fill(fill).border(1.0, k.c.border_muted)
}

#[must_use]
pub fn rows(s: &State, k: &Kit) -> Vec<El> {
    let header = line::line(
        k,
        s,
        "trust-colors",
        &i18n::display("view.settings.appearance.user_colors.trust_colors"),
        Some(&i18n::display("view.settings.appearance.user_colors.trust_colors_description")),
        line::button(k, "trust-reset", &i18n::display("dialog.shared_feed_filters.reset"), |s, _tx| {
            let defaults = normalize_trust_colors(None);
            for (rank, color) in &defaults {
                s.features.settings.drafts.insert(*rank, TextEdit::new(color.clone()));
            }
            store(s, defaults);
        }),
    );
    let mut out = vec![header];
    for ((rank, color), (_, name)) in colors(s).into_iter().zip(RANKS) {
        let label = i18n::display(&format!("view.settings.appearance.user_colors.trust_levels.{name}"));
        let presets = trust_color(rank).map(|entry| entry.presets).unwrap_or_default();
        let draft = s
            .features
            .settings
            .drafts
            .get(rank)
            .cloned()
            .unwrap_or_else(|| TextEdit::new(color.clone()));
        // The one in use shows beside the field.
        let choices = row().gap(4.0).children(presets.iter().filter(|preset| !preset.eq_ignore_ascii_case(&color)).map(|preset| {
            let preset: &'static str = preset;
            row()
                .key(format!("preset:{rank}:{preset}"))
                .role("button")
                .label(format!("{label} {preset}"))
                .on_press_tx(move |s: &mut State, _tx: &mut Tx| set_color(s, rank, preset))
                .child(swatch(k, preset))
        }));
        let commit = move |s: &mut State, _tx: &mut Tx| {
            let typed = drafts::peek(s, rank).text.to_owned();
            set_color(s, rank, &typed);
        };
        let field = TextInput::new(&draft)
            .label(label.clone())
            .width(Some(100.0))
            .on_edit({
                let initial = color.clone();
                move |s: &mut State| {
                    s.features
                        .settings
                        .drafts
                        .entry(rank)
                        .or_insert_with(|| TextEdit::new(initial.clone()))
                }
            })
            .on_submit(commit)
            .build(k)
            .key(format!("trust:{rank}"));
        let control = line::controls([choices, swatch(k, &color), field]);
        out.push(line::line(k, s, &format!("trust-row:{rank}"), &label, None, control));
    }
    out
}
