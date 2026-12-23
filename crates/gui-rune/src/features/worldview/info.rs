//! The Info tab: my note and history, then the world's figures and dates.

use rune::{El, TextEdit, col, row, text};
use rune_kit::{Kit, TextArea};

use super::model::{World, compact, duration};
use super::widgets::{caption, date, date_time, fact, note, small, tag, meter};
use super::{Tab, actions};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::flow;

fn memo_box(s: &mut State) -> &mut TextEdit {
    &mut s.features.worldview.personal.memo
}

fn section(k: &Kit, name: &str) -> El {
    col()
        .key(format!("world-info-{name}"))
        .w_full()
        .gap(4.0)
        .child(caption(k, &i18n::display(&format!("dialog.world.info.sections.{name}"))))
}

fn label(key: &str) -> String {
    i18n::display(&format!("dialog.world.info.{key}"))
}

pub fn view(s: &State, k: &Kit, world: &World) -> El {
    let blocks = vec![
        (8.0, personal(s, k)),
        (6.0, stats(k, world)),
        (6.0, release(k, world)),
        (3.0, technical(s, k, world)),
        (4.0, tags(s, k, world)),
    ];
    let page = col().key("world-info").w_full().gap(16.0);
    match crate::shell::detail_width(s) {
        width if width > 0.0 => {
            let blocks = blocks.into_iter().map(|(tall, block)| (tall, block.pb(16.0))).collect();
            page.child(flow::columns(width - 40.0, 380.0, blocks))
        }
        _ => page.children(blocks.into_iter().map(|(_, block)| block)),
    }
}

fn personal(s: &State, k: &Kit) -> El {
    let personal = &s.features.worldview.personal;
    let mut block = section(k, "personal").child(
        TextArea::new(&personal.memo)
            .label(label("memo"))
            .placeholder(label("memo_placeholder"))
            .rows(2)
            .on_edit(memo_box)
            .build(k)
            .key("world-memo")
            .w_full(),
    );
    if personal.memo.text.trim() != personal.memo_saved {
        block = block.child(small(k, "world-memo-save", i18n::display("common.actions.save"), |s, _| {
            actions::save_memo(s);
        }));
    }
    let spent: i64 = personal.visits.iter().map(|visit| visit.time).sum();
    let last = personal.visits.first().map_or_else(|| "—".into(), |visit| date_time(&visit.created_at));
    block = block
        .child(fact(k, &label("last_visited"), &last))
        .child(fact(k, &label("visit_count"), &personal.visits.len().to_string()))
        .child(fact(k, &label("time_spent"), &duration(spent)))
        .child(row().ml(-10.0).child(small(k, "world-to-visits", i18n::display("dialog.previous_instances.header"), |s, _| {
            s.features.worldview.tab = Tab::Visits;
        })))
        .child(fact(k, &label("friends_visited"), &personal.friend_count.to_string()));
    if !personal.friends_last.is_empty() {
        block = block.child(fact(k, &label("friends_last_visited"), &date_time(&personal.friends_last)));
    }
    let mut friends = row().flex_wrap().gap(4.0).items_center().ml(-10.0);
    for friend in personal.friends.iter().take(6) {
        let (id, name) = (friend.id.clone(), friend.name.clone());
        friends = friends.child(small(k, format!("visitor-{id}"), name.clone(), move |s, tx| {
            crate::shell::inspect(s, Kind::User, &id, &name, tx);
        }));
    }
    let more = personal.friend_count - personal.friends.len().min(6) as i64;
    if more > 0 && !personal.friends.is_empty() {
        friends = friends.child(text(format!("+{more}")).font(k.ty.small).color(k.c.text_muted));
    }
    block.child(friends)
}

fn stats(k: &Kit, world: &World) -> El {
    let players = format!(
        "{} ({} · {})",
        compact(world.occupants),
        i18n::display_with("dialog.world.instances.public_count", &[("count", &compact(world.public_occupants))]),
        i18n::display_with("dialog.world.instances.private_count", &[("count", &compact(world.private_occupants))]),
    );
    let mut favorites = compact(world.favorites);
    if world.visits > 0 && world.favorites > 0 {
        favorites = format!("{favorites} ({:.1}%)", world.favorites as f64 / world.visits as f64 * 100.0);
    }
    let capacity = i18n::display_with(
        "dialog.world.info.capacity_value",
        &[("recommended", &world.recommended_capacity.to_string()), ("max", &world.capacity.to_string())],
    );
    section(k, "stats")
        .child(fact(k, &label("players"), &players))
        .child(fact(k, &label("favorites"), &favorites))
        .child(fact(k, &label("visits"), &compact(world.visits)))
        .child(fact(k, &label("capacity"), &capacity))
        .child(meter(k, &i18n::display("dialog.world.info.heat"), world.heat))
        .child(meter(k, &i18n::display("dialog.world.info.popularity"), world.popularity))

}

fn release(k: &Kit, world: &World) -> El {
    let status = match world.release_status.as_str() {
        _ if world.is_labs() => i18n::display("dialog.world.tags.labs"),
        "public" => i18n::display("dialog.world.tags.public"),
        "private" => i18n::display("dialog.world.tags.private"),
        other => other.to_owned(),
    };
    let mut block = section(k, "release")
        .child(fact(k, &label("release_status"), &status))
        .child(fact(k, &label("version"), &world.version.to_string()));
    for (key, value) in [
        ("last_updated", &world.updated_at),
        ("created_at", &world.created_at),
        ("labs_publication_date", &world.labs_publication_date),
        ("publication_date", &world.publication_date),
    ] {
        block = block.child(fact(k, &label(key), &date(value)));
    }
    block
}

fn technical(s: &State, k: &Kit, world: &World) -> El {
    let personal = &s.features.worldview.personal;
    let mut block = section(k, "technical");
    for platform in world.platforms() {
        let size = personal.sizes.get(platform.label()).map_or("✓", String::as_str);
        block = block.child(fact(k, platform.label(), size));
    }
    if personal.persist {
        block = block.child(fact(k, &label("persistent_data"), "✓"));
    }
    if let Some((bytes, _)) = personal.cache {
        block = block.child(fact(k, &label("cache_size"), &crate::bytes::format_bytes(bytes as f64)));
    }
    block
}

fn tags(s: &State, k: &Kit, world: &World) -> El {
    let chips = |list: Vec<String>| row().w_full().flex_wrap().gap(4.0).children(list.iter().map(|it| tag(k, it)));
    let mut block = section(k, "tags");
    let author: Vec<String> = world.author_tags().into_iter().map(str::to_owned).collect();
    let restrictions: Vec<String> = world.restrictions().into_iter().map(|(_, label)| label).collect();
    for (key, list) in [("author_tags", author), ("restrictions", restrictions), ("attributes", world.attributes())] {
        if !list.is_empty() {
            block = block.child(note(k, &label(key))).child(chips(list));
        }
    }
    if !world.preview_youtube_id.is_empty() {
        let url = format!("https://www.youtube.com/watch?v={}", world.preview_youtube_id);
        block = block.child(row().ml(-10.0).child(small(k, "world-youtube", label("youtube_preview"), move |s, tx| {
            actions::open_url(s, tx, &url);
        })));
    }
    if !world.url_list.is_empty() {
        let count = i18n::display_with(
            "dialog.world.info.video_domains_count",
            &[("count", &world.url_list.len().to_string())],
        );
        block = block.child(rune::row().ml(-10.0).child(small(k, "world-domains", count, |s, _| {
            s.features.worldview.domains_shown = !s.features.worldview.domains_shown;
        })));
        if s.features.worldview.domains_shown {
            block = block.children(world.url_list.iter().map(|domain| note(k, domain)));
        }
    }
    block
}
