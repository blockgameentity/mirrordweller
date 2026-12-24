//! Publishing a group of worlds as a collection others can import.

use rune::{col, row, text, El, ScrollSpec, TextEdit, Tx};
use rune_kit::{Button, ButtonVariant, Checkbox, Dialog, Kit, TextInput};
use vrcx_0_application::collections::ShareCollectionCreateInput;

use super::items;
use super::model::Src;
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// The most worlds one collection holds.
pub const CAP: usize = 1000;

#[derive(Debug, Clone, Default)]
pub struct Created {
    pub url: String,
    /// Names of the worlds left out.
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Share {
    pub group_label: String,
    pub title: TextEdit,
    pub listed: bool,
    pub include_notes: bool,
    pub world_ids: Vec<String>,
    pub total: usize,
    pub busy: bool,
    pub created: Option<Created>,
}

fn say(key: &str) -> String {
    i18n::display(key)
}

pub fn open(s: &mut State, src: Src, key: &str, _tx: &mut Tx) {
    let group = super::groups::all(s, Kind::World)
        .into_iter()
        .find(|group| group.is(src, key));
    let Some(group) = group else { return };
    let mut world_ids: Vec<String> = items::ids_of(s, Kind::World, &group)
        .into_iter()
        .filter(|id| id.starts_with("wrld_"))
        .collect();
    if world_ids.is_empty() {
        s.ui.toasts.error(say("view.favorite.share_collection.toast.no_worlds"));
        return;
    }
    let total = world_ids.len();
    if total > CAP {
        world_ids.truncate(CAP);
        s.ui.toasts.info(i18n::display_with(
            "view.favorite.share_collection.toast.too_many",
            &[("cap", &CAP.to_string())],
        ));
    }
    s.features.favorites.share = Some(Share {
        title: TextEdit::new(group.label.clone()),
        group_label: group.label,
        world_ids,
        total,
        ..Share::default()
    });
}

fn create(s: &mut State) {
    let Some(share) = s.features.favorites.share.as_mut().filter(|share| !share.busy) else {
        return;
    };
    share.busy = true;
    let input = ShareCollectionCreateInput {
        title: share.title.text.trim().to_owned(),
        listed: share.listed,
        include_notes: share.include_notes,
        world_ids: share.world_ids.clone(),
    };
    s.backend.call(
        "app__share_collection_create",
        move |host| async move {
            let result = host
                .share_collection_create(input)
                .await
                .map_err(|error| error.to_string())?;
            Ok::<_, String>(Created {
                url: result.url,
                skipped: result
                    .skipped_worlds
                    .into_iter()
                    .map(|world| {
                        if world.name.is_empty() { world.world_id } else { world.name }
                    })
                    .collect(),
            })
        },
        |s, result: Result<Created, String>, _| {
            let Some(share) = s.features.favorites.share.as_mut() else { return };
            share.busy = false;
            match result {
                Ok(created) => share.created = Some(created),
                Err(error) => s.ui.toasts.error(format!(
                    "{}: {error}",
                    say("view.favorite.share_collection.toast.create_failed")
                )),
            }
        },
    );
}

/// Opens the page that lists everything shared so far.
pub fn manage(s: &mut State) {
    s.backend.call(
        "app__shared_collection_manager_open",
        |host| async move { host.open_shared_collection_manager().await },
        |s, result: Result<(), String>, _| {
            if result.is_err() {
                let said = "view.favorite.share_collection.toast.open_manage_failed";
                s.ui.toasts.error(say(said));
            }
        },
    );
}

fn close(s: &mut State) {
    s.features.favorites.share = None;
}

fn switch(
    k: &Kit,
    key: &str,
    on: bool,
    label: &str,
    description: &str,
    flip: fn(&mut Share),
) -> El {
    Checkbox::new(on)
        .label(say(label))
        .description(say(description))
        .on_toggle(move |s: &mut State| {
            if let Some(share) = s.features.favorites.share.as_mut() {
                flip(share);
            }
        })
        .build(k)
        .key(key.to_owned())
}

fn note(k: &Kit, words: String) -> El {
    text(words).font(k.ty.small).color(k.c.text_muted).wrap()
}

fn button(
    k: &Kit,
    key: &str,
    label: &str,
    variant: ButtonVariant,
    run: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(say(label))
        .variant(variant)
        .on_press_tx(run)
        .build(k)
        .key(key.to_owned())
}

fn form(k: &Kit, share: &Share) -> El {
    let title = TextInput::new(&share.title)
        .on_edit(|s: &mut State| -> &mut TextEdit {
            &mut s.features.favorites.share.get_or_insert_with(Share::default).title
        })
        .build(k)
        .key("share-title");
    let worlds = i18n::display_with(
        "view.favorite.share_collection.label.worlds",
        &[("count", &share.world_ids.len().to_string()), ("total", &share.total.to_string())],
    );
    let create_button = Button::new(say("view.favorite.share_collection.action.share"))
        .variant(ButtonVariant::Contrast)
        .icon(&icons::SHARE2)
        .disabled(share.busy || share.title.text.trim().is_empty())
        .on_press(create)
        .build(k)
        .key("share-create");
    col()
        .gap(12.0)
        .child(title)
        .child(switch(
            k,
            "share-listed",
            share.listed,
            "view.favorite.share_collection.label.listed",
            "view.favorite.share_collection.label.listed_description",
            |share| share.listed = !share.listed,
        ))
        .child(switch(
            k,
            "share-notes",
            share.include_notes,
            "view.favorite.share_collection.label.include_notes",
            "view.favorite.share_collection.label.include_notes_description",
            |share| share.include_notes = !share.include_notes,
        ))
        .child(note(k, say("view.favorite.share_collection.label.account_connection")))
        .child(note(k, worlds))
        .child(
            row()
                .justify_end()
                .gap(8.0)
                .child(button(
                    k,
                    "share-cancel",
                    "common.actions.cancel",
                    ButtonVariant::Neutral,
                    |s, _| close(s),
                ))
                .child(create_button),
        )
}

fn done(k: &Kit, created: &Created) -> El {
    let count = created.skipped.len();
    let mut body = col()
        .gap(12.0)
        .child(note(k, say("view.favorite.share_collection.success.ready")))
        .child(
            text(created.url.clone())
                .font(k.ty.mono)
                .color(k.c.text_base)
                .wrap_anywhere(),
        );
    if count > 0 {
        body = body.child(note(
            k,
            i18n::display_with(
                "view.favorite.share_collection.success.skipped",
                &[("count", &count.to_string())],
            ),
        ));
        let mut list = col().gap(2.0);
        for name in &created.skipped {
            list = list.child(note(
                k,
                i18n::display_with(
                    "view.favorite.share_collection.success.skipped_incomplete",
                    &[("world", name)],
                ),
            ));
        }
        body = body.child(col().max_h(120.0).scroll(ScrollSpec::default()).child(list));
    }
    let (open_url, copy_url) = (created.url.clone(), created.url.clone());
    body.child(
        row()
            .justify_end()
            .gap(8.0)
            .flex_wrap()
            .child(button(
                k,
                "share-manage",
                "view.favorite.share_collection.action.open_manage",
                ButtonVariant::Neutral,
                |s, _| manage(s),
            ))
            .child(button(
                k,
                "share-open",
                "view.favorite.share_collection.action.open_share_page",
                ButtonVariant::Neutral,
                move |s, tx| {
                    if tx.open_url(&open_url).is_err() {
                        s.ui.toasts.error(open_url.clone());
                    }
                },
            ))
            .child(button(
                k,
                "share-copy",
                "view.favorite.share_collection.action.copy_share_url",
                ButtonVariant::Contrast,
                move |s, tx| {
                    tx.copy(copy_url.clone());
                    let said = "view.favorite.share_collection.toast.copy_success";
                    s.ui.toasts.success(say(said));
                },
            ))
            .child(button(
                k,
                "share-done",
                "view.favorite.share_collection.action.done",
                ButtonVariant::Neutral,
                |s, _| close(s),
            )),
    )
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(share) = &s.features.favorites.share else { return };
    let (title, body) = match &share.created {
        Some(created) => (say("view.favorite.share_collection.success.title"), done(k, created)),
        None => (say("view.favorite.share_collection.title"), form(k, share)),
    };
    let subtitle = i18n::display_with(
        "view.favorite.share_collection.subtitle",
        &[("group", &share.group_label)],
    );
    Dialog::new("favorite-share", title)
        .open(true)
        .description(subtitle)
        .width(480.0)
        .fit()
        .child(col().px(20.0).py(16.0).child(body))
        .on_close(close)
        .build(k, layer);
}
