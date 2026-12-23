//! Made-up pictures and items for offline snapshots. Nothing is read from disk.

use std::sync::Arc;

use serde_json::json;

use super::model;
use super::state::{Item, Place, Shelf};
use crate::features::media::picture;
use crate::gallery::Tab;
use crate::state::State;
use crate::store::Load;

fn file(kind: &str, at: usize, extra: serde_json::Value) -> serde_json::Value {
    let mut file = json!({
        "id": format!("file_demo-{kind}-{at}"),
        "name": format!("{kind} {at}"),
    });
    if let (Some(file), Some(extra)) = (file.as_object_mut(), extra.as_object()) {
        file.extend(extra.clone());
    }
    file
}

fn pictured(mut item: Item, seed: u32, size: [u32; 2]) -> Item {
    item.stand_in = Some(picture(seed, size[0], size[1]));
    item
}

fn shelve(s: &mut State, place: Place, items: Vec<Item>) {
    let shelf = Shelf { load: Load::Ready, items: Arc::new(items), ..Shelf::default() };
    s.features.gallery.shelves.insert(place.key(), shelf);
}

fn files(s: &mut State, place: Place, kind: &str, count: usize, size: [u32; 2], extra: serde_json::Value) {
    let items = (0..count)
        .map(|at| {
            let item = model::file_item(&file(kind, at, extra.clone()));
            pictured(item, at as u32 * 7 + kind.len() as u32, size)
        })
        .collect();
    shelve(s, place, items);
}

/// Sixteen frames of a dot that bounces, in a four by four sheet.
fn sheet(seed: usize) -> rune::Image {
    const CELL: usize = 64;
    let side = CELL * 4;
    let hue = [(230, 120, 90), (90, 180, 230), (150, 210, 110), (210, 130, 220)][seed % 4];
    let mut bytes = vec![0; side * side * 4];
    for (at, pixel) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (at % side, at / side);
        let frame = y / CELL * 4 + x / CELL;
        let lift = (frame as f32 / 16.0 * std::f32::consts::PI).sin();
        let dx = (x % CELL) as f32 - 32.0;
        let dy = (y % CELL) as f32 - (44.0 - lift * 24.0);
        if dx.hypot(dy) < 16.0 {
            pixel.copy_from_slice(&[hue.0, hue.1, hue.2, 255]);
        }
    }
    rune::ImageCache::new(Arc::new(|| {})).rgba(side as u32, side as u32, bytes)
}

fn stock(at: usize, name: &str, kind: &str, worn: bool) -> Item {
    let item = model::stock_item(&json!({
        "id": format!("inv_demo-{kind}-{at}"),
        "name": name,
        "description": "A made-up item for snapshots.",
        "itemType": kind,
        "equipSlot": if worn { kind } else { "" },
        "equipSlots": [kind],
        "flags": ["equippable"],
        "created_at": "2026-11-03T18:20:00Z",
    }));
    pictured(item, at as u32 * 11 + 3, [256, 256])
}

/// Fills both pages for the made-up account.
pub fn demo(s: &mut State) {
    s.features.gallery.owner = s.store.me().to_owned();
    files(s, Place::Files(Tab::Gallery), "gallery", 11, [320, 240], json!({}));
    files(s, Place::Files(Tab::Icons), "icon", 9, [256, 256], json!({}));
    let worlds = ["The Great Pug", "Midnight Rooftop", "Quiet Library"];
    let notes = ["First night on the roof", "", "Group photo"];
    let prints = (0..7)
        .map(|at| {
            let item = model::print_item(&json!({
                "id": format!("prnt_demo-{at}"),
                "note": notes[at % notes.len()],
                "worldName": worlds[at % worlds.len()],
                "createdAt": format!("2026-11-{:02}T20:15:00Z", 20 - at),
            }));
            pictured(item, at as u32 * 5 + 2, [512, 360])
        })
        .collect();
    shelve(s, Place::Files(Tab::Prints), prints);
    let emoji = json!({"tags": ["emojianimated"], "animationStyle": "bounce", "frames": 16, "framesOverTime": 12});
    let emojis = (0..8)
        .map(|at| {
            let mut item = model::file_item(&file("emoji", at, emoji.clone()));
            item.stand_in = Some(sheet(at));
            item
        })
        .collect();
    shelve(s, Place::Stock("emojis", "custom"), emojis);
    files(s, Place::Stock("stickers", "custom"), "sticker", 5, [192, 192], json!({"tags": ["sticker"]}));
    let decorations = vec![
        stock(0, "Aurora frame", "iconFrame", true),
        stock(1, "Falling petals", "profileEffect", false),
        stock(2, "Neon nameplate", "nameplateEffect", false),
        stock(3, "Gilded frame", "iconFrame", false),
    ];
    shelve(s, Place::Stock("cosmetics", "profile-decorations"), decorations);
    let props = vec![stock(4, "Starter bundle", "bundle", false), stock(5, "Camp chair", "prop", false)];
    shelve(s, Place::Stock("items", "all"), props);
    s.features.gallery.profile = json!({
        "userIcon": "https://api.vrchat.cloud/api/1/file/file_demo-icon-1/1",
        "bannerCustomUrl": "https://api.vrchat.cloud/api/1/file/file_demo-gallery-0/1",
    });
    s.features.gallery.favorites.ids = vec!["prnt_demo-1".into(), "prnt_demo-4".into()];
    s.features.gallery.favorites.max = 64;
}

/// Gives the demo account VRC+, so the `demo-gallery` and `demo-inventory`
/// scenes show the pages in full.
pub fn demo_plus(s: &mut State) {
    if let Some(session) = &mut s.store.session {
        session.user["$isVRCPlus"] = true.into();
    }
}

/// The upload dialog on a made-up picture, for the `demo-gallery-crop` scene.
pub fn demo_crop(s: &mut State) {
    let image = crate::features::media::picture(9, 960, 540);
    let size = [960.0, 540.0];
    super::intake::show(s, crate::gallery::UploadTarget::Gallery, "scene.png", Vec::new(), image, size);
}
