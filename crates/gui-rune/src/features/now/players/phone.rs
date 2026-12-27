//! The players as two-line rows, where there is no room for the table.

use std::rc::Rc;

use rune::{El, col, el, icon, row, spacer, text};
use rune_kit::Kit;

use super::model::{Row, elapsed};
use super::{circles, colour, groups, mutual, table};
use crate::i18n::display;
use crate::state::State;
use crate::ui::{self, icons};

const HEIGHT: f32 = 54.0;

pub fn list(k: &Kit, rows: Rc<Vec<Row>>, now_ms: i64) -> El {
    let (count, ids, kit) = (rows.len(), rows.clone(), k.clone());
    ui::rows(
        "players-list",
        count,
        HEIGHT,
        move |_: &State, at| ids[at].key.clone().into(),
        move |s: &State, at| line(s, &kit, &rows[at], now_ms),
    )
}

fn line(s: &State, k: &Kit, player: &Row, now_ms: i64) -> El {
    let quiet = |words: String| text(words).font(k.ty.small).color(k.c.text_muted);
    let colours = &s.features.now.players.colours;
    let name = if colours.random && !player.user_id.is_empty() {
        ui::contrast::on_page(colour::name_colour(&player.user_id, s.dark, &colours.style), k)
    } else {
        k.c.text_base
    };
    let head = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(text(player.name.clone()).font(k.ty.ui_medium).color(name).truncate().shrink().min_w(0.0))
        .children(marks(k, player).into_iter().map(|(glyph, color)| icon(glyph, 13.0).color(color)))
        .child(spacer())
        .children((player.joined_ms > 0).then(|| quiet(elapsed(player.timer_ms(now_ms)))));

    let status = (!player.status.is_empty()).then(|| {
        el().size(8.0, 8.0).radius(4.0).fill(ui::status_color(&player.status))
    });
    let about = row()
        .w_full()
        .h(18.0)
        .gap(6.0)
        .items_center()
        .children(status)
        .child(quiet(about(s, player)).truncate().shrink().min_w(0.0))
        .child(spacer())
        .children(mutuals(s, k, player))
        .children(
            (!player.languages.is_empty())
                .then(|| ui::language_flags(k, player.languages.iter().map(|(code, _)| code))),
        );

    let tint = if player.blocked {
        Some(k.c.danger.icon.alpha(0.12))
    } else {
        player.muted.then(|| k.c.text_muted.alpha(0.12))
    };
    let (id, shown) = (player.user_id.clone(), player.name.clone());
    let out = table::with_menu(row(), &id, &shown)
        .role("button")
        .label(player.name.clone())
        .w_full()
        .h(HEIGHT)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| table::open(s, &id, &shown, tx))
        .child(table::picture(s, k, &player.image, 34.0))
        .child(col().grow(1.0).w(0.0).gap(1.0).child(head).child(about));
    match tint {
        Some(tint) => out.fill(tint),
        None => out,
    }
}

/// What someone is to me.
fn marks(k: &Kit, player: &Row) -> Vec<(&'static rune::Icon, rune::Color)> {
    let mut out = Vec::new();
    if player.blocked {
        out.push((&icons::BAN, k.c.danger.icon));
    }
    if player.muted {
        out.push((&icons::VOLUME_X, k.c.warning.fg));
    }
    out.extend(ui::Affinity::new(player.favorite, player.friend).map(|it| it.look(k)));
    if player.age_verified {
        out.push((&icons::BADGE_CHECK, k.c.icon_muted));
    }
    out
}

/// Their own words first, else their rank; then what they play on.
fn about(s: &State, player: &Row) -> String {
    let class = player.trust_class.trim_start_matches("x-tag-");
    let rank = crate::trust::trust_color(class).map(|entry| display(entry.label_key)).unwrap_or_default();
    let roles = if groups::active(s) { groups::of(s, &player.user_id) } else { None };
    let first = match roles {
        Some((names, _)) if !names.is_empty() => names.join(", "),
        _ if player.status_text.is_empty() => rank,
        _ => player.status_text.clone(),
    };
    [first, player.platform_label()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// How many of my friends they know, while that is being looked at.
fn mutuals(s: &State, k: &Kit, player: &Row) -> Option<El> {
    if !s.features.now.players.scan.shown || player.user_id.is_empty() || player.is_me {
        return None;
    }
    let mutual::Cell::Ready(count, _) = mutual::cell(s, &player.user_id) else { return None };
    if count == 0 {
        return None;
    }
    let dot = mutual::circle(s, &player.user_id)
        .map(|circle| el().size(8.0, 8.0).radius(4.0).fill(circles::colour(circle, s.dark)));
    Some(
        row()
            .gap(4.0)
            .items_center()
            .children(dot)
            .child(icon(&icons::USERS_ROUND, 12.0).color(k.c.icon_muted))
            .child(text(count.to_string()).font(k.ty.small).color(k.c.text_muted)),
    )
}
