//! The panel of a visit: its facts, who was there as a table or timeline.

use rune::{El, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu, SegmentedControl};

use super::super::util;
use super::{Details, Place, actions, load, table, timeline};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::location::{parse_location, resolve_region};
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
    content = content.child(head(s, k, layer, place, details)).child(facts(s, k, place, details));
    if !details.avatars.is_empty() {
        content = content.child(avatars(s, k, place, details));
    }
    let tabs = SegmentedControl::new(
        &[
            i18n::display("dialog.previous_instances.table_view"),
            i18n::display("dialog.previous_instances.chart_view"),
        ],
        Some(usize::from(details.timeline)),
    )
    .label(i18n::display("dialog.previous_instances.info"))
    .on_pick(move |s: &mut State, at, _tx| {
        if let Some(details) = (place.get_mut)(s) {
            details.timeline = at == 1;
        }
    })
    .build(k);
    let count = i18n::display("dialog.previous_instances.label.players_count")
        .replace("{count}", &details.players.len().to_string());
    content = content.child(
        row()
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
        None => table::players(k, place, details),
    };
    content.child(body.w_full().grow(1.0).min_h(0.0))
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

fn title(details: &Details) -> String {
    let visit = &details.visit;
    let parsed = parse_location(&visit.location);
    let mut parts = vec![details.world()];
    if !parsed.instance_name.is_empty() {
        parts.push(format!("#{}", parsed.instance_name));
    }
    let region = resolve_region(&parsed).to_uppercase();
    if !region.is_empty() {
        parts.push(region);
    }
    if !visit.group_name.is_empty() {
        parts.push(format!("({})", visit.group_name));
    }
    parts.join(" \u{b7} ")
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
    if !details.thumbnail.is_empty() {
        head = head.child(util::picture(s, k, &details.thumbnail, (64.0, 48.0), 6.0, &icons::GLOBE));
    }
    let world = parse_location(&visit.location).world_id;
    let name = details.world();
    let title = title(details);
    let mut heading =
        text(title.clone()).font(k.ty.ui_medium).color(k.c.text_base).grow(1.0).w(0.0).truncate();
    if !world.is_empty() {
        let open_as = name.clone();
        heading = heading
            .key("visit-world")
            .role("button")
            .label(title.clone())
            .help(title)
            .on_press_tx(move |s: &mut State, tx| {
                open(s, tx, place, Kind::World, &world, &open_as);
            });
    }
    head = head.child(heading);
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
        .label(more.clone())
        .help(more)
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
            Button::new(name)
                .variant(ButtonVariant::Neutral)
                .on_press_tx(move |s: &mut State, tx| open(s, tx, place, kind, &id, &title))
                .build(k)
                .key("visit-creator")
        }
        None => text("\u{2014}".to_owned()).font(k.ty.ui).color(k.c.text_muted),
    };
    row()
        .w_full()
        .gap(20.0)
        .items_center()
        .child(ui::stat(
            k,
            &util::stamp(visit.joined_ms(), "%Y-%m-%d %H:%M"),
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
        let name = if worn.name.is_empty() { worn.avatar_id.clone() } else { worn.name.clone() };
        let url = if worn.thumbnail_image_url.is_empty() {
            &worn.image_url
        } else {
            &worn.thumbnail_image_url
        };
        let help = format!(
            "{name} \u{b7} {} \u{2013} {}",
            util::stamp(worn.started_at_ms, "%H:%M"),
            util::stamp(worn.ended_at_ms, "%H:%M")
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
                .child(util::picture(s, k, url, (28.0, 28.0), 14.0, &icons::USER)),
        );
    }
    strip
}
