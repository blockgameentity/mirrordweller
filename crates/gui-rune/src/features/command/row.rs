//! One result.

use rune::{El, Icon, SurfaceFit, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use super::direct;
use super::model::{Command, Item, Target};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::section::Section;
use crate::state::{Route, State};
use crate::ui;
use crate::ui::icons;

const PICTURE: f32 = 28.0;

fn kind_icon(kind: Kind) -> &'static Icon {
    match kind {
        Kind::User => &icons::USER,
        Kind::World => &icons::GLOBE,
        Kind::Group => &icons::BOXES,
        Kind::Avatar => &icons::PERSON_STANDING,
    }
}

fn glyph(target: &Target) -> &'static Icon {
    match target {
        Target::Entity(kind, _) => kind_icon(*kind),
        Target::Page(route) => match route {
            Route::Settings => &icons::SETTINGS,
            Route::Themes => &icons::PALETTE,
            Route::Notification => &icons::INBOX,
            route => Section::of(*route).map_or(&icons::COMPASS, Section::icon),
        },
        Target::Tool(key) => crate::toolscatalog::tool(key)
            .map_or(&icons::WRENCH, |tool| ui::icon_by_name(tool.nav_icon)),
        Target::Setting(_) => &icons::SLIDERS_HORIZONTAL,
        Target::Command(command) => match command {
            Command::Status => &icons::CIRCLE_USER,
            Command::Profile => &icons::PENCIL,
            Command::RefreshFriends => &icons::REFRESH_CW,
            Command::Lock => &icons::LOCK,
            Command::Shortcuts => &icons::SQUARE_TERMINAL,
            Command::Updates => &icons::DOWNLOAD,
            Command::Changelog => &icons::HISTORY,
            Command::About => &icons::INFO,
            Command::Background => &icons::MINIMIZE2,
            Command::Restart => &icons::ROTATE_CCW,
            Command::SignOut => &icons::LOG_OUT,
            Command::Quit => &icons::POWER,
        },
        Target::Direct(direct::Target::Instance { .. } | direct::Target::ShortName(_)) => {
            &icons::DOOR_OPEN
        }
        Target::Direct(_) => &icons::LINK,
        Target::Discover(_) => &icons::SEARCH,
    }
}

fn picture(s: &State, k: &Kit, item: &Item) -> El {
    let user = matches!(item.target, Target::Entity(Kind::User, _));
    let radius = if user { PICTURE / 2.0 } else { 6.0 };
    let frame = el().size(PICTURE, PICTURE).radius(radius);
    let face = match s.ui.images.get(&s.backend, &item.image, PICTURE) {
        Some(pixels) if matches!(item.target, Target::Entity(Kind::Group, _)) => {
            ui::sign(k, frame, &pixels)
        }
        Some(pixels) => frame.pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame
            .center()
            .fill(if matches!(item.target, Target::Entity(..)) {
                k.c.surface_base
            } else {
                rune::Color::TRANSPARENT
            })
            .child(icon(glyph(&item.target), 16.0).color(k.c.icon_muted)),
    };
    let dot = item.status.as_deref().map(|status| {
        el()
            .pin(None, None, Some(-1.0), Some(-1.0))
            .size(9.0, 9.0)
            .radius(4.5)
            .fill(ui::status_color(status))
            .border(1.5, k.c.surface_raised)
    });
    el().size(PICTURE, PICTURE).child(face).children(dot)
}

pub fn result_row(s: &State, k: &Kit, item: &Item, index: usize, selected: bool) -> El {
    let chosen = item.clone();
    let tall = !item.detail.is_empty();
    let words = col()
        .grow(1.0)
        .w(0.0)
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(text(item.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate().shrink())
                .children(ui::favorite_mark(k, item.favorite)),
        )
        .children(tall.then(|| {
            let detail = text(item.detail.clone()).font(k.ty.small).color(k.c.text_muted).truncate();
            row()
                .gap(5.0)
                .items_center()
                .children(item.join.as_deref().and_then(|tag| crate::ui::location_flag(k, tag)))
                .child(detail.shrink())
        }));
    let join = item.join.clone().map(|_| {
        let joined = item.clone();
        Button::new(i18n::display("component.instance_action_bar.join"))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Regular)
            .build(k)
            .key(format!("command-join-{index}"))
            .on_press_tx(move |s: &mut State, tx| super::perform::run(s, &joined, true, tx))
    });
    row()
        .key(super::view::row_key(index))
        .role("option")
        .label(item.name.clone())
        .w_full()
        .h(if tall { 44.0 } else { 36.0 })
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .fill(if selected { k.c.pressed } else { rune::Color::TRANSPARENT })
        .on_pointer_move(super::view::hover(index))
        .on_press_tx(move |s: &mut State, tx| super::perform::run(s, &chosen, false, tx))
        .child(picture(s, k, item))
        .child(words)
        .children((!item.hint.is_empty()).then(|| {
            text(item.hint.clone()).font(k.ty.small).color(k.c.text_faint)
        }))
        .children(join)
}
