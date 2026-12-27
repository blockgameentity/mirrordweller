//! What can be done with inventory items: wear, open, archive, redeem.

use rune::{El, TextEdit};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, TextInput};
use serde_json::{Value, json};

use super::load::{self, body, input};
use super::model::text_at;
use super::state::{Item, Place};
use crate::i18n;
use crate::state::State;

const SLOTS: [&str; 3] = ["iconFrame", "profileEffect", "nameplateEffect"];

pub fn is_archived(item: &Value) -> bool {
    ["/isArchived", "/archived"]
        .iter()
        .any(|at| item.pointer(at).and_then(Value::as_bool).unwrap_or(false))
}

fn holds(item: &Value, list: &str, wanted: &str) -> bool {
    item[list].as_array().is_some_and(|list| list.iter().any(|entry| entry == wanted))
}

pub fn is_equipped(item: &Value) -> bool {
    let kind = text_at(item, "/itemType");
    SLOTS.contains(&kind) && text_at(item, "/equipSlot") == kind
}

/// The slot `me` may put this decoration in, or take it out of.
pub fn slot<'a>(item: &'a Value, me: &str) -> Option<&'a str> {
    let kind = text_at(item, "/itemType");
    let holder = text_at(item, "/holderId").trim();
    (text_at(item, "/id").starts_with("inv_")
        && !me.is_empty()
        && SLOTS.contains(&kind)
        && holds(item, "equipSlots", kind)
        && holds(item, "flags", "equippable")
        && !is_archived(item)
        && (holder.is_empty() || holder == me))
    .then_some(kind)
}

pub fn is_bundle(item: &Value) -> bool {
    super::model::item_type(item) == "bundle"
}

/// Runs one change to the inventory, then reads the shelf and profile again.
fn change(
    s: &mut State,
    place: Place,
    done: &'static str,
    failed: &'static str,
    work: impl FnOnce(std::sync::Arc<crate::backend::Host>) -> Work + Send + 'static,
) {
    if s.features.gallery.busy {
        return;
    }
    s.features.gallery.busy = true;
    s.backend.call("app__vrchat_media_inventory_change", work, move |s, result, _tx| {
        s.features.gallery.busy = false;
        match result {
            Ok(()) => {
                s.ui.toasts.success(i18n::display(done));
                load::list(s, place);
                load::profile(s);
                super::bundles::refresh(s);
            }
            Err(error) => {
                let title = i18n::display(failed);
                s.ui.toasts.error(i18n::labelled(&title, &error));
            }
        }
    });
}

type Work = std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>>;

pub fn toggle_equip(s: &mut State, place: Place, item: &Item) {
    let me = s.store.me().to_owned();
    let Some(slot) = slot(&item.raw, &me).map(str::to_owned) else { return };
    let (id, worn) = (item.id.clone(), is_equipped(&item.raw));
    let done = if worn {
        "dialog.inventory.unequipped_success"
    } else {
        "dialog.inventory.equipped_success"
    };
    change(s, place, done, "dialog.inventory.failed_to_update_profile_decoration", move |host| {
        Box::pin(async move {
            let slot = input(Value::String(slot))?;
            let remote = host.vrchat_remote();
            body(if worn {
                remote.unequip_profile_decoration(slot).await
            } else {
                remote.equip_profile_decoration(id, slot).await
            })
            .map(drop)
        })
    });
}

pub fn consume(s: &mut State, place: Place, id: String) {
    change(
        s,
        place,
        "view.tools.label.inventory_bundle_consumed",
        "view.tools.toast.failed_to_consume_inventory_bundle",
        move |host| {
            Box::pin(async move {
                body(host.vrchat_remote().consume_inventory_bundle(id).await).map(drop)
            })
        },
    );
}

pub fn set_archived(s: &mut State, place: Place, id: String, archived: bool) {
    let done = if archived {
        "dialog.inventory.archived_success"
    } else {
        "dialog.inventory.unarchived_success"
    };
    change(s, place, done, "dialog.inventory.failed_to_archive", move |host| {
        Box::pin(async move {
            let params = input(json!({"isArchived": archived}))?;
            body(host.vrchat_remote().update_inventory_item(id, params).await).map(drop)
        })
    });
}

fn redeem(s: &mut State) {
    let Some(edit) = &s.features.gallery.redeem else { return };
    let code = edit.text.trim().to_owned();
    if code.is_empty() {
        return;
    }
    s.features.gallery.redeem = None;
    let place = super::state::place(s, crate::state::Route::Inventory);
    let Some(place) = place else { return };
    change(
        s,
        place,
        "prompt.redeem.success",
        "view.tools.toast.failed_to_redeem_reward",
        move |host| {
            Box::pin(async move { body(host.vrchat_remote().redeem_reward(code).await).map(drop) })
        },
    );
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(edit) = &s.features.gallery.redeem else { return };
    let close = |s: &mut State| s.features.gallery.redeem = None;
    let field = TextInput::new(edit)
        .label(i18n::display("prompt.redeem.description"))
        .on_edit(|s: &mut State| -> &mut TextEdit {
            s.features.gallery.redeem.get_or_insert_with(|| TextEdit::new(String::new()))
        })
        .on_submit(|s: &mut State, _| redeem(s))
        .build(k)
        .key("gallery-redeem-code")
        .w_full();
    let buttons = rune::row()
        .px(16.0)
        .pb(20.0)
        .w_full()
        .gap(8.0)
        .child(rune::el().grow(1.0))
        .child(
            Button::new(i18n::display("prompt.redeem.cancel"))
                .variant(ButtonVariant::Neutral)
                .on_press(close)
                .build(k)
                .key("redeem-cancel"),
        )
        .child(
            Button::new(i18n::display("prompt.redeem.redeem"))
                .variant(ButtonVariant::Contrast)
                .disabled(edit.text.trim().is_empty())
                .on_press(redeem)
                .build(k)
                .key("redeem-go"),
        );
    Dialog::new("gallery-redeem", i18n::display("prompt.redeem.header"))
        .open(true)
        .fit()
        .width(420.0)
        .child(
            rune::col()
                .w_full()
                .gap(6.0)
                .px(16.0)
                .pb(12.0)
                .child(
                    rune::text(i18n::display("prompt.redeem.description"))
                        .font(k.ty.ui)
                        .color(k.c.text_muted)
                        .wrap(),
                )
                .child(field),
        )
        .child(buttons)
        .on_close(close)
        .build(k, layer);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_wearable_decorations_have_a_slot() {
        let frame = json!({
            "id": "inv_frame", "holderId": "usr_me", "itemType": "iconFrame",
            "equipSlot": "", "equipSlots": ["iconFrame"], "flags": ["equippable"],
        });
        assert_eq!(slot(&frame, "usr_me"), Some("iconFrame"));
        assert!(!is_equipped(&frame));
        assert_eq!(slot(&frame, "usr_other"), None);
        let mut archived = frame.clone();
        archived["isArchived"] = json!(true);
        assert_eq!(slot(&archived, "usr_me"), None);
    }
}
