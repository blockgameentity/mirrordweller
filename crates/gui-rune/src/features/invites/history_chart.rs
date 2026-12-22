//! Who was there when: one lane per person across the time of the visit.

use rune::{col, el, row, text, Color, El, ScrollSpec};
use rune_kit::Kit;

use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::kit::rgb;

use super::history::{Details, History};
use super::history_details::{inspect, mark};
use super::history_model::{self as model, Stay};

const NAME: f32 = 170.0;
const TRACK: f32 = 520.0;

/// One colour for each avatar, so a change and a return are both visible.
fn avatar_color(at: usize) -> Color {
    const COLORS: [u32; 6] = [0x7c_9c_f5, 0xf0_a8_68, 0x6c_c4_a4, 0xe8_8a_a8, 0xa7_8b_fa, 0xd4_c2_5a];
    rgb(COLORS[at % COLORS.len()])
}

/// Where `from..to` falls on a track `TRACK` wide that shows `start..end`.
pub(super) fn span(from: i64, to: i64, start: i64, end: i64) -> (f32, f32) {
    let whole = (end - start).max(1) as f32;
    let left = ((from - start).max(0) as f32 / whole * TRACK).min(TRACK);
    let width = ((to - from).max(0) as f32 / whole * TRACK).clamp(2.0, (TRACK - left).max(2.0));
    (left, width)
}

fn bar(left: f32, width: f32, color: Color) -> El {
    el().pin(Some(3.0), None, None, Some(left)).size(width, 12.0).radius(3.0).fill(color)
}

pub(super) fn build(s: &State, k: &Kit, history: &History, details: &Details) -> El {
    let me = s.store.me();
    let stays = model::stays(&details.rows, model::window(&details.visit), me);
    let (Some(start), Some(end)) =
        (stays.iter().map(|x| x.from_ms).min(), stays.iter().map(|x| x.to_ms).max())
    else {
        return col().w_full().h_full().center().child(
            text(i18n::display(
                "dialog.previous_instances.empty.no_player_detail_rows_for_this_instance",
            ))
            .font(k.ty.ui)
            .color(k.c.text_muted),
        );
    };
    let axis = row()
        .w_full()
        .gap(8.0)
        .child(el().w(NAME))
        .child(
            row()
                .w(TRACK)
                .child(
                    text(model::clock(start, start))
                        .font(k.ty.small)
                        .color(k.c.text_faint)
                        .grow(1.0),
                )
                .child(text(model::clock(end, start)).font(k.ty.small).color(k.c.text_faint)),
        );
    let mut body = col().w_full();
    if !details.avatars.is_empty() {
        let mut track = el().w(TRACK).h(18.0);
        let mut seen: Vec<&str> = Vec::new();
        for worn in &details.avatars {
            if worn.ended_at_ms <= start || worn.started_at_ms >= end {
                continue;
            }
            let at = seen.iter().position(|id| *id == worn.avatar_id).unwrap_or_else(|| {
                seen.push(&worn.avatar_id);
                seen.len() - 1
            });
            let (left, width) =
                span(worn.started_at_ms.max(start), worn.ended_at_ms.min(end), start, end);
            let name =
                if worn.name.is_empty() { worn.avatar_id.clone() } else { worn.name.clone() };
            track = track.child(
                bar(left, width, avatar_color(at))
                    .key(format!("lane-avatar-{left}"))
                    .label(name.clone())
                    .help(name),
            );
        }
        body = body.child(
            row()
                .w_full()
                .h(18.0)
                .gap(8.0)
                .child(
                    text(i18n::display("table.previous_instances.avatars"))
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .w(NAME),
                )
                .child(track),
        );
    }
    for (at, stays) in model::lanes(stays).into_iter().enumerate() {
        body = body.child(lane(s, k, history, at, &stays, start, end));
    }
    col().w_full().h_full().gap(4.0).child(axis).child(
        col()
            .key("history-timeline")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(body),
    )
}

fn lane(
    s: &State,
    k: &Kit,
    history: &History,
    at: usize,
    stays: &[Stay],
    start: i64,
    end: i64,
) -> El {
    let id = stays[0].user_id.clone();
    let name = if stays[0].name.is_empty() || stays[0].name == id {
        history.name(s, &id)
    } else {
        stays[0].name.clone()
    };
    let color = if id == s.store.me() { k.c.text_base } else { k.c.icon_faint };
    let mut track = el().w(TRACK).h(18.0);
    for (i, stay) in stays.iter().enumerate() {
        let (left, width) = span(stay.from_ms, stay.to_ms, start, end);
        let help = format!(
            "{name}\n{} \u{2013} {}\n{}",
            model::stamp(stay.from_ms, "%H:%M:%S"),
            model::stamp(stay.to_ms, "%H:%M:%S"),
            model::length(stay.to_ms - stay.from_ms)
        );
        track = track.child(
            bar(left, width, color).key(format!("stay-{at}-{i}")).label(help.clone()).help(help),
        );
    }
    let title = name.clone();
    let open = id.clone();
    row()
        .w_full()
        .h(18.0)
        .gap(8.0)
        .items_center()
        .child(
            row()
                .key(format!("lane-{at}"))
                .role("button")
                .label(name.clone())
                .w(NAME)
                
                .gap(4.0)
                .items_center()
                .on_press_tx(move |s: &mut State, tx| inspect(s, tx, Kind::User, &open, &title))
                .child(mark(s, k, &id))
                .child(text(name).font(k.ty.small).color(k.c.text_base).truncate()),
        )
        .child(track)
}
