//! Icon frame, profile effect and nameplate from the inventory, and the
//! profile's background.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, ColorPicker, ControlSize, Hsv, Kit};
use serde_json::{Value, json};

use super::model;
use super::state::Color;
use super::widgets::{self, Shape, Tile};
use super::{editor, host};
use crate::i18n;
use crate::profilebackgrounds::{background_keys, background_url};
use crate::state::State;
use crate::store::Load;

const SLOTS: [(&str, &str); 3] = [
    ("iconFrame", "dialog.inventory.icon_frame"),
    ("profileEffect", "dialog.inventory.profile_effect"),
    ("nameplateEffect", "dialog.inventory.nameplate_effect"),
];
const SQUARE: Shape = Shape { phone: (4, 74.0), wide: (6, 82.0) };
const PLATE: Shape = Shape { phone: (2, 34.0), wide: (3, 36.0) };
const BACKGROUND: Shape = Shape { phone: (2, 86.0), wide: (4, 72.0) };
/// How wide a picture is asked for.
const PIXELS: f32 = 180.0;

pub(super) fn fetch(s: &mut State) {
    let items = &mut s.features.selfprofile.editor.items;
    if matches!(items.load, Load::Loading | Load::Ready) {
        return;
    }
    items.load = Load::Loading;
    reload(s);
}

fn reload(s: &mut State) {
    host::load(
        s,
        "app__vrchat_media_inventory_items_collect",
        |host| async move {
            let query = host::input(json!({
                "types": SLOTS.map(|(slot, _)| slot),
                "notFlags": ["ugc"],
                "archived": false,
            }))?;
            let out = host.media().collect_inventory_items(query).await.map_err(host::say)?;
            if out.truncated {
                tracing::warn!("profile decoration listing truncated at the page limit");
            }
            serde_json::to_value(out.items).map_err(host::say)
        },
        |s, result: Result<Value, String>, _tx| {
            let items = &mut s.features.selfprofile.editor.items;
            match result {
                Ok(rows) => {
                    items.rows = rows.as_array().cloned().unwrap_or_default();
                    items.load = Load::Ready;
                }
                Err(error) => items.load = Load::Failed(error),
            }
        },
    );
}

fn equipped(item: &Value, slot: &str) -> bool {
    model::text(item, "equipSlot") == slot
}

/// Whether VRChat will let this account wear the item.
fn wearable(item: &Value, slot: &str, me: &str) -> bool {
    let holder = model::text(item, "holderId");
    model::text(item, "id").starts_with("inv_")
        && model::strings(item, "equipSlots").contains(&slot)
        && model::strings(item, "flags").contains(&"equippable")
        && !model::flag(item, "isArchived")
        && !model::flag(item, "archived")
        && (holder.is_empty() || holder == me)
}

/// Equips `id` in `slot`, or empties the slot when `id` is empty.
fn wear(s: &mut State, slot: &'static str, id: String) {
    let done = i18n::display(if id.is_empty() {
        "dialog.inventory.unequipped_success"
    } else {
        "dialog.inventory.equipped_success"
    });
    let name = if id.is_empty() {
        "app__vrchat_media_profile_decoration_unequip"
    } else {
        "app__vrchat_media_profile_decoration_equip"
    };
    let chosen = id.clone();
    host::change(
        s,
        name,
        done,
        "dialog.inventory.failed_to_update_profile_decoration",
        move |host| async move {
            let place = host::input(json!(slot))?;
            let remote = host.vrchat_remote();
            host::body(if id.is_empty() {
                remote.unequip_profile_decoration(place).await
            } else {
                remote.equip_profile_decoration(id, place).await
            })?;
            host::refresh(&host).await;
            Ok(())
        },
        move |s, (), _tx| {
            for item in &mut s.features.selfprofile.editor.items.rows {
                if model::text(item, "itemType") != slot {
                    continue;
                }
                let on = !chosen.is_empty() && model::text(item, "id") == chosen;
                model::merge(item, &json!({ "equipSlot": if on { slot } else { "" } }));
            }
            host::fetch_appearance(s);
        },
    );
}

fn slot_tiles(s: &State, k: &Kit, slot: &'static str, title: &str) -> El {
    let items = &s.features.selfprofile.editor.items;
    let shape = if slot == "nameplateEffect" { PLATE } else { SQUARE };
    let size = shape.height();
    let me = s.store.me();
    let own: Vec<&Value> =
        items.rows.iter().filter(|item| model::text(item, "itemType") == slot).collect();
    let any = own.iter().any(|item| equipped(item, slot));

    let mut none = Tile::new(format!("none-{slot}"), i18n::display("dialog.gallery_select.none"), size);
    none.caption = true;
    none.current = !any;
    let mut all = vec![none.build(k, move |s, _tx| wear(s, slot, String::new()))];
    for item in own {
        let id = model::text(item, "id").to_owned();
        let name = model::item_name(item).to_owned();
        let mut tile = Tile::new(format!("item-{id}"), name, size);
        tile.caption = true;
        tile.pixels = s.ui.images.get(&s.backend, model::item_preview(item), PIXELS);
        tile.current = equipped(item, slot);
        tile.locked = !tile.current && !wearable(item, slot, me);
        all.push(tile.build(k, move |s, _tx| wear(s, slot, id.clone())));
    }
    widgets::block(k, title, None, widgets::grid(shape, all))
}

pub(super) fn decorations(s: &State, k: &Kit) -> El {
    let items = &s.features.selfprofile.editor.items;
    if items.load != Load::Ready {
        return editor::waiting(k, &items.load, |s, _| fetch(s));
    }
    let empty = items.rows.is_empty().then(|| {
        widgets::note(
            k,
            &i18n::t(
                "ui.selfprofile.no_decorations",
                "You own no profile decorations yet. They come from VRChat's Marketplace and events.",
            ),
        )
    });
    let slots = SLOTS.map(|(slot, title)| slot_tiles(s, k, slot, &i18n::display(title)));
    col().w_full().gap(16.0).children(empty).children(slots)
}

fn set_background(s: &mut State, update: Value) {
    host::change_profile(
        s,
        update,
        i18n::display("dialog.inventory.profile_background_updated"),
        "dialog.inventory.failed_to_update_profile_background",
    );
}

fn apply_gradient(s: &mut State) {
    let editor = &s.features.selfprofile.editor;
    let plain = |color: &Color| color.value().hex().trim_start_matches('#').to_owned();
    let update = json!({
        "backgroundType": "gradient",
        "backgroundGradientTop": plain(&editor.gradient_top),
        "backgroundGradientBottom": plain(&editor.gradient_bottom),
    });
    set_background(s, update);
}

fn picker(
    k: &Kit,
    label: String,
    key: &str,
    color: &Color,
    of: fn(&mut State) -> &mut Color,
) -> El {
    ColorPicker::new(color.value())
        .label(label)
        .size(200.0, 90.0)
        .on_change(move |s: &mut State, hsv: Hsv, _tx| of(s).hsv = Some(hsv))
        .hex_field(&color.hex, move |s: &mut State| &mut of(s).hex)
        .build(k)
        .key(key.to_owned())
}

fn gradient_editor(s: &State, k: &Kit, user: &Value) -> El {
    let me = &s.features.selfprofile;
    let editor = &me.editor;
    let same = |color: &Color, key: &str| {
        color.value().hex().trim_start_matches('#').eq_ignore_ascii_case(
            model::text(user, key).trim_start_matches('#'),
        )
    };
    let unchanged = model::text(user, "backgroundType") == "gradient"
        && same(&editor.gradient_top, "backgroundGradientTop")
        && same(&editor.gradient_bottom, "backgroundGradientBottom");
    let apply = Button::new(i18n::display("dialog.inventory.apply_gradient"))
        .variant(ButtonVariant::Contrast)
        .control_size(ControlSize::Small)
        .disabled(me.busy || unchanged)
        .on_press(apply_gradient)
        .build(k)
        .key("gradient-apply");
    let pickers = row()
        .w_full()
        .gap(16.0)
        .flex_wrap()
        .child(picker(
            k,
            i18n::display("dialog.inventory.gradient_top"),
            "gradient-top",
            &editor.gradient_top,
            |s| &mut s.features.selfprofile.editor.gradient_top,
        ))
        .child(picker(
            k,
            i18n::display("dialog.inventory.gradient_bottom"),
            "gradient-bottom",
            &editor.gradient_bottom,
            |s| &mut s.features.selfprofile.editor.gradient_bottom,
        ));
    col().w_full().gap(8.0).child(pickers).child(row().child(apply))
}

pub(super) fn background(s: &State, k: &Kit) -> El {
    let user = host::me(s);
    let editor = &s.features.selfprofile.editor;
    let kind = model::text(&user, "backgroundType");
    let texture = model::text(&user, "backgroundTextureId");
    let plus = model::is_vrc_plus(&user);

    let mut plain = Tile::new(
        "background-default",
        i18n::display("dialog.inventory.background_default"),
        BACKGROUND.height(),
    );
    plain.caption = true;
    plain.current = kind == "default";
    let mut gradient = Tile::new(
        "background-gradient",
        i18n::display("dialog.inventory.background_gradient"),
        BACKGROUND.height(),
    );
    gradient.caption = true;
    gradient.swatch = Some([
        editor.gradient_top.value().to_color(),
        editor.gradient_bottom.value().to_color(),
    ]);
    let mut all = vec![
        plain.build(k, |s, _tx| {
            s.features.selfprofile.editor.gradient_editor = false;
            set_background(s, json!({ "backgroundType": "default" }));
        }),
        gradient.build(k, |s, _tx| {
            let editor = &mut s.features.selfprofile.editor;
            editor.gradient_editor = !editor.gradient_editor;
        }),
    ];
    for id in background_keys() {
        let mut tile = Tile::new(format!("texture-{id}"), model::texture_label(id), BACKGROUND.height());
        tile.caption = true;
        let url = background_url(id).unwrap_or_default();
        tile.pixels = s.ui.images.get(&s.backend, &url, PIXELS);
        tile.current = kind == "texture" && texture == id;
        tile.locked = id != "grid" && !plus;
        all.push(tile.build(k, move |s, _tx| {
            s.features.selfprofile.editor.gradient_editor = false;
            set_background(s, json!({ "backgroundType": "texture", "backgroundTextureId": id }));
        }));
    }
    let mut body = col().w_full().gap(12.0);
    if kind == "gradient" {
        body = body.child(
            text(i18n::t("ui.selfprofile.gradient_now", "You are using a gradient."))
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }
    if !plus {
        body = body.child(widgets::note(k, &i18n::display("dialog.inventory.requires_vrc_plus")));
    }
    if editor.gradient_editor {
        body = body.child(gradient_editor(s, k, &user));
    }
    body.child(widgets::grid(BACKGROUND, all))
}
