//! Search results: rows for people and groups, picture cards for the rest.

use std::borrow::Cow;

use rune::{El, TextStyle, col, row, text};
use rune_kit::Kit;
use serde_json::Value;

use super::super::util;
use super::host;
use super::model::{self, number, text as field};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::searchpage::replace_bio_symbols;
use crate::searchsizes::Tab;
use crate::state::State;
use crate::ui::{self, icons};

const ROW: f32 = 64.0;
const GAP: f32 = 8.0;
const CARD: f32 = 160.0;
/// The name and the line under it.
pub const CAPTION: f32 = 44.0;

/// How many cards fit a row, how wide each is, and how tall its picture.
pub fn columns(width: f32) -> (usize, f32, f32) {
    let usable = (width - 40.0).max(CARD);
    let count = (((usable + GAP) / (CARD + GAP)).floor() as usize).max(1);
    let card = ((usable - GAP * (count - 1) as f32) / count as f32).floor();
    (count, card, (card * 0.5625).floor())
}

/// What pressing a card or row opens.
#[derive(Clone)]
pub struct Target {
    pub kind: Kind,
    pub id: String,
    pub name: String,
}

pub fn pressable(el: El, k: &Kit, key: String, target: Target) -> El {
    let label = target.name.clone();
    el.key(key)
        .role("button")
        .label(label)
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, target.kind, &target.id, &target.name, tx);
        })
}

fn line(value: String, font: TextStyle, color: rune::Color) -> El {
    text(value).font(font).color(color).truncate()
}

fn thumbnail<'a>(row: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter().map(|key| field(row, key)).find(|url| !url.is_empty()).unwrap_or_default()
}

fn person(s: &State, k: &Kit, user: &Value) -> El {
    let url = thumbnail(
        user,
        &["userIcon", "profilePicOverrideThumbnail", "currentAvatarThumbnailImageUrl"],
    );
    let name = field(user, "displayName").to_owned();
    let rank = model::trust_key(user);
    let trust = crate::trust::trust_color(rank);
    let prefs = &s.features.worlds.prefs;
    let rank_colour = crate::trust::normalize_trust_colors(prefs.trust_colors.as_ref())
        .into_iter()
        .find(|(key, _)| *key == rank)
        .and_then(|(_, hex)| crate::ui::contrast::hex_on_page(&hex, k))
        .unwrap_or(k.c.text_base);
    let name_colour = if prefs.random_colours {
        let own = crate::features::people::colour::name_colour(
            field(user, "id"),
            s.dark,
            &prefs.colour_style,
        );
        crate::ui::contrast::on_page(own, k)
    } else {
        rank_colour
    };
    let mut top = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(line(name.clone(), k.ty.ui_medium, name_colour));
    if let Some(trust) = trust {
        top = top.child(line(i18n::display(trust.label_key), k.ty.small, rank_colour));
    }
    let languages = model::languages(user);
    for language in languages.iter().take(2) {
        top = top.child(line((*language).to_owned(), k.ty.small, k.c.text_faint));
    }
    if languages.len() > 2 {
        top = top.child(line(format!("+{}", languages.len() - 2), k.ty.small, k.c.text_faint));
    }
    let bio = replace_bio_symbols(field(user, "bio")).replace('\n', " ");
    let body = col()
        .grow(1.0)
        .w(0.0)
        .gap(2.0)
        .child(top)
        .child(line(bio, k.ty.small, k.c.text_muted));
    row()
        .w_full()
        .h(ROW)
        .px(8.0)
        .gap(12.0)
        .items_center()
        .child(util::picture(s, k, url, (44.0, 44.0), 22.0, &icons::USER))
        .child(body)
}

fn group(s: &State, k: &Kit, group: &Value) -> El {
    let code = format!("{}.{}", field(group, "shortCode"), field(group, "discriminator"));
    let top = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(line(field(group, "name").to_owned(), k.ty.ui_medium, k.c.text_base))
        .child(rune::icon(&icons::USERS, 12.0).color(k.c.icon_faint))
        .child(line(number(group, "memberCount").to_string(), k.ty.small, k.c.text_muted))
        .child(line(code.trim_matches('.').to_owned(), k.ty.small, k.c.text_faint));
    let description = replace_bio_symbols(field(group, "description")).replace('\n', " ");
    let body = col()
        .grow(1.0)
        .w(0.0)
        .gap(2.0)
        .child(top)
        .child(line(description, k.ty.small, k.c.text_muted));
    let url = thumbnail(group, &["iconUrl", "iconUrlThumbnail"]);
    row()
        .w_full()
        .h(ROW)
        .px(8.0)
        .gap(12.0)
        .items_center()
        .child(util::picture(s, k, url, (44.0, 44.0), 8.0, &icons::USERS))
        .child(body)
}

/// A picture with a name and a line under it.
pub fn card(picture: El, k: &Kit, name: String, detail: String, width: f32) -> El {
    col()
        .w(width)
        .gap(2.0)
        .child(picture)
        .child(line(name, k.ty.ui, k.c.text_base).w_full().px(4.0))
        .child(line(detail, k.ty.small, k.c.text_muted).w_full().px(4.0))
}

fn media(s: &State, k: &Kit, tab: Tab, row_value: &Value, width: f32, image: f32) -> El {
    let url = thumbnail(row_value, &["thumbnailImageUrl", "imageUrl"]);
    let author = field(row_value, "authorName").to_owned();
    let (fallback, detail) = if tab == Tab::World {
        let occupants = number(row_value, "occupants");
        let detail = if occupants > 0 {
            format!("{occupants} \u{b7} {author}")
        } else {
            author
        };
        (&icons::GLOBE, detail)
    } else {
        (&icons::PERSON_STANDING, author)
    };
    let picture = util::picture(s, k, url, (width, image), 8.0, fallback);
    card(picture, k, field(row_value, "name").to_owned(), detail, width)
}

fn target(tab: Tab, value: &Value) -> Target {
    let (kind, name) = match tab {
        Tab::User => (Kind::User, "displayName"),
        Tab::World => (Kind::World, "name"),
        Tab::Avatar => (Kind::Avatar, "name"),
        Tab::Group => (Kind::Group, "name"),
    };
    Target { kind, id: field(value, "id").to_owned(), name: field(value, name).to_owned() }
}

fn visible(s: &State, tab: Tab) -> &[Value] {
    &s.features.worlds.discover.results(tab).rows
}

/// The last line, while there may be more: seeing it asks for them.
fn foot(s: &State, k: &Kit, tab: Tab) -> El {
    let results = s.features.worlds.discover.results(tab);
    ui::more(k, "discover-more", results.rows.len(), results.failed.as_deref(), move |s, _| host::more(s, tab))
}

pub fn list(s: &State, tab: Tab) -> El {
    let results = s.features.worlds.discover.results(tab);
    let (count, seq, foots) = (results.rows.len(), results.seq, usize::from(results.next.is_some()));
    // A new search starts at its top.
    let key = format!("discover-{}-{seq}", tab.key());
    if matches!(tab, Tab::User | Tab::Group) {
        return ui::rows(
            &key,
            count + foots,
            ROW,
            move |s, at| {
                Cow::Owned(visible(s, tab).get(at).map_or_else(|| "foot".to_owned(), |v| {
                    format!("{}-{at}", field(v, "id"))
                }))
            },
            move |s, at| {
                let k = ui::kit(s);
                let Some(value) = visible(s, tab).get(at) else { return foot(s, &k, tab) };
                let body = if tab == Tab::User { person(s, &k, value) } else { group(s, &k, value) };
                let id = field(value, "id");
                // The list names its rows itself, so the pressable one sits inside.
                col().w_full().child(pressable(body, &k, format!("result-{id}"), target(tab, value)))
            },
        );
    }
    let (per_row, width, image) = columns(s.features.worlds.discover.width);
    let lines = count.div_ceil(per_row);
    ui::rows(
        &key,
        lines + foots,
        image + CAPTION + GAP,
        move |_, at| Cow::Owned(if at < lines { format!("cards-{at}") } else { "foot".to_owned() }),
        move |s, at| {
            let k = ui::kit(s);
            if at >= lines {
                return foot(s, &k, tab);
            }
            let mut line = row().w_full().h(image + CAPTION + GAP).px(12.0).gap(GAP).items_start();
            for value in visible(s, tab).iter().skip(at * per_row).take(per_row) {
                let body = media(s, &k, tab, value, width, image);
                let id = field(value, "id");
                line = line.child(pressable(body, &k, format!("result-{id}"), target(tab, value)));
            }
            line
        },
    )
}
