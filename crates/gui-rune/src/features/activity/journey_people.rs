//! The people of one visit: friends as chips, strangers as names.

use rune::{col, el, row, text, El, Tx};
use rune_kit::{Button, ButtonVariant, Kit, Popover};
use vrcx_0_contracts::activity_page::ActivityJourneyCompanion;

use super::model::duration;
use super::{parts, Density};
use crate::entitydialog::Kind;
use crate::features::now::decorations;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub(super) fn inspect(el: El, kind: Kind, id: &str, name: &str) -> El {
    if id.is_empty() {
        return el;
    }
    let (id, name) = (id.to_owned(), name.to_owned());
    el.role("button")
        .label(name.clone())
        .on_press_tx(move |s: &mut State, tx: &mut Tx| {
            crate::shell::inspect(s, kind, &id, &name, tx);
        })
}

/// A friend or favourite of the visit, in their VRC+ cosmetics if the page
/// shows them.
pub(super) fn friend(
    s: &State,
    k: &Kit,
    density: Density,
    person: &ActivityJourneyCompanion,
    key: &str,
) -> El {
    let prefs = &s.features.activity.prefs;
    let (size, two_lines) = match density {
        Density::Standard => (28.0, true),
        Density::Compact => (22.0, false),
        Density::Dense => (20.0, false),
    };
    let favorite = s.store.favorites.is_friend_favorite(&person.user_id);
    let mut name = row().gap(4.0).items_center().child(
        text(person.display_name.clone()).font(k.ty.ui).color(k.c.text_base).truncate().max_w(130.0),
    );
    if favorite {
        let words = i18n::display("view.favorite.label.favorite");
        name = name.child(
            rune::icon(&icons::HEART, 11.0).color(k.c.icon_accent).label(words.clone()).help(words),
        );
    }
    let mut words = col().grow(1.0).w(0.0).child(name);
    if two_lines && person.shared_ms > 0 {
        words =
            words.child(text(duration(person.shared_ms)).font(k.ty.small).color(k.c.text_muted));
    }
    let record = s.store.roster.friends.get(&person.user_id);
    let mut face = el().size(size, size).child(parts::face(s, k, &person.user_id, size));
    if let Some(frame) =
        record.filter(|_| prefs.frames).and_then(|f| decorations::frame(s, f, size))
    {
        face = face.child(frame);
    }
    let plate =
        record.filter(|_| prefs.nameplates).and_then(|f| decorations::plate(s, f, false, 8.0));
    let chip = row()
        .w(200.0)
        .h(if two_lines { 40.0 } else { 30.0 })
        .gap(8.0)
        .pl(4.0)
        .pr(8.0)
        .radius(8.0)
        .items_center()
        .hover_fill(k.c.hover)
        .children(plate)
        .child(face)
        .child(words);
    let anchor = format!("activity-friend-{key}-{}", person.user_id);
    let chip = crate::shell::person_hover(chip, anchor, &person.user_id);
    inspect(chip, Kind::User, &person.user_id, &person.display_name)
}

pub(super) fn stranger(k: &Kit, person: &ActivityJourneyCompanion, key: &str) -> El {
    let name = row()
        .key(format!("activity-stranger-{key}-{}-{}", person.user_id, person.display_name))
        .help(duration(person.shared_ms))
        .hover_fill(k.c.hover)
        .child(
            text(person.display_name.clone()).font(k.ty.ui).color(k.c.text_muted).truncate().max_w(140.0),
        );
    inspect(name, Kind::User, &person.user_id, &person.display_name)
}

/// Everyone not named in the entry.
pub(super) fn others(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    list: &[&ActivityJourneyCompanion],
    key: &str,
) -> El {
    let label = i18n::plural("view.activity.journey.others_count", list.len());
    let popover = format!("activity-others-{key}");
    let toggle = popover.clone();
    let trigger = Button::new(label.clone())
        .variant(ButtonVariant::Neutral)
        .on_press(move |s: &mut State| s.ui.toggle(&toggle))
        .build(k)
        .key(format!("{popover}-button"));
    if !s.ui.is_open(&popover) {
        return trigger;
    }
    let rows = list.iter().enumerate().map(|(i, person)| {
        let line = row()
            .key(format!("{popover}-{i}"))
            .w_full()
            .px(6.0)
            .py(3.0)
            .gap(12.0)
            .radius(6.0)
            .items_center()
            .hover_fill(k.c.hover)
            .child(
                text(person.display_name.clone())
                    .font(k.ty.ui)
                    .color(k.c.text_base)
                    .grow(1.0)
                    .w(0.0)
                    .truncate(),
            )
            .child(text(duration(person.shared_ms)).font(k.ty.small).color(k.c.text_muted));
        inspect(line, Kind::User, &person.user_id, &person.display_name)
    });
    Popover::new(&popover)
        .label(label)
        .trigger(trigger)
        .open(true)
        .padding(6.0)
        .child(
            col()
                .key(format!("{popover}-list"))
                .w(240.0)
                .max_h(280.0)
                .scroll(rune::ScrollSpec::default())
                .children(rows),
        )
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer)
}
