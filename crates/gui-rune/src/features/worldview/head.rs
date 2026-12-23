//! The top of the panel: picture, name, author, what it is and how busy it is.

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{Dialog, Kit};

use super::model::{World, compact, duration};
use super::widgets::{caption, date_time, line, note, small, tag, meter};
use super::{actions, menu};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, world: &World, wide: bool) -> El {
    let facts = [
        names(s, k, world),
        tags(s, k, world),
        numbers(k, world),
        mine(s, k),
        platforms(s, k, world),
        menu::bar(s, k, layer, world),
    ];
    let mut head = col().key("world-head").w_full().gap(8.0);
    head = if wide {
        // The full page has room for them beside the picture.
        let beside = col().grow(1.0).min_w(280.0).gap(8.0).children(facts);
        let top = row().w_full().flex_wrap().items_start().gap(16.0);
        let top = top.child(picture(s, k, world, wide)).child(beside);
        // And a very wide one for the description beside those.
        if crate::shell::detail_width(s) >= 1300.0 {
            return head.child(top.child(col().grow(1.5).min_w(280.0).child(description(s, k, world))));
        }
        head.child(top)
    } else {
        head.child(picture(s, k, world, wide)).children(facts)
    };
    head.child(description(s, k, world))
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
        .wrap()
        .w_full()
        .key("world-name")
        .role("button")
        .label(world.name.clone())
        .help(i18n::display("common.actions.copy"))
        .on_press_tx(move |s: &mut State, tx| actions::copy(s, tx, &name, "common.actions.copied"));
    let (author, author_name) = (world.author_id.clone(), world.author_name.clone());
    let mut block = col().w_full().gap(2.0).items_start().child(title);
    // Its padding would set the name in from the title above.
    let author_button = small(k, "world-author", world.author_name.clone(), move |s, tx| {
        crate::shell::inspect(s, Kind::User, &author, &author_name, tx);
    });
    block = block.child(author_button.ml(-10.0));
    if let Some(memo) = Some(&s.features.worldview.personal.memo_saved).filter(|memo| !memo.is_empty()) {
        block = block.child(note(k, memo));
    }
    block
}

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
    labels.extend(world.warnings().into_iter().map(|(_, label)| label));
    labels.extend(world.restrictions().into_iter().map(|(_, label)| label));
    row().key("world-tags").w_full().flex_wrap().gap(4.0).children(labels.iter().map(|label| tag(k, label)))
}

fn numbers(k: &Kit, world: &World) -> El {
    let players = format!(
        "{}: {}",
        i18n::display("dialog.world.info.players"),
        compact(world.occupants)
    );
    let split = format!(
        "{} · {}",
        i18n::display_with("dialog.world.instances.public_count", &[("count", &compact(world.public_occupants))]),
        i18n::display_with("dialog.world.instances.private_count", &[("count", &compact(world.private_occupants))]),
    );
    let mut favorites = format!("{}: {}", i18n::display("dialog.world.info.favorites"), compact(world.favorites));
    if world.visits > 0 && world.favorites > 0 {
        let rate = format!("{:.1}%", world.favorites as f64 / world.visits as f64 * 100.0);
        favorites = format!("{favorites} ({rate})");
    }
    let visits = format!("{}: {}", i18n::display("dialog.world.info.visits"), compact(world.visits));
    let capacity = i18n::display_with(
        "dialog.world.info.capacity_value",
        &[("recommended", &world.recommended_capacity.to_string()), ("max", &world.capacity.to_string())],
    );
    let mut numbers = col()

        .key("world-numbers")
        .w_full()
        .gap(2.0)
        .child(line(k, &players))
        .child(note(k, &split))
        .child(note(k, &format!("{favorites} · {visits}")))
        .child(note(k, &format!("{}: {capacity}", i18n::display("dialog.world.info.capacity"))));
    if world.heat > 0 || world.popularity > 0 {
        numbers = numbers
            .child(meter(k, &i18n::display("dialog.world.info.heat"), world.heat))
            .child(meter(k, &i18n::display("dialog.world.info.popularity"), world.popularity));
    }
    numbers
}


/// How often I came, and for how long.
fn mine(s: &State, k: &Kit) -> El {
    let visits = &s.features.worldview.personal.visits;
    let spent: i64 = visits.iter().map(|visit| visit.time).sum();
    let mut block = col().key("world-mine").w_full().gap(2.0);
    if visits.is_empty() {
        return block.child(caption(k, &i18n::t("ui.worldview.never_visited", "No visits recorded here")));
    }
    block = block.child(line(
        k,
        &format!(
            "{}: {} · {}: {}",
            i18n::display("dialog.world.info.visit_count"),
            visits.len(),
            i18n::display("dialog.world.info.time_spent"),
            duration(spent)
        ),
    ));
    block.child(note(
        k,
        &format!("{}: {}", i18n::display("dialog.world.info.last_visited"), date_time(&visits[0].created_at)),
    ))
}

fn platforms(s: &State, k: &Kit, world: &World) -> El {
    let sizes = &s.features.worldview.personal.sizes;
    let labels = world.platforms().into_iter().map(|platform| match sizes.get(platform.label()) {
        Some(size) => format!("{} · {size}", platform.label()),
        None => platform.label().to_owned(),
    });
    row().key("world-platforms").w_full().flex_wrap().gap(4.0).children(labels.map(|label| tag(k, &label)))
}

fn description(s: &State, k: &Kit, world: &World) -> El {
    let mut block = col().key("world-description").w_full().gap(4.0).items_start();
    if world.description.is_empty() {
        return block;
    }
    let key = format!("world-description-{}", world.id);
    let translated = crate::features::translate::translation(s, &key).map(str::to_owned);
    let open = s.features.worldview.description_open;
    let shown = crate::ui::tidy(translated.as_deref().unwrap_or(&world.description));
    let long = shown.chars().count() > 240 || shown.lines().count() > 6;
    let mut body = text(shown).font(k.ty.ui).color(k.c.text_muted).wrap().w_full();
    if long && !open {
        body = body.max_lines(6);
    }
    block = block.child(body);
    block = block.children(crate::features::translate::translation_status(s, k, &key));
    let mut buttons = row().gap(4.0).flex_wrap();
    if long {
        let label = if open {
            i18n::display("dialog.group.posts.collapse")
        } else {
            i18n::display("dialog.group.posts.expand")
        };
        buttons = buttons.child(small(k, "world-description-more", label, |s, _| {
            s.features.worldview.description_open = !s.features.worldview.description_open;
        }));
    }
    let label = i18n::display(if translated.is_some() {
        "dialog.world.info.show_original_description"
    } else {
        "dialog.world.info.translate_description"
    });
    let source = world.description.clone();
    buttons = buttons.child(small(k, "world-translate", label, move |s, tx| {
        crate::features::translate::translate(s, key.clone(), source.clone(), tx);
    }));
    block.child(buttons.ml(-10.0))
}
