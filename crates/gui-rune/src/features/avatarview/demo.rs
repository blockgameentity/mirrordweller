//! A made-up avatar for the demo scenes, mine, so every action shows.

use serde_json::json;

use super::model::Avatar;
use super::Tab;
use super::gallery::{Gallery, Image};
use super::performance::{Analysis, Stats};
use crate::avatarperformance::Platform;
use crate::entitydialog::Kind;
use crate::features::avatars::Tag;
use crate::state::State;
use crate::store::Load;

pub const ID: &str = "avtr_00000000-0000-4000-8000-000000000001";
const OWNER: &str = "usr_00000000-0000-4000-8000-0000000000ff";

pub fn avatar() -> Option<Avatar> {
    let package = |platform: &str, rank: &str, variant: &str| {
        json!({
            "platform": platform,
            "performanceRating": rank,
            "variant": variant,
            "unityVersion": "2022.3.22f1",
            "impostorizerVersion": "1.2.0",
        })
    };
    let mut avatar = Avatar::parse(json!({
        "id": ID,
        "name": "Moss Fox",
        "description": "Made for long evenings. Toggles for the hat, the tail and the glow.",
        "authorId": OWNER,
        "authorName": "You",
        "releaseStatus": "public",
        "version": 7,
        "created_at": "2026-03-11T10:00:00Z",
        "updated_at": "2026-12-20T18:30:00Z",
        "tags": ["author_tag_fox", "author_tag_cosy", "content_horror", "system_approved"],
        "styles": {"primary": "Anime", "secondary": "Furry"},
        "productId": "prod_demo",
        "publishedListings": [{
            "listingId": "prod_demo_listing", "displayName": "Moss Fox",
            "description": "The fox and both hats.", "priceTokens": 1200,
            "vrcPlusDiscountPrice": 1000, "listingType": "permanent",
        }],
        "unityPackages": [
            package("standalonewindows", "Medium", "standard"),
            package("android", "Poor", "standard"),
            package("android", "Excellent", "impostor"),
        ],
    }))?;
    avatar.row.tags = vec![
        Tag { tag: "favourite".into(), color: None },
        Tag { tag: "cosy".into(), color: None },
    ];
    Some(avatar)
}

pub fn demo(s: &mut State) {
    let Some(avatar) = avatar() else {
        return;
    };
    let view = &mut s.features.avatarview;
    view.id = ID.to_owned();
    view.load = Load::Ready;
    view.local.time_spent = 93_600_000;
    view.local.cache = Some((48_500_000, "demo".into()));
    let figures = json!({
        "status": "complete",
        "performanceRating": "Medium",
        "fileSize": 38_200_000, "uncompressedSize": 112_000_000,
        "avatarStats": {
            "totalPolygons": 61_200, "totalTextureUsage": 92_000_000,
            "bounds": [1.4, 2.1, 0.9], "skinnedMeshCount": 6, "meshCount": 2,
            "materialSlotsUsed": 19, "boneCount": 212, "physBoneComponentCount": 7,
            "contactCount": 40, "particleTrailsEnabled": false, "lightCount": 0,
        },
    });
    view.performance = Stats {
        platforms: vec![
            (Platform::Pc, Analysis::Ready(figures)),
            (Platform::Android, Analysis::Pending),
        ],
        picked: None,
    };
    view.avatar = Some(avatar);
    view.local.owned = ["prod_demo".to_owned()].into();
    view.gallery = Gallery {
        load: Load::Ready,
        images: (1..=3).map(|i| Image::sample(&format!("file_{i}"))).collect(),
        ..Gallery::default()
    };
}

/// The panel open in the dock.
pub fn demo_open(s: &mut State) {
    s.dialog.open(Kind::Avatar, ID, "Moss Fox");
    s.side_panel_open = true;
}

/// The panel as a full page, on `tab`.
pub fn demo_wide(s: &mut State) {
    demo_open(s);
    s.ui.detail_wide = true;
}

pub fn demo_performance(s: &mut State) {
    demo_open(s);
    s.features.avatarview.tab = Tab::Performance;
}

pub fn demo_gallery(s: &mut State) {
    demo_open(s);
    s.features.avatarview.tab = Tab::Gallery;
}

pub fn demo_json(s: &mut State) {
    demo_open(s);
    s.features.avatarview.tab = Tab::Json;
}
