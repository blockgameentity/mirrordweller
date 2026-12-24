//! One notification as a row of the list, and as a line of the table.

use rune::{El, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Spinner};

use crate::features::translate;
use crate::feedtime::relative_time;
use crate::i18n;
use crate::notifications as rules;
use crate::state::State;
use crate::ui::icons;

use super::model::{Note, wants_answer};
use super::parts::{clock, face, picture_button};
use super::row_actions::{button, menu, split};
use super::{emojis, ops};

fn dot(k: &Kit, s: &State, note: Note, now: i64) -> El {
    let id = note.id();
    let spot = el().size(8.0, 8.0).radius(4.0);
    if s.features.inbox.failed.contains(&id) {
        return spot.fill(k.c.danger.fg).role("img").label(i18n::display(
            "side_panel.notification_center.mark_read_failed",
        ));
    }
    if note.unseen(now) {
        spot.fill(k.c.text_base).role("img").label(i18n::display("view.notification.feed.unread"))
    } else if s.features.inbox.new_here.contains(&id) {
        spot.border(1.0, k.c.text_base)
    } else {
        spot
    }
}

/// A text of an announcement, translated when asked for.
fn shown(s: &State, id: &str, key: &str, original: &str) -> String {
    let translated = translate::translation(s, key).filter(|_| !s.features.inbox.original.contains(id));
    translated.map_or_else(|| original.to_owned(), str::to_owned)
}

/// Switches a translated announcement between both languages.
fn original_button(s: &State, k: &Kit, id: &str) -> El {
    let label = if s.features.inbox.original.contains(id) {
        i18n::t("ui.inbox.show_translation", "Show translation")
    } else {
        i18n::t("ui.inbox.show_original", "Show original")
    };
    let id = id.to_owned();
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .icon(&icons::LANGUAGES)
        .on_press(move |s: &mut State| {
            let original = &mut s.features.inbox.original;
            if !original.remove(&id) {
                original.insert(id.clone());
            }
        })
        .build(k)
        .key("original")
}

/// Who of the group sent a group invite, to open their profile.
fn manager_chip(k: &Kit, note: Note) -> Option<El> {
    let user = note.sender_id();
    let mut name = note.first(&["data.managerUserDisplayName"]);
    if name.is_empty() {
        name = note.str("senderUsername");
    }
    if note.kind() != "group.invite" || !user.starts_with("usr_") || name.is_empty() {
        return None;
    }
    let shown = name.clone();
    Some(
        row()
            .key("manager")
            .role("button")
            .label(name.clone())
            .gap(4.0)
            .items_center()
            .on_press_tx(move |s: &mut State, tx| {
                crate::shell::inspect(s, crate::entitydialog::Kind::User, &user, &name, tx);
            })
            .child(icon(&icons::USER, 12.0).color(k.c.icon_faint))
            .child(text(shown).font(k.ty.small).color(k.c.text_muted).truncate()),
    )
}

fn translate_button(k: &Kit, id: &str, headline: String, body: String) -> El {
    let id = id.to_owned();
    Button::new(i18n::display("translation.translate"))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .icon(&icons::LANGUAGES)
        .on_press_tx(move |s: &mut State, tx| {
            for (part, text) in [("headline", &headline), ("body", &body)] {
                if !text.is_empty() {
                    let key = format!("notification:{id}:{part}");
                    translate::translate(s, key, text.clone(), tx);
                }
            }
        })
        .build(k)
        .key("translate")
}

fn place_chip(s: &State, k: &Kit, id: &str, location: String, name: String) -> El {
    let name = if name.is_empty() {
        let parsed = crate::location::parse_location(&location);
        let world = s.features.inbox.rows.iter().map(Note).find_map(|n| {
            let (other, name) = n.place()?;
            (!name.is_empty() && other.starts_with(&parsed.world_id)).then_some(name)
        });
        world.unwrap_or(parsed.world_id)
    } else {
        name
    };
    row()
        .key(format!("place-{id}"))
        .role("button")
        .label(name.clone())
        .gap(4.0)
        .items_center()
        .on_press_tx(move |s: &mut State, tx| ops::open_link(s, &format!("world:{location}"), tx))
        .child(icon(&icons::MAP_PIN, 12.0).color(k.c.icon_faint))
        .child(text(name).font(k.ty.small).color(k.c.text_muted).truncate())
}

/// A row of the list. `answers` draws it in the first part.
pub(super) fn item(s: &State, k: &Kit, layer: &mut Vec<El>, note: Note, now: i64) -> El {
    let id = note.id();
    let kind = note.kind();
    let inbox = &s.features.inbox;
    let open = inbox.expanded.contains(&id);
    let busy = inbox.pending.contains(&id);
    let label = ops::type_label(&kind);
    let mut name = note.sender_name();
    if name.is_empty() {
        name = i18n::display("view.notification.feed.unknown_sender");
    }
    let headline_key = format!("notification:{id}:headline");
    let body_key = format!("notification:{id}:body");
    let (headline, mut body) = (note.headline(), note.body());
    if body == label || body == headline {
        body.clear();
    }
    let (inline, rest) = split(s, note, now);

    let sender_id = id.clone();
    let mut head = row().w_full().gap(6.0).items_center();
    head = head.child(
        text(name.clone())
            .font(k.ty.ui_medium)
            .color(k.c.text_base)
            .truncate()
            .key("sender")
            .role("button")
            .label(name.clone())
            .on_press_tx(move |s: &mut State, tx| ops::open_sender(s, &sender_id, tx)),
    );
    head = head.child(text(label.clone()).font(k.ty.small).color(k.c.text_faint));
    head = head.child(el().grow(1.0));
    let millis = note.millis();
    let when = if open {
        clock(millis, "%A, %-d %B %Y %H:%M")
    } else {
        clock(millis, "%H:%M")
    };
    head = head.child(text(when).font(k.ty.small).color(k.c.text_faint));

    let mut middle = col().grow(1.0).w(0.0).gap(2.0).child(head);
    for (key, original, font) in [(&headline_key, &headline, k.ty.ui_medium), (&body_key, &body, k.ty.ui)] {
        if original.is_empty() {
            continue;
        }
        let line = text(shown(s, &id, key, original)).font(font).color(k.c.text_muted);
        middle = middle.child(if open { line.wrap() } else { line.truncate() });
    }

    let mut foot = row().w_full().gap(10.0).items_center();
    let mut has_foot = false;
    let expires = note.str("expiresAt");
    if note.expired(now) {
        has_foot = true;
        foot = foot.child(
            text(i18n::display("view.notification.feed.expired")).font(k.ty.small).color(k.c.text_faint),
        );
    } else if (wants_answer(&kind) || kind == "group.queueReady")
        && crate::feedtime::parse_timestamp(&expires).is_some_and(|at| at > now)
    {
        has_foot = true;
        let time = relative_time(Some(&expires), now);
        foot = foot.child(
            text(i18n::display_with("view.notification.feed.expires_in", &[("time", &time)]))
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }
    if let Some(chip) = manager_chip(k, note) {
        has_foot = true;
        foot = foot.child(chip);
    }
    if let Some((location, world)) = note.place() {
        has_foot = true;
        foot = foot.child(place_chip(s, k, &id, location, world));
    }
    if let Some((href, shown)) = note.link() {
        has_foot = true;
        foot = foot.child(
            row()
                .key("link")
                .role("button")
                .label(shown.clone())
                .max_w(220.0)
                .gap(4.0)
                .items_center()
                .on_press_tx(move |s: &mut State, tx| ops::open_link(s, &href, tx))
                .child(icon(&icons::EXTERNAL_LINK, 12.0).color(k.c.icon_faint))
                .child(text(shown).font(k.ty.small).color(k.c.text_muted).truncate()),
        );
    }
    if open && inbox.translation && rules::is_broadcast_type(&kind) {
        has_foot = true;
        let translated = [&headline_key, &body_key]
            .iter()
            .any(|key| translate::translation(s, key).is_some());
        foot = foot.child(if translated {
            original_button(s, k, &id)
        } else {
            translate_button(k, &id, headline.clone(), body.clone())
        });
        if !s.features.inbox.original.contains(&id) {
            let mut keys = [&headline_key, &body_key].into_iter();
            foot = foot.children(keys.find_map(|key| translate::translation_status(s, k, key)));
        }
    }
    // The answers stay together, and take a line of their own when they do not fit.
    let mut answers = row().grow(1.0).gap(10.0).items_center().justify_end();
    if busy {
        answers = answers.child(Spinner::new().build(k));
    }
    if kind == "group.queueReady" && !note.expired(now) {
        if let Some((location, _)) = note.place() {
            has_foot = true;
            answers = answers.child(
                Button::new(i18n::display("side_panel.notification_center.join_now"))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press_tx(move |s: &mut State, tx| {
                        ops::open_link(s, &format!("world:{location}"), tx);
                    })
                    .build(k)
                    .key("join-now"),
            );
        }
    }
    has_foot |= !inline.is_empty();
    for act in inline {
        answers = answers.child(button(k, &id, &kind, act, busy));
    }
    if has_foot || busy {
        middle = middle.child(foot.flex_wrap().child(answers));
    }

    let fill = if inbox.new_here.contains(&id) { k.c.hover } else { rune::Color::TRANSPARENT };
    let toggle = id.clone();
    let face_id = id.clone();
    let mut line = row()
        .key(format!("note-{id}"))
        .role("button")
        .label(format!("{name}, {label}"))
        .w_full()
        .px(8.0)
        .py(8.0)
        .gap(10.0)
        .items_start()
        .radius(8.0)
        .fill(fill)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| {
            let expanded = &mut s.features.inbox.expanded;
            if !expanded.remove(&toggle) {
                expanded.insert(toggle.clone());
            }
        })
        .child(dot(k, s, note, now).mt(12.0))
        .child(
            face(s, k, note)
                .key("face")
                .role("button")
                .label(name)
                .on_press_tx(move |s: &mut State, tx| ops::open_sender(s, &face_id, tx)),
        )
        .child(middle);
    let mut emoji = note.emoji_url();
    let item = emojis::item_id(note);
    if emoji.is_empty() && !item.is_empty() {
        emoji = inbox.pictures.get(&item).cloned().unwrap_or_default();
    }
    if kind == "boop" && !emoji.is_empty() {
        line = line.child(picture_button(k, label.clone(), emoji, 32.0, s));
    }
    let media = note.picture();
    if rules::is_group_event_type(&kind) && !media.is_empty() {
        line = line.child(picture_button(k, headline, media, 40.0, s));
    }
    line.child(menu(s, k, layer, note, rest))
}

/// A line of the table: time, type, sender and message.
pub(super) fn line(s: &State, k: &Kit, layer: &mut Vec<El>, note: Note, now: i64) -> El {
    let id = note.id();
    let (mut inline, rest) = split(s, note, now);
    inline.extend(rest);
    let cell = |value: String, width: f32| {
        text(value).font(k.ty.small).color(k.c.text_muted).w(width).truncate()
    };
    let message = [note.headline(), note.body()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let open_id = id.clone();
    row()
        .key(format!("line-{id}"))
        .role("button")
        .label(note.sender_name())
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| ops::open_sender(s, &open_id, tx))
        .child(dot(k, s, note, now))
        .child(cell(clock(note.millis(), "%d %b %H:%M"), 84.0))
        .child(cell(ops::type_label(&note.kind()), 120.0))
        .child(cell(note.sender_name(), 112.0).color(k.c.text_base))
        .child(text(message).font(k.ty.small).color(k.c.text_muted).grow(1.0).w(0.0).truncate())
        .child(menu(s, k, layer, note, inline))
}
