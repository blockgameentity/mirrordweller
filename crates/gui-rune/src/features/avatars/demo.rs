//! Made-up avatars for the demo scenes, so the page has cards and rows to draw.

use serde_json::json;
use vrcx_0_host_desktop::local_test_avatars::LocalTestAvatarOutput;

use super::model::Row;
use crate::state::State;
use crate::store::Load;

/// The demo's worn avatar.
pub const WORN: &str = "avtr_00000000-0000-4000-8000-000000000003";
const FIRST: &str = "avtr_00000000-0000-4000-8000-000000000001";

const NAMES: [&str; 14] = [
    "Moss Fox", "Night Courier", "Paper Lantern", "Tin Robot", "Sea Glass Dragon",
    "Orchard Witch", "Static Cat", "Glacier Knight", "Ember Moth", "Quiet Librarian",
    "Rooftop Pilot", "A very long avatar name that has to be cut off somewhere", "Jelly",
    "Brass Owl",
];

fn row(i: usize, name: &str) -> Option<Row> {
    let rank = ["Excellent", "Good", "Medium", "Poor", "VeryPoor"][i % 5];
    let mut packages = vec![json!({"platform": "standalonewindows", "performanceRating": rank})];
    if i.is_multiple_of(2) {
        packages.push(json!({"platform": "android", "performanceRating": "Medium"}));
    }
    if i.is_multiple_of(5) {
        packages.push(json!({"platform": "ios", "performanceRating": "Poor"}));
    }
    let tags = match i % 4 {
        0 => json!([{"tag": "favourite"}, {"tag": "cosy"}, {"tag": "events"}]),
        1 => json!([{"tag": "work", "color": "oklch(0.646 0.222 41 / 0.2)"}]),
        _ => json!([]),
    };
    Row::parse(
        &json!({
            "id": format!("avtr_00000000-0000-4000-8000-{:012}", i + 1),
            "name": name,
            "description": "Made for long evenings. Toggles for the hat, the tail and the glow.",
            "authorId": "usr_00000000-0000-4000-8000-0000000000ff",
            "authorName": "You",
            "releaseStatus": if i.is_multiple_of(3) { "public" } else { "private" },
            "version": i + 2,
            "created_at": format!("2026-0{}-11T10:00:00Z", i % 9 + 1),
            "updated_at": format!("2026-12-{:02}T18:30:00Z", 28 - i),
            "tags": ["author_tag_fox", "content_horror"],
            "styles": {"primary": "Anime", "secondary": null},
            "unityPackages": packages,
            "$tags": tags,
            "$timeSpent": (14 - i) * 4_300_000,
        }),
        false,
    )
}

pub fn demo(s: &mut State) {
    if let Some(session) = &mut s.store.session {
        session.user = json!({ "currentAvatar": WORN });
    }
    let owner = s.store.me().to_owned();
    let slice = &mut s.features.avatars;
    slice.owner = owner;
    slice.prefs_loaded = true;
    slice.has_licensed = true;
    slice.load = Load::Ready;
    slice.worn = WORN.to_owned();
    slice.rows = NAMES.iter().enumerate().filter_map(|(i, name)| row(i, name)).collect();
    super::refilter(s);
}

pub fn demo_table(s: &mut State) {
    s.features.avatars.view = super::layout::View::Table;
}

pub fn demo_purchased(s: &mut State) {
    let slice = &mut s.features.avatars;
    slice.source = super::Source::Licensed;
    slice.rows.truncate(5);
    for row in &mut slice.rows {
        row.licensed = true;
        row.author_name = "Kestrel".to_owned();
    }
    super::refilter(s);
}

pub fn demo_tags(s: &mut State) {
    super::editor::manage_tags(s, FIRST);
}

pub fn demo_content(s: &mut State) {
    super::editor::edit_content_tags(s, FIRST);
}

pub fn demo_local(s: &mut State) {
    let avatar = |name: &str, size: u64, day: u8| LocalTestAvatarOutput {
        file_name: format!("{name}.vrca"),
        name: name.to_owned(),
        size,
        modified_at: Some(format!("2026-12-{day:02}T18:30:00Z")),
    };
    s.features.avatars.local = Some(super::localtest::Local {
        load: Load::Ready,
        avatars: vec![
            avatar("Moss Fox test build", 38_200_000, 20),
            avatar("Courier", 12_400_000, 18),
            avatar("A very long local avatar name that will not fit on one line", 96_000_000, 2),
        ],
        ..Default::default()
    });
}
