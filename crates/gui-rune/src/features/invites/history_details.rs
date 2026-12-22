//! One past instance: who was there, as a table or a timeline.

use rune::{col, el, row, spacer, text, El, ScrollSpec, SurfaceFit, Tx};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, SegmentedControl};

use crate::entitydialog::Kind;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::{self, icons};

use super::history::{self, Details, History};
use super::history_chart;
use super::history_model::{self as model, Player};

/// Closes the record and opens the profile in the dock.
pub(super) fn inspect(s: &mut State, tx: &mut Tx, kind: Kind, id: &str, name: &str) {
    s.features.invites.history = None;
    crate::shell::inspect(s, kind, id, name, tx);
}

/// A favourite's star or a friend's heart.
pub(super) fn mark(s: &State, k: &Kit, user_id: &str) -> El {
    let picture = if s.store.favorites.is_friend_favorite(user_id) {
        Some(&icons::STAR)
    } else {
        s.store.roster.friends.contains_key(user_id).then_some(&icons::HEART)
    };
    let slot = el().size(14.0, 14.0);
    match picture {
        Some(picture) => slot.child(rune::icon(picture, 13.0).color(k.c.icon_faint)),
        None => slot,
    }
}

pub(super) fn build(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    history: &History,
    details: &Details,
) -> El {
    let _ = layer;
    let visit = &details.visit;
    let parsed = parse_location(&visit.location);
    let world = if visit.world_name.is_empty() { parsed.world_id.clone() } else {
        visit.world_name.clone()
    };
    let mut summary = vec![world.clone()];
    if !parsed.instance_name.is_empty() {
        summary.push(format!("#{}", parsed.instance_name));
    }
    let region = crate::location::resolve_region(&parsed).to_uppercase();
    if !region.is_empty() {
        summary.push(region);
    }
    if !visit.group_name.is_empty() {
        summary.push(format!("({})", visit.group_name));
    }

    let copy_name = visit.world_name.clone();
    let location = visit.location.clone();
    let label = i18n::display("dialog.previous_instances.action.copy_world_name");
    let mut head = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            Button::new(i18n::display("common.actions.back"))
                .variant(ButtonVariant::Ghost)
                .icon(&icons::ARROW_LEFT)
                .on_press(|s: &mut State| {
                    if let Some(history) = s.features.invites.history.as_mut() {
                        history.details = None;
                    }
                })
                .build(k)
                .key("history-back"),
        )
        .child(
            text(summary.join(" \u{b7} "))
                .font(k.ty.ui_medium)
                .color(k.c.text_base)
                .grow(1.0)
                .w(0.0)
                .truncate(),
        );
    if !copy_name.is_empty() {
        head = head.child(
            IconButton::new(&icons::COPY)
                .label(label.clone())
                .help(label)
                .on_press_tx(move |s: &mut State, tx| {
                    tx.copy(copy_name.clone());
                    let value = i18n::display("dialog.world.info.name");
                    s.ui.toasts.success(i18n::display_with(
                        "dialog.world.dynamic.value_copied",
                        &[("value", &value)],
                    ));
                })
                .build(k)
                .key("history-copy-world"),
        );
    }
    if !location.is_empty() {
        head = head.child(
            Button::new(i18n::display("dialog.launch.header"))
                .variant(ButtonVariant::Neutral)
                .on_press_tx(move |s: &mut State, tx| super::launch(s, &location, tx))
                .build(k)
                .key("history-launch"),
        );
    }

    let creator = match model::owner(visit) {
        Some((group, id)) => {
            let name = history.owner_name(s, visit);
            let kind = if group { Kind::Group } else { Kind::User };
            let title = name.clone();
            Button::new(name)
                .variant(ButtonVariant::Ghost)
                .on_press_tx(move |s: &mut State, tx| inspect(s, tx, kind, &id, &title))
                .build(k)
                .key("history-creator-open")
        }
        None => text("\u{2014}".to_owned()).font(k.ty.ui).color(k.c.text_muted),
    };
    let facts = row()
        .w_full()
        .gap(24.0)
        .items_center()
        .child(ui::stat(
            k,
            &model::stamp(model::ms(&visit.created_at), "%Y-%m-%d %H:%M"),
            &i18n::display("table.previous_instances.date"),
        ))
        .child(ui::stat(k, &model::length(visit.time), &i18n::display("table.previous_instances.time")))
        .child(
            col()
                .gap(2.0)
                .child(creator)
                .child(
                    text(i18n::display("table.previous_instances.instance_creator"))
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                ),
        );

    let tabs = SegmentedControl::new(
        &[
            i18n::display("dialog.previous_instances.table_view"),
            i18n::display("dialog.previous_instances.chart_view"),
        ],
        Some(usize::from(details.timeline)),
    )
    .label(i18n::display("dialog.previous_instances.info"))
    .on_pick(|s: &mut State, at, _tx: &mut Tx| {
        if let Some(details) =
            s.features.invites.history.as_mut().and_then(|history| history.details.as_mut())
        {
            details.timeline = at == 1;
        }
    })
    .build(k);
    let count = i18n::display("dialog.previous_instances.label.players_count")
        .replace("{count}", &details.players.len().to_string());
    let bar = row()
        .w_full()
        .items_center()
        .child(tabs)
        .child(spacer())
        .child(text(count).font(k.ty.small).color(k.c.text_muted));

    let index = history.visits.iter().position(|it| it == visit);
    let waiting = ui::loading(k, &details.load, move |s: &mut State, _tx| {
        if let Some(index) = index {
            history::show_details(s, index);
        }
    });
    let body = match waiting {
        Some(waiting) => waiting,
        None if details.timeline => history_chart::build(s, k, history, details),
        None => players(s, k, history, details),
    };
    let mut content = col().w_full().gap(10.0).child(head).child(facts);
    if !details.avatars.is_empty() {
        content = content.child(avatars(s, k, details));
    }
    content.child(bar).child(col().w_full().h(320.0).child(body))
}

/// The avatars the user wore there, in order.
fn avatars(s: &State, k: &Kit, details: &Details) -> El {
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
        let face = match s.ui.images.get(&s.backend, url, 28.0) {
            Some(pixels) => el().size(28.0, 28.0).radius(14.0).pixels_fit(&pixels, SurfaceFit::Fill),
            None => el()
                .size(28.0, 28.0)
                .radius(14.0)
                .fill(k.c.surface_raised)
                .center()
                .child(rune::icon(&icons::USER, 14.0).color(k.c.icon_faint)),
        };
        let help = format!(
            "{name} \u{b7} {} \u{2013} {}",
            model::stamp(worn.started_at_ms, "%H:%M"),
            model::stamp(worn.ended_at_ms, "%H:%M")
        );
        let (id, title) = (worn.avatar_id.clone(), name.clone());
        strip = strip.child(
            el().key(format!("worn-{i}"))
                .role("button")
                .label(name)
                .help(help)
                .radius(14.0)
                .on_press_tx(move |s: &mut State, tx| inspect(s, tx, Kind::Avatar, &id, &title))
                .child(face),
        );
    }
    strip
}

fn players(s: &State, k: &Kit, history: &History, details: &Details) -> El {
    if details.players.is_empty() {
        return col().w_full().h_full().center().child(
            text(i18n::display(
                "dialog.previous_instances.empty.no_player_detail_rows_for_this_instance",
            ))
            .font(k.ty.ui)
            .color(k.c.text_muted),
        );
    }
    let start = model::ms(&details.visit.created_at);
    let cell = |value: String, width: f32| {
        text(value).font(k.ty.small).color(k.c.text_muted).w(width)
    };
    let head = row()
        .w_full()
        .px(8.0)
        .gap(8.0)
        .child(cell(i18n::display("table.previous_instances.display_name"), 0.0).grow(1.0))
        .child(cell(i18n::display("dialog.world.info.visits"), 56.0))
        .child(cell(i18n::display("table.previous_instances.joined"), 96.0))
        .child(cell(i18n::display("table.previous_instances.left"), 96.0))
        .child(cell(i18n::display("table.previous_instances.time"), 72.0));
    let mut body = col().w_full();
    for (i, player) in details.players.iter().enumerate() {
        body = body.child(player_row(s, k, history, player, i, start));
    }
    col().w_full().h_full().gap(4.0).child(head).child(
        col()
            .key("history-players")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(body),
    )
}

fn player_row(
    s: &State,
    k: &Kit,
    history: &History,
    player: &Player,
    at: usize,
    start: i64,
) -> El {
    let id = player.user_id.clone();
    let name = if (player.name.is_empty() || player.name == id) && !id.is_empty() {
        history.name(s, &id)
    } else {
        player.name.clone()
    };
    let name = if name.is_empty() { "-".to_owned() } else { name };
    let cell = |value: String, width: f32| {
        text(value).font(k.ty.small).color(k.c.text_muted).w(width)
    };
    let visits = if player.visits > 0 { player.visits.to_string() } else { "-".to_owned() };
    let marker = mark(s, k, &id);
    let title = name.clone();
    let mut line = row()
        .key(format!("player-{at}"))
        .role("button")
        .label(name.clone())
        .w_full()
        .h(30.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .child(
            row()
                .grow(1.0)
                .w(0.0)
                .gap(6.0)
                .items_center()
                .child(marker)
                .child(text(name).font(k.ty.ui).color(k.c.text_base).truncate()),
        )
        .child(cell(visits, 56.0))
        .child(cell(model::clock(player.joined_ms, start), 96.0))
        .child(cell(model::clock(player.left_ms, start), 96.0))
        .child(cell(model::length(player.time), 72.0));
    // Without an id there is nobody to open.
    if !id.is_empty() {
        line = line
            .on_press_tx(move |s: &mut State, tx| inspect(s, tx, Kind::User, &id, &title));
    }
    line
}
