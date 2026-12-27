//! One visit of the journey.

use rune::{col, el, row, text, El, SurfaceFit, Tx};
use rune_kit::Kit;
use vrcx_0_contracts::activity_page::ActivityJourneyVisit;

use super::journey_load::{self, Photos};
use super::journey_people::{friend, inspect, others, stranger};
use super::journey_model::{self, VisitView};
use super::model::{clock, duration, local_day, short_date, Density};
use super::parts;
use crate::entitydialog::Kind;
use crate::features::media::{self, Open};
use crate::features::worlds::{self, Link};
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::icons;

struct Style {
    /// World picture and thumbnail widths.
    world: f32,
    photo: f32,
}

fn style(density: Density) -> Style {
    match density {
        Density::Standard => Style { world: if crate::ui::phone() { 96.0 } else { 128.0 }, photo: 112.0 },
        Density::Compact => Style { world: 108.0, photo: 92.0 },
        Density::Dense => Style { world: 76.0, photo: 72.0 },
    }
}

fn world_of<'a>(s: &'a State, visit: &'a ActivityJourneyVisit) -> (String, &'a str) {
    let known = s.features.activity.worlds.get(&visit.world_id);
    let name = if !visit.world_name.is_empty() {
        visit.world_name.clone()
    } else {
        known.map_or_else(|| visit.world_id.clone(), |w| w.name.clone())
    };
    let image = if visit.world_image_url.is_empty() {
        known.map_or("", |w| w.image_url.as_str())
    } else {
        visit.world_image_url.as_str()
    };
    (name, image)
}

/// The kind of instance and the group it belongs to.
pub(super) fn access(s: &State, location: &str) -> String {
    let parsed = parse_location(location);
    let mut words = crate::accesstype::AccessType::parse(&parsed.access_type_name)
        .map_or_else(|| parsed.access_type_name.clone(), |kind| kind.label().to_owned());
    let group = parsed
        .group_id
        .and_then(|id| s.features.now.info.groups.get(&id)?.as_ref())
        .filter(|group| !group.name.is_empty());
    if let Some(group) = group {
        words = format!("{words} ({})", group.name);
    }
    words
}

fn photos(k: &Kit, style: &Style, found: &Photos, limit: usize, key: &str) -> El {
    let (width, height) = (style.photo, (style.photo * 9.0 / 16.0).round());
    let shown = found.shots.iter().take(limit);
    let count = shown.len();
    let mut strip = row().w_full().gap(6.0).flex_wrap().children(shown.map(|shot| {
        let frame = el()
            .key(format!("activity-shot-{}", shot.path))
            .size(width, height)
            .radius(6.0)
            .clip_rounded(6.0)
            .fill(k.c.surface_raised)
            .role("button")
            .label(shot.name.clone())
            .help(shot.name.clone());
        let frame = match shot.image.as_ref().filter(|i| i.is_ready() && i.error().is_none()) {
            Some(image) => frame
                .child(el().size(width, height).pixels_fit(image.pixels(), SurfaceFit::Fill)),
            None => frame
                .center()
                .child(rune::icon(&icons::IMAGE, 14.0).color(k.c.icon_faint)),
        };
        let shot = shot.clone();
        frame.on_press(move |s: &mut State| {
            journey_load::preview(s, shot.clone());
        })
    }));
    let hidden = found.total - count as i64;
    if hidden > 0 {
        let words = i18n::display("view.activity.journey.open_in_screenshots");
        let first = found.shots.first().map_or_else(String::new, |shot| shot.path.clone());
        strip = strip.child(
            el().key(format!("activity-more-shots-{key}"))
                .size(44.0, height)
                .radius(6.0)
                .center()
                .fill(k.c.surface_raised)
                .hover_fill(k.c.hover)
                .role("button")
                .label(words.clone())
                .help(words)
                .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                    media::open_screenshots(s, Open::Path(first.clone()), tx);
                })
                .child(text(format!("+{hidden}")).font(k.ty.small).color(k.c.text_muted)),
        );
    }
    strip
}

/// The time column: when it began, dated if it began the day before.
fn when(visit: &ActivityJourneyVisit, day: &str) -> String {
    let began = local_day(visit.start_ms);
    let at = clock(visit.start_ms);
    if began == day {
        at
    } else {
        format!("{} {at}", short_date(&began))
    }
}

fn brief(
    s: &State,
    k: &Kit,
    visit: &ActivityJourneyVisit,
    view: &VisitView<'_>,
    day: &str,
    key: &str,
) -> El {
    let (name, _) = world_of(s, visit);
    let line = row()
        .key(format!("activity-brief-{key}"))
        .w_full()
        .gap(12.0)
        .items_center()
        .child(text(when(visit, day)).font(k.ty.small).color(k.c.text_faint).w(64.0))
        .child(el().size(5.0, 5.0).radius(2.5).fill(k.c.border_strong));
    let world = inspect(
        row()
            .key(format!("activity-brief-world-{key}"))
            .hover_fill(k.c.hover)
            .child(text(name.clone()).font(k.ty.small).color(k.c.text_muted).truncate().max_w(220.0)),
        Kind::World,
        &visit.world_id,
        &name,
    );
    line.child(world)
        .children(crate::ui::location_flag(k, &visit.location))
        .child(text(access(s, &visit.location)).font(k.ty.small).color(k.c.text_faint))
        .child(text(duration(view.duration_ms)).font(k.ty.small).color(k.c.text_faint))
}

pub fn entry(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    visit: &ActivityJourneyVisit,
    day: &str,
) -> El {
    let slice = &s.features.activity;
    let key = journey_model::visit_key(visit);
    let found = slice.journey.photos.get(&key);
    let home = s
        .store
        .session
        .as_ref()
        .and_then(|session| session.user.get("homeLocation"));
    let view = journey_model::view(
        visit,
        |id| s.store.favorites.is_friend_favorite(id),
        found.map_or(0, |p| p.total),
        &crate::activity::home_world_id(home),
        slice.prefs.density,
    );
    if view.brief {
        return brief(s, k, visit, &view, day, &key);
    }
    let style = style(slice.prefs.density);
    let (name, image) = world_of(s, visit);
    // A phone has no column to spare for the time: it stands with the name, and the
    // people and pictures take the whole line below.
    let phone = crate::ui::phone();
    let (began, stayed) = (when(visit, day), duration(view.duration_ms));
    let mut picture = Some(inspect(
        el().key(format!("activity-visit-picture-{key}")).child(parts::picture(
            s,
            k,
            image,
            style.world,
            (style.world * 0.75).round(),
            8.0,
            &icons::GLOBE,
        )),
        Kind::World,
        &visit.world_id,
        &name,
    ));
    // The name leads to this stay on the Visited page.
    let link = Link::Visit {
        user_id: String::new(),
        name: String::new(),
        location: visit.location.clone(),
        left_at_ms: visit.end_ms,
    };
    let title = row()
        .key(format!("activity-visit-title-{key}"))
        .role("button")
        .label(name.clone())
        .help(i18n::t("ui.activity.open_visited", "Open the Visited page"))
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx: &mut Tx| {
            worlds::show_visit(s, link.clone(), tx);
        })
        .child(text(name.clone()).font(k.ty.body_medium).color(k.c.text_base))
        .children(crate::ui::location_flag(k, &visit.location))
        .child(text(access(s, &visit.location)).font(k.ty.small).color(k.c.text_muted));
    let mut body = if phone {
        let times = text(format!("{began} \u{b7} {stayed}")).font(k.ty.small).color(k.c.text_muted);
        let about = col().grow(1.0).w(0.0).gap(2.0).items_start().child(title).child(times);
        let head = row().w_full().gap(10.0).items_center().children(picture.take()).child(about);
        col().w_full().gap(8.0).items_start().child(head)
    } else {
        col().grow(1.0).w(0.0).gap(6.0).items_start().child(title)
    };
    if !view.close.is_empty() {
        body = body.child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                .children(view.close.iter().map(|p| friend(s, k, slice.prefs.density, p, &key))),
        );
    }
    if view.people == 0 {
        body = body.child(parts::caption(k, i18n::display("view.activity.journey.alone")));
    } else if !view.strangers.is_empty() || !view.others.is_empty() {
        let mut line = row()
            .w_full()
            .gap(10.0)
            .flex_wrap()
            .items_center()
            .children(view.strangers.iter().map(|p| stranger(k, p, &key)));
        if !view.others.is_empty() {
            line = line.child(others(s, k, layer, &view.others, &key));
        }
        body = body.child(line);
    }
    if let Some(found) = found.filter(|p| p.total > 0) {
        body = body
            .child(parts::caption(k, i18n::display("view.activity.journey.screenshots")))
            .child(photos(k, &style, found, slice.prefs.density.limits().1, &key));
    }
    row()
        .key(format!("activity-visit-{key}"))
        .w_full()
        .py(match slice.prefs.density {
            Density::Standard => 10.0,
            Density::Compact => 6.0,
            Density::Dense => 3.0,
        })
        .gap(12.0)
        .items_start()
        .children((!phone).then(|| {
            col()
                .w(64.0)
                .child(text(began).font(k.ty.ui_medium).color(k.c.text_base))
                .child(text(stayed).font(k.ty.small).color(k.c.text_muted))
        }))
        .children(picture)
        .child(body)
}
