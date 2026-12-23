//! A catalog, an installed theme and a background, made up, for looking at the
//! page offline.

use vrcx_0_application::profile::{CommunityThemeAuthor, CommunityThemeManifest};

use super::model;
use super::{derive, wire};
use crate::state::State;
use crate::store::Load;

fn manifest(id: &str, name: &str, description: &str, tested: &str) -> CommunityThemeManifest {
    CommunityThemeManifest {
        id: id.to_owned(),
        name: name.to_owned(),
        version: "1.2.0".to_owned(),
        author: CommunityThemeAuthor { name: "Mika".to_owned(), github: "mika".to_owned(), url: None },
        description: description.to_owned(),
        tags: vec!["dark".to_owned(), "soft".to_owned()],
        tested_with: tested.to_owned(),
        remote_assets: false,
        dark_mode: true,
        accent_mode: false,
        preview_url: String::new(),
        readme_url: String::new(),
    }
}

/// Fills the page: the catalog with one theme installed but switched off, so
/// the other demo pages keep the built-in look.
pub fn demo(s: &mut State) {
    demo_enabled(s);
    let slice = &mut s.features.themes;
    if let Some(community) = &mut slice.community {
        community.enabled = false;
    }
    slice.picked = Some(crate::themes::Source::Community);
    derive::rebuild(slice);
}

/// The same with the theme switched on.
pub fn demo_enabled(s: &mut State) {
    let slice = &mut s.features.themes;
    slice.started = true;
    slice.mode = "dark".to_owned();
    slice.catalog = vec![
        manifest("plum", "Plum Night", "Deep purple surfaces with a warm pink accent.", "1.0.0"),
        manifest("forest", "Forest", "Quiet greens. Easy on the eyes during long sessions.", "99.0.0"),
        manifest("paper", "Paper", "A light, warm theme that looks like a notebook.", "99.0.0"),
        manifest("neon", "Neon Grid", "High contrast cyan on black.", "99.0.0"),
    ];
    slice.catalog_load = Load::Ready;
    slice.downloads.insert("plum".to_owned(), 1284);
    slice.downloads.insert("forest".to_owned(), 312);
    let installed = wire::Installed {
        theme_id: "plum".to_owned(),
        theme_name: "Plum Night".to_owned(),
        version: "1.1.0".to_owned(),
        dark_mode: true,
        accent_mode: false,
    };
    slice.community = Some(wire::Community {
        revision: 1,
        enabled: true,
        installed_theme: Some(installed.clone()),
        installed_themes: vec![installed],
        installed_css_snapshot: ":root { --background: #1b1420; --foreground: #efe6f2; \
            --primary: #f08bc0; --card: #261c2d; --border: #3b2c45; --muted: #2d2235; \
            --muted-foreground: #b7a6bf; --destructive: #ff6b6b; }"
            .to_owned(),
        updates: vec![wire::Update {
            theme_id: "plum".to_owned(),
            installed_version: "1.1.0".to_owned(),
            latest_version: "1.2.0".to_owned(),
        }],
        ..wire::Community::default()
    });
    derive::rebuild(slice);
}

/// The same page looking at the background picture.
pub fn demo_background(s: &mut State) {
    demo_enabled(s);
    let slice = &mut s.features.themes;
    slice.community = None;
    slice.scrim = model::Scrim::Balanced;
    slice.background = Some(wire::Background {
        revision: 1,
        enabled: true,
        mode: "custom".to_owned(),
        provider_id: "nasa-epic".to_owned(),
        custom_source: Some(wire::Source {
            kind: "folder".to_owned(),
            paths: Vec::new(),
            folder_path: "/home/mika/Pictures/walls".to_owned(),
            rotation_interval_minutes: 45,
        }),
        snapshot: Some(wire::Snapshot {
            mode: "custom".to_owned(),
            image_path: Some("/home/mika/Pictures/walls/lake at dusk.png".to_owned()),
            image_count: Some(24),
            resolved_at: "2026-12-20T18:30:00Z".to_owned(),
            ..wire::Snapshot::default()
        }),
        error: None,
    });
    derive::rebuild(slice);
}
