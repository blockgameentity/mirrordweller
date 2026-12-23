//! The two questions a running turn can ask: may I change this, and who did
//! you mean.

use chrono::DateTime;
use rune::{El, ScrollSpec, Tx, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use super::model::Choice;
use super::wire::{Approval, FavoriteMove};
use super::{actions, panel};
use crate::favorites::Kind;
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::icons;

fn frame(k: &Kit, key: String) -> El {
    col()
        .key(key)
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(k.c.surface_raised)
        .border(1.0, k.c.border_strong)
}

fn heading(k: &Kit, title: String, detail: String) -> El {
    col()
        .w_full()
        .gap(2.0)
        .child(text(title).font(k.ty.body_medium).color(k.c.text_base).wrap())
        .child(text(detail).font(k.ty.small).color(k.c.text_muted).wrap())
}

fn button(label: String, variant: ButtonVariant) -> Button {
    Button::new(label).variant(variant).control_size(ControlSize::Small)
}

/// The label of a tool or a field, or its raw name when there is none.
pub fn named(prefix: &str, name: &str) -> String {
    i18n::t(&format!("{prefix}.{name}"), name)
}

fn backup(kind: &str, k: &Kit) -> El {
    let route = match kind {
        "world" => Some((Route::FavoriteWorlds, Kind::World)),
        "friend" => Some((Route::FavoriteFriends, Kind::Friend)),
        "avatar" => Some((Route::FavoriteAvatars, Kind::Avatar)),
        _ => None,
    };
    let mut note = col().w_full().gap(6.0).child(
        row()
            .w_full()
            .gap(6.0)
            .child(icon(&icons::TRIANGLE_ALERT, 14.0).color(k.c.warning.icon))
            .child(
                text(i18n::display("assistant.approval.backup_hint"))
                    .font(k.ty.small)
                    .color(k.c.text_base)
                    .wrap()
                    .grow(1.0)
                    .w(0.0),
            ),
    );
    if let Some((route, kind)) = route {
        note = note.child(
            button(i18n::display("assistant.approval.backup_open"), ButtonVariant::Neutral)
                .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                    panel::close(s);
                    crate::shell::go(s, route, tx);
                    crate::features::favorites::export(s, kind, tx);
                })
                .build(k)
                .key("approval-backup")
                .self_start(),
        );
    }
    note
}

fn move_list(k: &Kit, preview: &FavoriteMove) -> El {
    let moving = preview.moving().to_string();
    let summary = i18n::display_with(
        "assistant.approval.favorite_move.summary",
        &[("target", preview.target.label()), ("count", &moving)],
    );
    let mut list = col().w_full().gap(4.0);
    for item in &preview.items {
        let note = match item.status.as_str() {
            "alreadyInTarget" => {
                i18n::display("assistant.approval.favorite_move.already_in_target")
            }
            "notFavorited" => i18n::display("assistant.approval.favorite_move.not_favorited"),
            _ => item.source.as_ref().map_or_else(String::new, |group| {
                i18n::display_with(
                    "assistant.approval.favorite_move.source",
                    &[("group", group.label())],
                )
            }),
        };
        let name = item.name.clone().unwrap_or_else(|| item.entity_id.clone());
        let color = if item.status == "wouldMove" { k.c.text_base } else { k.c.text_muted };
        list = list.child(
            row()
                .w_full()
                .gap(12.0)
                .child(text(name).font(k.ty.small).color(color).truncate().grow(1.0).w(0.0))
                .child(text(note).font(k.ty.small).color(k.c.text_muted)),
        );
    }
    col()
        .w_full()
        .gap(6.0)
        .child(text(summary).font(k.ty.small_medium).color(k.c.text_base).wrap())
        .child(col().w_full().max_h(220.0).scroll(ScrollSpec::default()).child(list))
}

pub fn approval(k: &Kit, session: &str, tool: &str, approval: &Approval) -> El {
    let action = named("assistant.tools", tool);
    let preview = approval.favorite_move.as_ref();
    let answer = |label: &str, variant, approved: bool| {
        let (session, id) = (session.to_owned(), approval.id.clone());
        button(i18n::display(label), variant).on_press(move |s: &mut State| {
            actions::answer_approval(s, session.clone(), id.clone(), approved);
        })
    };
    let approve = if preview.is_some_and(|p| p.moving() > 1) {
        "assistant.approval.approve_all"
    } else {
        "assistant.approval.approve"
    };
    let mut card = frame(k, format!("approval-{}", approval.id))
        .role("group")
        .label(action.clone())
        .child(heading(
            k,
            i18n::display_with("assistant.approval.title", &[("action", &action)]),
            i18n::display("assistant.approval.description"),
        ));
    if tool == "favorite_move" {
        let kind = preview.map(|p| p.kind.clone()).or_else(|| {
            approval.fields.iter().find(|f| f.name == "kind").map(|f| f.value.clone())
        });
        card = card.child(backup(&kind.unwrap_or_default(), k));
    }
    if let Some(preview) = preview {
        card = card.child(move_list(k, preview));
    } else {
        for field in &approval.fields {
            card = card.child(
                row()
                    .w_full()
                    .gap(12.0)
                    .child(
                        text(named("assistant.approval.fields", &field.name))
                            .font(k.ty.small)
                            .color(k.c.text_muted)
                            .w(110.0)
                            .pt(2.0),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .w(0.0)
                            .max_h(160.0)
                            .scroll(ScrollSpec::default())
                            .child(
                                text(field.value.clone())
                                    .font(k.ty.mono)
                                    .color(k.c.text_base)
                                    .wrap(),
                            ),
                    ),
            );
        }
    }
    card.child(
        row()
            .w_full()
            .gap(8.0)
            .child(rune::spacer())
            .child(
                answer("assistant.approval.deny", ButtonVariant::Ghost, false)
                    .build(k)
                    .key("deny"),
            )
            .child(answer(approve, ButtonVariant::Contrast, true).build(k).key("approve")),
    )
}

fn seen_on(value: &str) -> Option<String> {
    let at = DateTime::parse_from_rfc3339(value).ok()?;
    Some(at.with_timezone(&chrono::Local).format("%-d %b %Y").to_string())
}

/// `active` is whether the turn that asked is still waiting.
pub fn choice(k: &Kit, session: &str, choice: &Choice, active: bool) -> El {
    if choice.answer.is_some() || !active {
        let picked = choice.answer.clone().flatten().and_then(|id| {
            choice.candidates.iter().find(|c| c.user_id == id).map(|c| c.display_name.clone())
        });
        let line = match picked {
            Some(name) => i18n::display_with("assistant.choice.picked", &[("name", &name)]),
            None => {
                i18n::display_with("assistant.choice.skipped", &[("query", &choice.query)])
            }
        };
        return text(line)
            .key(format!("choice-{}", choice.id))
            .font(k.ty.small)
            .color(k.c.text_muted);
    }
    let mut card = frame(k, format!("choice-{}", choice.id)).child(heading(
        k,
        i18n::display_with("assistant.choice.title", &[("query", &choice.query)]),
        i18n::display("assistant.choice.description"),
    ));
    for candidate in &choice.candidates {
        let mut facts = Vec::new();
        if candidate.is_friend {
            facts.push(i18n::display("assistant.choice.friend"));
        }
        let count = usize::try_from(candidate.encounter_count).unwrap_or(0);
        facts.push(i18n::plural("assistant.choice.encounters", count));
        if let Some(date) = seen_on(&candidate.last_seen) {
            facts.push(i18n::display_with("assistant.choice.last_seen", &[("date", &date)]));
        }
        let marked = choice.marked.as_ref() == Some(&candidate.user_id);
        let (session, id, user) =
            (session.to_owned(), choice.id.clone(), candidate.user_id.clone());
        let mut line = col()
            .key(format!("candidate-{}", candidate.user_id))
            .role("radio")
            .label(candidate.display_name.clone())
            .checked(marked)
            .focusable(true)
            .w_full()
            .px(10.0)
            .py(6.0)
            .radius(8.0)
            .border(1.0, if marked { k.c.text_accent } else { k.c.border_muted })
            .hover_fill(k.c.hover)
            .on_press(move |s: &mut State| {
                let transcript = s.features.assistant.chat.transcripts.get_mut(&session);
                if let Some(found) = transcript.and_then(|t| t.choice_mut(&id)) {
                    found.marked = Some(user.clone());
                }
            })
            .child(
                text(candidate.display_name.clone()).font(k.ty.ui_medium).color(k.c.text_base),
            )
            .child(text(facts.join(" · ")).font(k.ty.small).color(k.c.text_muted).wrap());
        if marked {
            line = line.fill(k.c.hover);
        }
        card = card.child(line);
    }
    let (skip_session, skip_id) = (session.to_owned(), choice.id.clone());
    let (confirm_session, confirm_id) = (session.to_owned(), choice.id.clone());
    let marked = choice.marked.clone();
    card.child(
        row()
            .w_full()
            .gap(8.0)
            .child(rune::spacer())
            .child(
                button(i18n::display("assistant.choice.skip"), ButtonVariant::Ghost)
                    .on_press(move |s: &mut State| {
                        actions::answer_choice(s, skip_session.clone(), skip_id.clone(), None);
                    })
                    .build(k)
                    .key("skip"),
            )
            .child(
                button(i18n::display("assistant.choice.confirm"), ButtonVariant::Contrast)
                    .on_press(move |s: &mut State| match &marked {
                        Some(user) => actions::answer_choice(
                            s,
                            confirm_session.clone(),
                            confirm_id.clone(),
                            Some(user.clone()),
                        ),
                        None => s.ui.toasts.info(i18n::display("assistant.choice.required")),
                    })
                    .build(k)
                    .key("confirm"),
            ),
    )
}
