//! Made-up visits and entries for offline snapshots and tests.

use chrono::{Duration, SecondsFormat, Utc};
use vrcx_0_application_game::{
    GameLogSessionDto, GameLogSessionEventDto, GameLogSessionMemberDto,
    GameLogSessionPlayerDurationRowDto,
};
use vrcx_0_contracts::game_log_query::GameLogRowOutput;

use super::model;
use crate::state::State;
use crate::store::Load;

const PUG: &str = "wrld_00000000-0000-4000-8000-000000000001";
const ROOFTOP: &str = "wrld_00000000-0000-4000-8000-000000000002";
const LIBRARY: &str = "wrld_00000000-0000-4000-8000-000000000003";
const CLOSED: &str = "wrld_00000000-0000-4000-8000-000000000002:4321";
const NAMES: [&str; 6] = ["Miru", "Kestrel", "Oda", "Nim", "Tavi", "A stranger"];

fn user(index: usize) -> String {
    // The last name is somebody who is not a friend.
    let index = if index == 5 { 900 } else { index };
    format!("usr_00000000-0000-4000-8000-{index:012}")
}

fn ago(minutes: i64) -> String {
    (Utc::now() - Duration::minutes(minutes)).to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn event(kind: &str, minutes: i64, who: Option<usize>) -> GameLogSessionEventDto {
    GameLogSessionEventDto {
        type_: kind.to_owned(),
        created_at: ago(minutes),
        row_id: None,
        user_id: who.map(user),
        display_name: who.map(|who| NAMES[who].to_owned()),
        location: None,
        video_url: None,
        video_name: None,
        video_id: None,
        play_count: None,
        is_favorite: None,
        count: None,
        members: None,
    }
}

fn video(minutes: i64, title: &str, who: usize, plays: i64) -> GameLogSessionEventDto {
    GameLogSessionEventDto {
        video_url: Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_owned()),
        video_name: Some(title.to_owned()),
        play_count: Some(plays),
        ..event("VideoPlay", minutes, Some(who))
    }
}

fn group(kind: &str, minutes: i64, who: &[usize]) -> GameLogSessionEventDto {
    let members = who
        .iter()
        .map(|&who| GameLogSessionMemberDto {
            display_name: NAMES[who].to_owned(),
            user_id: user(who),
            created_at: ago(minutes),
            is_favorite: false,
        })
        .collect();
    GameLogSessionEventDto {
        count: Some(who.len() as i64),
        members: Some(members),
        ..event(kind, minutes, None)
    }
}

fn visit(
    started: i64,
    lasted: Option<i64>,
    world: (&str, &str),
    tags: &str,
    events: Vec<GameLogSessionEventDto>,
) -> GameLogSessionDto {
    let spent = lasted.unwrap_or(started);
    GameLogSessionDto {
        id: Some(started),
        created_at: ago(started),
        location: format!("{}:{}{tags}", world.0, 10_000 + started),
        world_id: world.0.to_owned(),
        world_name: world.1.to_owned(),
        group_name: String::new(),
        duration: lasted.map(|minutes| minutes * 60_000),
        player_duration_rows: (0..6)
            .map(|who| GameLogSessionPlayerDurationRowDto {
                display_name: NAMES[who].to_owned(),
                user_id: user(who),
                time: (spent - who as i64 * 3).max(1) * 60_000,
            })
            .collect(),
        remote: false,
        events,
    }
}

fn visits() -> Vec<GameLogSessionDto> {
    let owner = user(0);
    let now = visit(
        48,
        None,
        (PUG, "The Great Pug"),
        &format!("~hidden({owner})~region(use)"),
        vec![
            group("JoinGroup", 47, &[0, 1, 5]),
            video(40, "Night drive mix — two hours of synth and rain", 1, 1),
            event("OnPlayerJoined", 31, Some(2)),
            video(22, "Lo-fi for drawing", 0, 3),
            event("OnPlayerLeft", 12, Some(5)),
            event("OnPlayerJoined", 4, Some(3)),
        ],
    );
    let earlier = visit(
        210,
        Some(95),
        (ROOFTOP, "Midnight Rooftop"),
        &format!("~friends({owner})~region(eu)"),
        vec![
            event("OnPlayerJoined", 205, Some(3)),
            event("OnPlayerJoined", 190, Some(4)),
            event("OnPlayerLeft", 130, Some(3)),
            group("LeftGroup", 116, &[4, 5]),
        ],
    );
    let other = GameLogSessionDto {
        remote: true,
        player_duration_rows: Vec::new(),
        ..visit(
            1560,
            Some(30),
            (LIBRARY, "Quiet Library with a very long world name that has to be cut off"),
            "~private(usr_x)~region(jp)",
            Vec::new(),
        )
    };
    let public = visit(
        1700,
        Some(64),
        (PUG, "The Great Pug"),
        "~region(us)",
        (0..9).map(|i| video(1690 - i * 6, &format!("Karaoke request {}", i + 1), 2, 1)).collect(),
    );
    let group = "grp_00000000-0000-4000-8000-000000000001";
    let closed = GameLogSessionDto {
        group_name: "Night Owls".to_owned(),
        location: CLOSED.to_owned() + "~group(" + group + ")~groupAccessType(plus)~region(eu)",
        ..earlier
    };
    vec![now, closed, other, public]
}

fn rows() -> Vec<GameLogRowOutput> {
    let mut rows = Vec::new();
    let kinds = [
        "Location",
        "OnPlayerJoined",
        "OnPlayerJoined",
        "PortalSpawn",
        "VideoPlay",
        "OnPlayerLeft",
        "Event",
        "External",
        "StringLoad",
        "ImageLoad",
    ];
    for i in 0..47_i64 {
        let kind = kinds[i as usize % kinds.len()];
        let who = i as usize % NAMES.len();
        let person = matches!(kind, "OnPlayerJoined" | "OnPlayerLeft" | "PortalSpawn" | "VideoPlay");
        let mut row = GameLogRowOutput {
            row_id: 1000 - i,
            created_at: ago(5 + i * 37),
            r#type: kind.to_owned(),
            display_name: person.then(|| NAMES[who].to_owned()),
            user_id: person.then(|| user(who)),
            ..GameLogRowOutput::default()
        };
        match kind {
            "Location" | "PortalSpawn" => {
                row.location = Some(format!("{ROOFTOP}:{}~region(eu)", 100 + i));
                row.world_id = Some(ROOFTOP.to_owned());
                row.world_name = Some("Midnight Rooftop".to_owned());
            }
            "VideoPlay" => {
                row.video_url = Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_owned());
                row.video_name = Some("Lo-fi for drawing".to_owned());
            }
            "Event" => row.data = Some("The instance will close in 5 minutes".to_owned()),
            "External" => row.message = Some("Avatar thumbnail cache cleared".to_owned()),
            "StringLoad" | "ImageLoad" => {
                row.resource_url = Some("https://example.com/world/board.json".to_owned());
            }
            _ => {}
        }
        rows.push(row);
    }
    rows
}

/// Fills the page as if both queries had answered.
pub fn demo(s: &mut State) {
    let me = s.store.me().to_owned();
    let favorites = s.store.favorites.revision;
    let slice = &mut s.features.sessions;
    slice.load = Load::Ready;
    slice.data = Load::Ready;
    slice.owner = me;
    slice.favorites_seen = favorites;
    slice.limit = 20;
    slice.sessions = visits();
    s.store.closed.learn(&serde_json::json!({ "location": CLOSED, "closedAt": "2026-01-01" }));
    slice.rows = rows();
    model::sort_rows(&mut slice.rows, false, true);
    slice.revision += 1;
}

/// [`demo`] with the table on screen.
pub fn demo_table(s: &mut State) {
    demo(s);
    s.features.sessions.prefs.view = super::prefs::View::Table;
}
