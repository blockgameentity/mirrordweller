//! The panel of a visit: its facts, who was there as a table or timeline.

use rune::{El, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu, SegmentedControl};

use super::super::util;
use super::{Details, Place, actions, load, table, timeline};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::{self, icons};

pub(crate) fn build(s: &State, k: &Kit, layer: &mut Vec<El>, place: Place) -> El {
    let Some(details) = (place.get)(s) else {
        return col().h_full().child(ui::empty(
            k,
            &icons::HISTORY,
            &i18n::display("dialog.previous_instances.empty.no_instance_selected"),
            &i18n::display(
                "dialog.previous_instances.description.select_an_instance_row_to_view_its_details",
            ),
            None,
        ));
    };
    let mut content = col().h_full().min_h(0.0).px(16.0).pb(8.0).gap(10.0);
    content = content.child(head(s, k, layer, place, details)).child(facts(s, k, place, details).key("visit-facts"));
    if !details.avatars.is_empty() {
        content = content.child(avatars(s, k, place, details).key("visit-avatars"));
    }
    let tabs = SegmentedControl::new(
        &[
            i18n::display("dialog.previous_instances.table_view"),
            i18n::display("dialog.previous_instances.chart_view"),
        ],
        Some(usize::from(details.timeline)),
    )
    .fit()
    .label(i18n::display("dialog.previous_instances.info"))
    .on_pick(move |s: &mut State, at, _tx| {
        if let Some(details) = (place.get_mut)(s) {
            details.timeline = at == 1;
        }
    })
    .build(k);
    let count = i18n::display_with(
        "dialog.previous_instances.label.players_count",
        &[("count", &details.players.len().to_string())],
    );
    content = content.child(
        row()
            .key("visit-tabs")
            .w_full()
            .items_center()
            .child(tabs)
            .child(spacer())
            .child(text(count).font(k.ty.small).color(k.c.text_muted)),
    );
    let waiting = ui::loading(k, &details.load, move |s: &mut State, _tx| load(s, place));
    let body = match waiting {
        Some(waiting) => waiting,
        None if details.timeline => timeline::timeline(s, k, place, details),
        None => table::players(s, k, place, details),
    };
    content.child(col().key("visit-body").w_full().grow(1.0).min_h(0.0).child(body.w_full().grow(1.0).min_h(0.0)))
}

/// Opens a profile, after whatever holds the panel has made room for it.
pub(super) fn open(
    s: &mut State,
    tx: &mut rune::Tx,
    place: Place,
    kind: Kind,
    id: &str,
    title: &str,
) {
    (place.leave)(s);
    crate::shell::inspect(s, kind, id, title, tx);
}

fn head(s: &State, k: &Kit, layer: &mut Vec<El>, place: Place, details: &Details) -> El {
    let visit = &details.visit;
    let back = i18n::display("common.actions.back");
    let mut head = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            IconButton::new(&icons::ARROW_LEFT)
                .variant(IconButtonVariant::GhostMuted)
                .label(back.clone())
                .help(back)
                .on_press(move |s: &mut State| (place.close)(s))
                .build(k)
                .key("visit-back"),
        );
    // A phone needs the room for the name and the number of the instance.
    if !details.thumbnail.is_empty() && !ui::phone() {
        head = head.child(util::picture(s, k, &details.thumbnail, (64.0, 48.0), 6.0, &icons::GLOBE));
    }
    let world = parse_location(&visit.location).world_id;
    let name = details.world();
    let mut heading = text(name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate();
    if !world.is_empty() {
        let open_as = name.clone();
        heading = heading
            .key("visit-world")
            .role("button")
            .label(name.clone())
            .help(name.clone())
            .on_press_tx(move |s: &mut State, tx| {
                open(s, tx, place, Kind::World, &world, &open_as);
            });
    }
    let room = text(visit.room()).font(k.ty.small).color(k.c.text_muted).shrink().min_w(0.0).truncate();
    let room = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .children(crate::ui::location_flag(k, &visit.location))
        .child(room)
        .children(crate::ui::age_mark_at(k, &visit.location, "visit"));
    head = head.child(col().grow(1.0).w(0.0).gap(2.0).items_start().child(heading).child(room));
    let copy = i18n::display("dialog.previous_instances.action.copy_world_name");
    head = head.child(
        IconButton::new(&icons::COPY)
            .variant(IconButtonVariant::GhostMuted)
            .label(copy.clone())
            .help(copy)
            .on_press_tx(move |s: &mut State, tx| {
                tx.copy(name.clone());
                let value = i18n::display("dialog.world.info.name");
                s.ui.toasts.success(i18n::display_with(
                    "dialog.world.dynamic.value_copied",
                    &[("value", &value)],
                ));
            })
            .build(k)
            .key("visit-copy"),
    );
    if visit.location.is_empty() {
        return head;
    }
    let location = visit.location.clone();
    head = head.child(
        Button::new(i18n::display("component.instance_action_bar.join"))
            .variant(ButtonVariant::Neutral)
            .on_press_tx(move |s: &mut State, tx| {
                (place.leave)(s);
                crate::features::invites::launch(s, &location, tx);
            })
            .build(k)
            .key("visit-detail-launch"),
    );
    const MENU: &str = "visit-more";
    let more = i18n::display("dialog.previous_instances.action.more_actions");
    let location = visit.location.clone();
    let button = IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(more)
        .on_press_tx(move |s: &mut State, _tx| {
            actions::ensure(s, &location);
            s.ui.toggle(MENU);
        })
        .build(k)
        .key("visit-more-button");
    let mut menu = Menu::new(MENU)
        .trigger(button)
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| s.ui.open = None);
    for item in actions::items(s, &visit.location) {
        menu = menu.item(item);
    }
    head.child(menu.build(k, layer))
}

fn facts(s: &State, k: &Kit, place: Place, details: &Details) -> El {
    let visit = &details.visit;
    let creator = match visit.owner() {
        Some((group, id)) => {
            let name = if group && !visit.group_name.is_empty() {
                visit.group_name.clone()
            } else {
                details.name_of(s, &id)
            };
            let kind = if group { Kind::Group } else { Kind::User };
            let title = name.clone();
            // As tall as the facts beside it.
            row().h(20.0).items_center().child(ui::text_link(k, "visit-creator", &name, move |s, tx| {
                open(s, tx, place, kind, &id, &title);
            }))
        }
        None => text("\u{2014}".to_owned()).font(k.ty.ui).color(k.c.text_muted),
    };
    row()
        .w_full()
        .gap(if ui::phone() { 12.0 } else { 20.0 })
        .items_center()
        .flex_wrap()
        .child(ui::stat(
            k,
            &util::written(visit.joined_ms(), crate::i18n::moment::recent),
            &i18n::display("table.previous_instances.date"),
        ))
        .child(ui::stat(k, &util::length(visit.time), &i18n::display("table.previous_instances.time")))
        .child(
            col().gap(2.0).child(creator).child(
                text(i18n::display("table.previous_instances.instance_creator"))
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            ),
        )
}

/// The avatars the user wore there, in order.
fn avatars(s: &State, k: &Kit, place: Place, details: &Details) -> El {
    let mut strip = row().w_full().gap(6.0).items_center().flex_wrap().child(
        text(i18n::display("table.previous_instances.avatars"))
            .font(k.ty.small)
            .color(k.c.text_muted),
    );
    for (i, worn) in details.avatars.iter().enumerate() {
        let name = load::avatar_name(worn);
        let url = load::picture_of(worn);
        let help = format!(
            "{name} \u{b7} {} \u{2013} {}",
            util::clock(worn.started_at_ms),
            util::clock(worn.ended_at_ms)
        );
        let (id, title) = (worn.avatar_id.clone(), name.clone());
        strip = strip.child(
            el().key(format!("worn-{i}"))
                .role("button")
                .label(name)
                .help(help)
                .radius(14.0)
                .on_press_tx(move |s: &mut State, tx| {
                    open(s, tx, place, Kind::Avatar, &id, &title);
                })
                .child(util::picture(s, k, url, (28.0, 28.0), 14.0, &icons::PERSON_STANDING)),
        );
    }
    strip
}
