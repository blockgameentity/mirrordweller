//! The top of the panel: picture, name, author, what it is and how busy it is.

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{Dialog, Kit};

use super::model::{World, compact};
use super::widgets::{caption, date_time, note};
use super::{actions, menu};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::detail::figures;
use crate::ui::divider;

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, world: &World, wide: bool) -> El {
    let facts = [names(s, k, world), tags(s, k, world), menu::bar(s, k, layer, world)];
    let figures = [divider(k), numbers(k, world), mine(s, k)];
    let words = description(s, k, world);
    let mut head = col().key("world-head").w_full().gap(10.0);
    head = if wide {
        // The full page has room for them beside the picture.
        let beside = col().grow(1.0).min_w(280.0).gap(10.0).children(facts).children(figures);
        let top = row().w_full().flex_wrap().items_start().gap(16.0);
        let top = top.child(picture(s, k, world, wide)).child(beside);
        // And a very wide one for the description beside those.
        if crate::shell::detail_width(s) >= 1300.0 {
            return head.child(top.child(col().grow(1.5).min_w(280.0).children(words)));
        }
        head.child(top)
    } else {
        head.child(picture(s, k, world, wide)).children(facts).children(figures)
    };
    head.children(words)
}

fn picture(s: &State, k: &Kit, world: &World, wide: bool) -> El {
    let height = if wide { 270.0 } else { 150.0 };
    let base = el().key("world-picture");
    // The full page keeps the 4:3 that uploads are cropped to.
    let base = if wide { base.w(360.0) } else { base.w_full() };
    let base = base.h(height).clip_rounded(10.0).fill(k.c.surface_raised);
    let url = if world.thumbnail_url.is_empty() { &world.image_url } else { &world.thumbnail_url };
    match s.ui.images.get(&s.backend, url, 512.0) {
        Some(pixels) => base
            .role("button")
            .label(world.name.clone())
            .on_press(|s: &mut State| s.features.worldview.preview = true)
            .child(el().w_full().h(height).pixels_fit(&pixels, SurfaceFit::Fill)),
        None => base,
    }
}

/// The picture at its full size.
pub fn preview(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let wv = &s.features.worldview;
    let Some(world) = wv.world.as_ref().filter(|_| wv.preview) else {
        return;
    };
    let url = if world.image_url.is_empty() { &world.thumbnail_url } else { &world.image_url };
    let picture = match s.ui.images.get(&s.backend, url, 1024.0) {
        Some(pixels) => el().w_full().h(420.0).pixels_fit(&pixels, SurfaceFit::Fit),
        None => el().w_full().h(420.0).center().child(rune_kit::Spinner::new().build(k)),
    };
    Dialog::new("world-preview", world.name.clone())
        .open(true)
        .width(720.0)
        .fit()
        .child(el().w_full().px(16.0).pb(16.0).child(picture))
        .on_close(|s: &mut State| s.features.worldview.preview = false)
        .build(k, layer);
}

fn names(s: &State, k: &Kit, world: &World) -> El {
    let name = world.name.clone();
    let title = text(world.name.clone())
        .font(k.ty.body_medium)
        .color(k.c.text_base)
        .wrap_anywhere()
        .w_full()
        .key("world-name")
        .role("button")
        .label(world.name.clone())
        .help(i18n::display("common.actions.copy"))
        .on_press_tx(move |s: &mut State, tx| actions::copy(s, tx, &name, "common.actions.copied"));
    let (author, author_name) = (world.author_id.clone(), world.author_name.clone());
    let mut block = col().w_full().gap(2.0).items_start().child(title);
    let author_button = crate::ui::text_link(k, "world-author", &world.author_name, move |s, tx| {
        crate::shell::inspect(s, Kind::User, &author, &author_name, tx);
    });
    block = block.child(author_button);
    if let Some(memo) = Some(&s.features.worldview.personal.memo_saved).filter(|memo| !memo.is_empty()) {
        block = block.child(note(k, memo));
    }
    block
}

/// What it is, in one line of words: its state, its platforms and its warnings.
fn tags(s: &State, k: &Kit, world: &World) -> El {
    let mut labels = Vec::new();
    if actions::is_home(s) {
        labels.push(i18n::t("ui.worldview.home", "Home world"));
    }
    labels.push(match world.release_status.as_str() {
        _ if world.is_labs() => i18n::display("dialog.world.tags.labs"),
        "private" => i18n::display("dialog.world.tags.private"),
        "public" => i18n::display("dialog.world.tags.public"),
        other => other.to_owned(),
    });
    let sizes = &s.features.worldview.personal.sizes;
    labels.extend(world.platforms().into_iter().map(|platform| match sizes.get(platform.label()) {
        Some(size) => format!("{} · {size}", platform.label()),
        None => platform.label().to_owned(),
    }));
    labels.extend(world.warnings().into_iter().map(|(_, label)| label));
    labels.extend(world.restrictions().into_iter().map(|(_, label)| label));
    col().key("world-tags").w_full().children(crate::ui::tags(k, &labels))
}

/// How busy and how liked it is. The Info tab tells the rest.
fn numbers(k: &Kit, world: &World) -> El {
    let split = format!(
        "{} · {}",
        i18n::display_with("dialog.world.instances.public_count", &[("count", &compact(world.public_occupants))]),
        i18n::display_with("dialog.world.instances.private_count", &[("count", &compact(world.private_occupants))]),
    );
    let rate = if world.visits > 0 && world.favorites > 0 {
        format!("{}%", i18n::decimal(world.favorites as f64 / world.visits as f64 * 100.0, 1))
    } else {
        String::new()
    };
    let room = i18n::display_with(
        "dialog.world.info.capacity_value",
        &[("recommended", &world.recommended_capacity.to_string()), ("max", &world.capacity.to_string())],
    );
    let label = |name: &str| i18n::display(&format!("dialog.world.info.{name}"));
    figures(
        k,
        "world-numbers",
        &[
            (compact(world.occupants), label("players"), split),
            (compact(world.favorites), label("favorites"), rate),
            (compact(world.visits), label("visits"), String::new()),
            (world.capacity.to_string(), label("capacity"), room),
        ],
    )
}

/// How often I came, for how long and when last.
fn mine(s: &State, k: &Kit) -> El {
    let visits = &s.features.worldview.personal.visits;
    let Some(last) = visits.first() else {
        return caption(k, &i18n::t("ui.worldview.never_visited", "No visits recorded here")).key("world-mine");
    };
    let spent: i64 = visits.iter().map(|visit| visit.time).sum();
    let label = |name: &str| i18n::display(&format!("dialog.world.info.{name}"));
    // Where the line wraps, a fact's value stays whole.
    let whole = |value: String| value.replace(' ', "\u{a0}");
    let words = format!(
        "{}: {} · {}: {} · {}: {}",
        label("visit_count"),
        i18n::number(visits.len()),
        label("time_spent"),
        whole(i18n::duration::text(spent)),
        label("last_visited"),
        whole(date_time(&last.created_at))
    );
    note(k, &words).key("world-mine")
}

fn description(s: &State, k: &Kit, world: &World) -> Option<El> {
    if !world.says_more() {
        return None;
    }
    let key = format!("world-description-{}", world.id);
    let translated = crate::features::translate::translation(s, &key).map(str::to_owned);
    let shown = crate::ui::tidy(translated.as_deref().unwrap_or(&world.description));
    let words = text(shown).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere();
    let words = crate::features::translate::translatable(s, k, "world-translate", &key, &world.description, words);
    let status = crate::features::translate::translation_status(s, k, &key);
    Some(col().key("world-description").w_full().gap(4.0).child(words).children(status))
}
