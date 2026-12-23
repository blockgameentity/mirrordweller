//! Made-up pictures for offline snapshots. Nothing is read from disk.

use std::sync::Arc;

use vrcx_0_core::screenshots::{
    ScreenshotFacet, ScreenshotFolderInfo, ScreenshotFolderTree, ScreenshotLibraryImage,
    ScreenshotMetadata,
};

use super::model;
use crate::state::State;

const ROOT: &str = "/demo/VRChat";
const WORLDS: [(&str, &str); 3] = [
    ("wrld_00000000-0000-4000-8000-000000000001", "The Great Pug"),
    ("wrld_00000000-0000-4000-8000-000000000002", "Midnight Rooftop"),
    ("wrld_00000000-0000-4000-8000-000000000003", "Quiet Library"),
];
const PEOPLE: [&str; 5] = ["Miru", "Kestrel", "Oda", "Nim", "Tavi"];

/// A made-up scene: sky, sun and two hills, different for each `seed`.
pub fn picture(seed: u32, width: u32, height: u32) -> rune::Image {
    let hue = |shift: u32| {
        let turn = (seed.wrapping_mul(67) + shift) % 360;
        let part = |offset: u32| {
            let angle = ((turn + offset) % 360) as f32 / 360.0 * std::f32::consts::TAU;
            (120.0 + 90.0 * angle.sin()) as u8
        };
        [part(0), part(120), part(240)]
    };
    let (sky, sun, hill, near) = (hue(0), hue(50), hue(160), hue(200));
    let (w, h) = (width as f32, height as f32);
    let mut bytes = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (fx, fy) = (x as f32 / w, y as f32 / h);
            let phase = seed as f32;
            let color = if fy > 0.78 + 0.08 * (fx * 7.0 + phase).sin() {
                near.map(|part| part / 3)
            } else if fy > 0.55 + 0.12 * (fx * 4.0 + phase * 1.7).sin() {
                hill.map(|part| part / 2)
            } else if (fx - 0.2 - (seed % 6) as f32 * 0.11).hypot((fy - 0.3) * h / w) < 0.07 {
                sun.map(|part| part.saturating_add(60))
            } else {
                sky.map(|part| (f32::from(part) * (0.55 + fy * 0.6)).min(255.0) as u8)
            };
            bytes.extend_from_slice(&[color[0], color[1], color[2], 255]);
        }
    }
    rune::ImageCache::new(Arc::new(|| {})).rgba(width, height, bytes)
}

fn shot(at: usize, now: i64) -> ScreenshotLibraryImage {
    let age = [0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 3, 3, 3, 3, 3, 40, 40, 41, 41, 75, 75, 75, 75];
    let taken = now - age[at % age.len()] * 86_400_000 - at as i64 * 540_000;
    let (world_id, world) = WORLDS[(at / 5) % WORLDS.len()];
    let players = PEOPLE[..1 + at % PEOPLE.len()]
        .iter()
        .enumerate()
        .map(|(index, name)| {
            serde_json::json!({
                "id": format!("usr_00000000-0000-4000-8000-{index:012}"),
                "displayName": name,
            })
        })
        .collect::<Vec<_>>();
    let metadata: Option<ScreenshotMetadata> = serde_json::from_value(serde_json::json!({
        "application": "VRCX",
        "version": 1,
        "author": { "id": "usr_00000000-0000-4000-8000-0000000000ff", "displayName": "You" },
        "world": { "id": world_id, "name": world, "instanceId": "12345~region(eu)" },
        "players": players,
    }))
    .ok();
    let file_name = format!("VRChat_demo_{at:02}_1920x1080.png");
    ScreenshotLibraryImage {
        path: format!("{ROOT}/2026-12/{file_name}"),
        folder_path: format!("{ROOT}/2026-12"),
        file_name,
        size_bytes: 2_400_000 + at as i64 * 13_000,
        modified_at: taken,
        created_at: Some(taken),
        width: Some(1920),
        height: Some(1080),
        world_id: Some(world_id.to_owned()),
        world_name: Some(world.to_owned()),
        captured_at: None,
        captured_at_ms: taken,
        metadata,
        error: None,
    }
}

fn folder(path: &str, parent: Option<&str>, name: &str, count: u32) -> ScreenshotFolderInfo {
    ScreenshotFolderInfo {
        path: path.to_owned(),
        parent_path: parent.map(str::to_owned),
        name: name.to_owned(),
        image_count: count,
        total_image_count: count,
        latest_modified_at: None,
    }
}

/// Fills the screenshots page with a timeline of made-up pictures.
pub fn demo(s: &mut State) {
    let now = chrono::Utc::now().timestamp_millis();
    let shots: Vec<ScreenshotLibraryImage> = (0..24).map(|at| shot(at, now)).collect();
    let media = &mut s.features.media;
    for (at, shot) in shots.iter().enumerate() {
        let image = picture(at as u32, 320, 180);
        media.pictures.insert(&shot.path, shot.modified_at, image.clone());
        media.pictures.insert(&shot.path, 0, image);
    }
    let library = &mut media.library;
    library.prefs_loaded = true;
    library.folder = model::TIMELINE.to_owned();
    library.tree = Some(Arc::new(ScreenshotFolderTree {
        root_path: ROOT.to_owned(),
        folders: vec![
            ScreenshotFolderInfo { total_image_count: 24, ..folder(ROOT, None, "VRChat", 2) },
            folder(&format!("{ROOT}/2026-12"), Some(ROOT), "2026-12", 16),
            folder(&format!("{ROOT}/2026-11"), Some(ROOT), "2026-11", 4),
            folder(&format!("{ROOT}/Emoji"), Some(ROOT), "Emoji", 2),
        ],
    }));
    library.tree_load = crate::store::Load::Ready;
    library.images_load = crate::store::Load::Ready;
    library.favorites.paths = Arc::new([shots[1].path.clone()].into_iter().collect());
    library.favorites.images = Arc::new(vec![shots[1].clone()]);
    let facet = |id: String, name: &str, count: i64, cover: usize| ScreenshotFacet {
        id,
        name: name.to_owned(),
        count,
        last_captured_at_ms: now,
        cover_path: shots[cover].path.clone(),
    };
    library.worlds = Arc::new(
        WORLDS.iter().enumerate().map(|(at, (id, name))| facet((*id).into(), name, 8, at * 5)).collect(),
    );
    library.people = Arc::new(
        PEOPLE
            .iter()
            .enumerate()
            .map(|(at, name)| {
                facet(format!("usr_00000000-0000-4000-8000-{at:012}"), name, 20 - at as i64, at)
            })
            .collect(),
    );
    library.images = Arc::new(shots);
    super::refresh(s);
}

/// The first picture opened, for the `demo-screenshot-viewer` scene.
pub fn demo_viewer(s: &mut State) {
    let Some(shot) = s.features.media.grid.shown.first().cloned() else { return };
    s.features.media.library.mode = super::state::Mode::Detail;
    super::detail_load::load(s, &shot.path);
    let meta = serde_json::to_value(&shot.metadata).unwrap_or_default();
    let detail = &mut s.features.media.detail;
    let file = serde_json::json!({"filePath": shot.path, "resolution": "3840x2160", "fileSizeBytes": 4_812_000});
    detail.meta = Some(Arc::new(super::detail_load::parse(&meta, &file)));
    detail.loading = false;
}
