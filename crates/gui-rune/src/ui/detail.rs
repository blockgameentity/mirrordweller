//! The pieces an open world, group, avatar or person is made of, so that all four
//! look alike.

use rune::{Color, El, Icon, Tx, col, el, icon, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit};

use super::icons;
use crate::entitydialog::Kind;
use crate::state::State;

/// The line between two blocks.
#[must_use]
pub fn divider(k: &Kit) -> El {
    el().w_full().h(1.0).fill(k.c.border_muted)
}

/// The way back to `place`, at the top left of what was opened from it.
#[must_use]
pub fn back_button(k: &Kit, key: &str, place: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(format!("{} {place}", crate::i18n::display("common.actions.back")))
        .h(28.0)
        .px(6.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(press)
        .child(icon(&icons::CHEVRON_LEFT, 14.0).color(k.c.icon_muted))
        .child(text(place.to_owned()).font(k.ty.ui).color(k.c.text_muted).truncate())
}

/// The buttons at the top of an open thing, and the icons at its far end. Long words
/// take a second line; the icons stay where they are.
#[must_use]
pub fn action_bar(key: &'static str, buttons: Vec<El>, icons: Vec<El>) -> El {
    row()
        .key(key)
        .w_full()
        .gap(2.0)
        .items_start()
        .child(row().w(0.0).grow(1.0).min_w(0.0).gap(4.0).flex_wrap().items_center().children(buttons))
        .children(icons)
}

/// A word about something, such as "Public". It is filled and has no outline: what
/// has one can be pressed.
#[must_use]
pub fn tag(k: &Kit, label: &str) -> El {
    coloured_tag(k, label, k.c.text_muted)
}

/// A tag whose colour says something, such as a trust rank.
#[must_use]
pub fn coloured_tag(k: &Kit, label: &str, color: rune::Color) -> El {
    row()
        .h(20.0)
        .px(6.0)
        .items_center()
        .radius(5.0)
        .fill(k.c.surface_raised)
        .child(text(label.to_owned()).font(k.ty.small).color(color).truncate())
}

/// Only for people who proved they are adults: the same mark at every instance.
#[must_use]
pub fn age_mark(k: &Kit, key: String) -> El {
    let help = crate::i18n::t("ui.instance.adults_only", "Only for people verified as 18+");
    el().key(key)
        .h(16.0)
        .center()
        .help(help.clone())
        .label(help)
        .child(text("18+").font(k.ty.small_medium).color(k.c.warning.fg))
}

/// `age_mark` for the instance at `location`, when it asks for it.
#[must_use]
pub fn age_mark_at(k: &Kit, location: &str, key: &str) -> Option<El> {
    let gated = crate::location::parse_location(location).age_gate;
    gated.then(|| age_mark(k, format!("{key}-age")))
}

/// Tags, then flags, on as many lines as they need, or nothing for none.
#[must_use]
pub fn tags_and_flags(k: &Kit, labels: &[String], languages: &[String]) -> Option<El> {
    if languages.is_empty() {
        return tags(k, labels);
    }
    let line = tags(k, labels).unwrap_or_else(|| row().w_full().flex_wrap().gap(4.0));
    Some(line.child(super::language_flags(k, languages).key("languages").h(20.0)))
}

/// Tags on as many lines as they need, or nothing for none.
#[must_use]
pub fn tags(k: &Kit, labels: &[String]) -> Option<El> {
    if labels.is_empty() {
        return None;
    }
    Some(row().w_full().flex_wrap().gap(4.0).children(labels.iter().map(|label| tag(k, label))))
}

/// A few numbers side by side, each over what it counts. `help` tells the rest.
#[must_use]
pub fn figures(k: &Kit, key: &str, list: &[(String, String, String)]) -> El {
    // Each is as wide as its words: equal shares would cut a long one beside a short one.
    row().key(key.to_owned()).w_full().flex_wrap().gap(16.0).children(list.iter().map(|(value, label, help)| {
        let cell = col()
            .gap(1.0)
            .child(text(value.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
            .child(text(label.clone()).font(k.ty.small).color(k.c.text_muted).truncate());
        if help.is_empty() { cell } else { cell.help(help.clone()) }
    }))
}

/// A button that is only a picture, drawn the same in every bar. `on` marks it as set.
#[must_use]
pub fn icon_button(
    k: &Kit,
    key: impl Into<String>,
    picture: &'static Icon,
    label: &str,
    on: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let button = IconButton::new(picture)
        .variant(if on { IconButtonVariant::Neutral } else { IconButtonVariant::GhostMuted })
        .label(label.to_owned())
        .on_press_tx(press);
    // The three dots have none, see `more_button`.
    let button = if picture.name == icons::ELLIPSIS.name { button } else { button.help(label.to_owned()) };
    button.build(k).key(key.into())
}

/// An icon button whose picture has a colour of its own (`El::color` on a built
/// button does not reach its icon).
#[must_use]
pub fn tinted(picture: &'static Icon, color: Color) -> IconButton {
    IconButton::from_el(rune::icon(picture, 16.0).color(color))
}

/// Reads a page or list again. Greyed out while it already does.
#[must_use]
pub fn refresh_button(
    k: &Kit,
    key: impl Into<String>,
    busy: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let label = crate::i18n::display("common.actions.refresh");
    IconButton::new(&icons::REFRESH_CW)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .disabled(busy)
        .on_press_tx(press)
        .build(k)
        .key(key.into())
}

/// The "…" that opens the menu `menu`.
#[must_use]
pub fn more_button(k: &Kit, key: impl Into<String>, menu: &str) -> El {
    let menu = menu.to_owned();
    // No tooltip: it says nothing the dots do not, and would lie over the open menu.
    IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(crate::i18n::display("accessibility.more"))
        .on_press_tx(move |s: &mut State, _tx| s.ui.toggle(&menu))
        .build(k)
        .key(key.into())
}

/// Right-clicking `row` opens the menu of its "…" button, named `menu`.
pub fn right_click(row: El, menu: impl Into<String>) -> El {
    let menu = menu.into();
    row.on_secondary_press(move |s: &mut State, _, _tx| s.ui.toggle(&menu))
}

/// Someone in a room.
#[derive(Debug, Clone, Default)]
pub struct Guest {
    /// Empty for a player VRChat's log only names.
    pub id: String,
    pub name: String,
    /// They made the room.
    pub creator: bool,
    /// Said after the name: how long they are here, or that they are on their way.
    pub note: String,
}

/// Someone in a room: their picture and name, which open their profile.
#[must_use]
pub fn guest(s: &State, k: &Kit, key: String, guest: &Guest) -> El {
    const FACE: f32 = 18.0;
    let face = match s.store.roster.friends.get(&guest.id) {
        Some(friend) => super::avatar(s, k, friend, FACE),
        None => el()
            .size(FACE, FACE)
            .radius(FACE / 2.0)
            .fill(k.c.surface_raised)
            .center()
            .child(icon(&icons::USER_ROUND, 11.0).color(k.c.icon_muted)),
    };
    let name = super::one_line(&guest.name);
    let chip = row()
        .key(key)
        .max_w(280.0)
        .h(26.0)
        .px(4.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .child(face)
        .child(text(name.clone()).font(k.ty.ui_compact).color(k.c.text_base).truncate().shrink().min_w(0.0))
        .children(guest.creator.then(|| {
            let made = crate::i18n::display("dialog.world.instances.instance_creator");
            el().help(made.clone()).label(made).child(icon(&icons::CROWN, 12.0).color(k.c.icon_muted))
        }))
        .children((!guest.note.is_empty()).then(|| {
            text(guest.note.clone()).font(k.ty.small).color(k.c.text_muted)
        }));
    if guest.id.is_empty() {
        return chip;
    }
    let id = guest.id.clone();
    chip.role("button")
        .label(name.clone())
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| crate::shell::inspect(s, Kind::User, &id, &name, tx))
}

/// The people of a room on as many lines as they need, pictures under the words above.
#[must_use]
pub fn guests(chips: Vec<El>) -> Option<El> {
    if chips.is_empty() {
        return None;
    }
    Some(row().w_full().mx(-4.0).flex_wrap().gap(2.0).children(chips))
}

/// The small framed button, for the main action of a row.
#[must_use]
pub fn row_button(
    k: &Kit,
    key: impl Into<String>,
    label: impl Into<String>,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    rune_kit::Button::new(label.into())
        .variant(rune_kit::ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press_tx(press)
        .build(k)
        .key(key.into())
}
