//! The picture grid: only the rows of cards on screen are built.

use rune::{El, GrowthSpec, ScrollSpec, SurfaceFit, col, el, icon, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Spinner};

use super::layout::Density;
use super::model::Row;
use super::{menu, tags};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// The name, the facts and the buttons under a picture.
const WORDS: f32 = 82.0;

/// How many cards fit `width`, and how wide and tall each is.
#[must_use]
pub fn fit(width: f32, density: Density) -> (usize, f32, f32) {
    let (narrowest, gap) = density.card();
    // Two beside each other on a phone.
    let narrowest = if crate::ui::phone() { narrowest.min(150.0) } else { narrowest };
    let room = if width > 0.0 { width - crate::ui::edge() * 2.0 } else { 600.0 };
    let columns = (((room + gap) / (narrowest + gap)).floor() as usize).max(1);
    let card = ((room - gap * (columns - 1) as f32) / columns as f32).max(80.0).floor();
    (columns, card, (card * 0.75).round() + WORDS)
}

pub fn view(s: &State, k: &Kit) -> El {
    let slice = &s.features.avatars;
    let density = slice.density;
    let (columns, width, height) = fit(slice.width, density);
    let gap = density.card().1;
    let count = slice.shown.len().div_ceil(columns);
    let kit = k.clone();
    col().key("my-avatars-grid").w_full().h_full().scroll(ScrollSpec::default()).child(
        col()
            .key("my-avatars-grid-rows")
            .w_full()
            .px(crate::ui::edge())
            .growth(GrowthSpec::default())
            .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
                count,
                height + gap,
                move |s: &State, i| {
                    let slice = &s.features.avatars;
                    let first = slice.shown.get(i * columns).and_then(|at| slice.rows.get(*at));
                    first.map_or_else(String::new, |it| format!("cards-{}", it.id)).into()
                },
                crate::ui::roomed(move |s: &State, i| {
                    let slice = &s.features.avatars;
                    let cards = slice
                        .shown
                        .iter()
                        .skip(i * columns)
                        .take(columns)
                        .filter_map(|at| slice.rows.get(*at))
                        .map(|it| card(s, &kit, it, width, height));
                    row().w_full().h(height).gap(gap).children(cards)
                }),
            ),
    )
}

fn picture(s: &State, k: &Kit, it: &Row, width: f32, height: f32) -> El {
    let frame = el().w(width).h(height).radius(10.0).fill(k.c.surface_raised).shrink();
    match s.ui.images.get(&s.backend, it.picture(), width) {
        Some(pixels) => frame.clip_rounded(10.0).pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame
            .center()
            .child(icon(&icons::PERSON_STANDING, (height * 0.3).min(40.0)).color(k.c.icon_faint)),
    }
}

/// `PC · Quest · iOS`.
pub fn platforms(it: &Row) -> String {
    let platforms = [
        (it.platforms.is_pc, "PC"),
        (it.platforms.is_quest, "Quest"),
        (it.platforms.is_ios, "iOS"),
    ];
    platforms.iter().filter(|p| p.0).map(|p| p.1).collect::<Vec<_>>().join(" · ")
}

fn facts(k: &Kit, it: &Row, width: f32) -> El {
    let mut line = row().w_full().h(18.0).gap(4.0).items_center().clip_rounded(0.0);
    if !it.is_public() {
        let private = i18n::display("dialog.avatar.tags.private");
        line = line.child(
            row()
                .label(private.clone())
                .help(private)
                .child(icon(&icons::LOCK, 12.0).color(k.c.icon_muted)),
        );
    }
    line = line.child(text(platforms(it)).font(k.ty.small).color(k.c.text_muted).truncate());
    // Room for a tag or two beside the platforms.
    let shown = if width < 150.0 { 0 } else { usize::from(width >= 220.0) + 1 };
    if !it.tags.is_empty() {
        line = line.child(spacer());
        for tag in it.tags.iter().take(shown) {
            line = line.child(tags::tag_chip(k, &tag.tag, tag.color.as_deref()).max_w(72.0));
        }
        if it.tags.len() > shown {
            let names: Vec<&str> = it.tags.iter().map(|tag| tag.tag.as_str()).collect();
            let more = format!("+{}", it.tags.len() - shown);
            line = line.child(
                row()
                    .label(names.join(", "))
                    .help(names.join(", "))
                    .child(text(more).font(k.ty.small).color(k.c.text_muted)),
            );
        }
    }
    line
}

fn card(s: &State, k: &Kit, it: &Row, width: f32, height: f32) -> El {
    let id = it.id.clone();
    let name = if it.name.is_empty() {
        i18n::display("view.my_avatars.label.untitled_avatar")
    } else {
        it.name.clone()
    };
    let worn = super::current_avatar(s) == it.id;
    let busy = s.features.avatars.busy.contains(&it.id);
    let (open_id, open_name, menu_id) = (id.clone(), name.clone(), id.clone());
    let face = col()
        .key(format!("avatar-face-{id}"))
        .w(width)
        .gap(2.0)
        .role("button")
        .label(name.clone())
        .radius(10.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Kind::Avatar, &open_id, &open_name, tx);
        })
        .child(picture(s, k, it, width, height - WORDS))
        .child(text(name).font(k.ty.ui_medium).color(k.c.text_base).truncate().w_full())
        .child(facts(k, it, width));
    let wear: El = if busy {
        row().h(26.0).px(8.0).items_center().child(Spinner::new().build(k))
    } else if worn {
        row()
            .h(26.0)
            .gap(4.0)
            .items_center()
            .child(icon(&icons::CHECK, 14.0).color(k.c.icon_accent))
            .child(
                text(i18n::t("ui.avatars.wearing", "Wearing"))
                    .font(k.ty.ui)
                    .color(k.c.text_accent),
            )
    } else {
        let target = id.clone();
        Button::new(i18n::t("ui.avatars.wear", "Wear"))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| super::actions::wear(s, &target))
            .build(k)
            .key(format!("avatar-wear-{id}"))
    };
    let buttons = row()
        .w_full()
        .h(28.0)
        .items_center()
        .child(wear)
        .child(spacer())
        .child(menu::more(k, &id, format!("avatar-more-{id}")));
    col()
        .key(format!("avatar-card-{id}"))
        .w(width)
        .h(height)
        .gap(2.0)
        .on_secondary_press(move |s: &mut State, press, _| menu::open(s, &menu_id, press))
        .child(face)
        .child(buttons)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fill_the_width() {
        let (columns, card, height) = fit(860.0, Density::Standard);
        assert_eq!(columns, 4);
        assert!(card >= 192.0 && card * 4.0 + 36.0 <= 820.0);
        assert!(height > card * 0.75);
        assert_eq!(fit(200.0, Density::Standard).0, 1);
        assert!(fit(860.0, Density::Dense).0 > columns);
    }
}
