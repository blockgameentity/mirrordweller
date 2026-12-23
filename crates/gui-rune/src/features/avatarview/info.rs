//! The first tab: my notes, the facts, where it is sold, ranks and tags.

use rune::{El, TextEdit, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextArea};

use super::model::Avatar;
use super::performance::{Analysis, PLATFORMS, megabytes};
use super::widgets::{fact, heading, link, note, small, tag, value};
use super::{Tab, actions, market};
use crate::avatarperformance::Platform;
use crate::entitydialog::Kind;
use crate::features::avatars::{date_text, rank_colour, rank_label, tag_chip, time_text};
use crate::i18n;
use crate::state::State;

pub fn view(s: &State, k: &Kit, avatar: &Avatar) -> El {
    let mut blocks = vec![(6.0, personal(s, k, avatar)), (6.0, details(k, avatar))];
    let listings = avatar.listings();
    if !listings.is_empty() {
        blocks.push((6.0, market::view(s, k, avatar, &listings)));
    }
    if let Some(ranks) = ranks(s, k, avatar) {
        blocks.push((4.0, ranks));
    }
    blocks.push((3.0, tags(k, avatar)));
    let page = col().key("avatar-info").w_full().gap(16.0);
    match crate::shell::detail_width(s) {
        width if width > 0.0 => {
            let blocks = blocks.into_iter().map(|(tall, block)| (tall, block.pb(16.0))).collect();
            page.child(crate::ui::flow::columns(width - 40.0, 380.0, blocks))
        }
        _ => page.children(blocks.into_iter().map(|(_, block)| block)),
    }
}

fn section(k: &Kit, title: &str) -> El {
    col()
        .w_full()
        .gap(6.0)
        .child(heading(k, &i18n::display(title)))
}

/// Milliseconds worn, the present wear included.
fn time_spent(s: &State, id: &str) -> i64 {
    let mut total = s.features.avatarview.local.time_spent;
    if s.store.connection.game_running && crate::features::avatars::current_avatar(s) == id {
        let since = s
            .store
            .session
            .as_ref()
            .and_then(|session| session.user.get("$previousAvatarSwapTime"))
            .and_then(serde_json::Value::as_i64)
            .filter(|since| *since > 0);
        if let Some(since) = since {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |now| now.as_millis() as i64);
            total += (now - since).max(0);
        }
    }
    total
}

fn personal(s: &State, k: &Kit, avatar: &Avatar) -> El {
    let local = &s.features.avatarview.local;
    let label = i18n::display("dialog.avatar.info.memo");
    let mut block = section(k, "dialog.avatar.info.sections.personal").child(
        TextArea::new(&local.memo)
            .label(label)
            .placeholder(i18n::display("dialog.avatar.info.memo_placeholder"))
            .rows(2)
            .width(None)
            .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.avatarview.local.memo })
            .build(k)
            .key("avatar-memo")
            .w_full(),
    );
    if local.memo.text != local.memo_saved {
        let save = Button::new(i18n::display("common.actions.save"))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press(actions::save_memo)
            .build(k)
            .key("avatar-memo-save");
        let revert = small(
            k,
            "avatar-memo-revert",
            i18n::display("common.actions.cancel"),
            |s, _| actions::revert_memo(s),
        );
        block = block.child(row().w_full().gap(4.0).child(save).child(revert));
    }
    let spent = time_spent(s, &avatar.row.id);
    let spent = if spent > 0 { time_text(spent) } else { "—".to_owned() };
    block = block.child(fact(
        k,
        &i18n::display("dialog.avatar.info.time_spent"),
        value(k, &spent),
    ));
    if !avatar.row.tags.is_empty() {
        let chips = row().w_full().flex_wrap().gap(4.0).children(
            avatar
                .row
                .tags
                .iter()
                .map(|it| tag_chip(k, &it.tag, it.color.as_deref())),
        );
        block = block.child(fact(k, &i18n::display("dialog.avatar.label.local_tags"), chips));
    }
    block
}

fn details(k: &Kit, avatar: &Avatar) -> El {
    let it = &avatar.row;
    let mut block = section(k, "dialog.avatar.info.sections.details");
    let dash = |text: String| if text.is_empty() { "—".to_owned() } else { text };
    if !it.author_id.is_empty() {
        let (author, name) = (it.author_id.clone(), it.author_name.clone());
        let shown = if name.is_empty() { author.clone() } else { name.clone() };
        block = block.child(fact(
            k,
            &i18n::display("dialog.world.label.author"),
            link(k, "avatar-info-author", shown, move |s, tx| {
                crate::shell::inspect(s, Kind::User, &author, &name, tx);
            }),
        ));
    }
    let version = if it.version > 0 { it.version.to_string() } else { String::new() };
    for (label, words) in [
        ("dialog.avatar.info.version", version),
        ("dialog.avatar.info.last_updated", date_text(&it.updated_at)),
        ("dialog.avatar.info.created_at", date_text(&it.created_at)),
    ] {
        block = block.child(fact(k, &i18n::display(label), value(k, &dash(words))));
    }
    block
}

/// One line per platform; pressing it opens that platform's figures.
fn ranks(s: &State, k: &Kit, avatar: &Avatar) -> Option<El> {
    let stats = &s.features.avatarview.performance;
    if !stats.worth_showing() {
        return None;
    }
    let mut block = section(k, "dialog.avatar.info.sections.performance");
    for (platform, _, label) in PLATFORMS {
        let Some(analysis) = stats.get(platform) else {
            continue;
        };
        let rank = match platform {
            Platform::Pc => &avatar.row.pc_rank,
            Platform::Android => &avatar.row.android_rank,
            Platform::Ios => &avatar.row.ios_rank,
        };
        let size = match analysis {
            Analysis::Ready(json) => megabytes(json, "fileSize"),
            _ => None,
        };
        let line = row()
            .key(format!("avatar-rank-{label}"))
            .w_full()
            .py(4.0)
            .gap(8.0)
            .items_center()
            .role("button")
            .label(format!("{label} {}", rank_label(rank)))
            .on_press(move |s: &mut State| {
                s.features.avatarview.performance.picked = Some(platform);
                s.features.avatarview.tab = Tab::Performance;
            })
            .child(text(label).font(k.ty.small_medium).color(k.c.text_base).w(56.0))
            .child(text(rank_label(rank)).font(k.ty.small).color(rank_colour(k, rank)))
            .child(rune::spacer())
            .child(text(size.unwrap_or_default()).font(k.ty.small).color(k.c.text_muted))
            .child(
                rune::icon(&crate::ui::icons::CHEVRON_RIGHT, 14.0)
                    .color(k.c.text_muted),
            );
        block = block.child(line);
    }
    Some(block)
}

fn group(k: &Kit, label: &str, words: Vec<String>) -> El {
    let chips = row()
        .w_full()
        .flex_wrap()
        .gap(4.0)
        .children(words.iter().map(|it| tag(k, it)));
    fact(k, label, chips)
}

fn tags(k: &Kit, avatar: &Avatar) -> El {
    let it = &avatar.row;
    let mut block = section(k, "dialog.avatar.info.sections.tags");
    let mut attributes = Vec::new();
    let styles: Vec<&str> = [&it.primary_style, &it.secondary_style]
        .into_iter()
        .map(String::as_str)
        .filter(|style| !style.is_empty())
        .collect();
    if !styles.is_empty() {
        attributes.push(format!(
            "{} {}",
            i18n::display("view.favorite.avatars.styles"),
            styles.join(" / ")
        ));
    }
    if avatar.has_future_proofing() {
        attributes.push(i18n::display("dialog.avatar.tags.future_proofing"));
    }
    let author: Vec<String> = it
        .vrc_tags
        .iter()
        .filter_map(|tag| tag.strip_prefix("author_tag_"))
        .map(str::to_owned)
        .collect();
    let other: Vec<String> = it
        .vrc_tags
        .iter()
        .filter(|tag| !tag.starts_with("content_") && !tag.starts_with("author_tag_"))
        .cloned()
        .collect();
    let mut any = false;
    for (label, words) in [
        ("dialog.avatar.info.attributes", attributes),
        ("dialog.world.info.author_tags", author),
        ("dialog.avatar.label.vrchat_tags", other),
    ] {
        if !words.is_empty() {
            any = true;
            block = block.child(group(k, &i18n::display(label), words));
        }
    }
    if !any {
        block = block.child(note(k, "—"));
    }
    block
}
