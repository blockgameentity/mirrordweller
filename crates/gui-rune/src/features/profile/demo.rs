//! Made-up profile rows, so an offline snapshot shows the panel in use. It goes
//! on top of `crate::demo::fill`, whose friend Miru it opens.

use serde_json::{Value, json};

use super::activity::Activity;
use super::lists::Tab;
use super::demo_pictures::{self as art, BANNER, FACE, PLATE};
use super::model::{Slice, Stats};
use crate::entitydialog::Kind;
use crate::state::State;
use crate::store::Load;

const MIRU: &str = "usr_00000000-0000-4000-8000-000000000000";
const WORLDS: [(&str, &str); 3] = [
    ("The Great Pug", "owlboy"),
    ("Midnight Rooftop", "Miru"),
    ("Quiet Library", "Miru"),
];

fn user() -> Value {
    json!({
        "id": MIRU, "displayName": "Miru", "username": "miru", "pronouns": "she／her",
        "status": "join me", "statusDescription": "【live】 music worlds tonight！", "state": "online",
        "userIcon": FACE, "nameplateEffect": "inv_plate",
        "bio": "【Worlds】 I build quiet places to listen in．\nAsk me about synths！\n\nEU evenings.",
        "bioLinks": ["https://www.instagram.com/miru", "https://discord.gg/miru",
            "https://example.org/miru"],
        "tags": ["system_trust_veteran", "language_eng", "language_jpn", "language_deu"],
        "date_joined": "2019-07-14", "last_platform": "standalonewindows",
        "last_activity": "2026-12-22T17:40:00.000Z", "ageVerificationStatus": "18+",
        "allowAvatarCopying": true, "friendNumber": 7, "note": "Plays bass.",
        "bannerType": "custom", "bannerUrl": BANNER,
        "backgroundType": "gradient", "backgroundGradientTop": "#ffffff",
        "backgroundGradientBottom": "#ffe14d",
        "pastDisplayNames": [{ "displayName": "miru_makes", "updated_at": "2023-02-01" }],
        "badges": [
            { "badgeName": "Early Supporter", "showcased": true,
              "badgeDescription": "Supported VRChat in its first year.",
              "badgeImageUrl": "https://example.org/badge-1.png" },
            { "badgeName": "World Builder", "showcased": false,
              "badgeDescription": "Published a world.",
              "badgeImageUrl": "https://example.org/badge-2.png" },
        ],
    })
}

fn worlds() -> Vec<Value> {
    WORLDS
        .iter()
        .enumerate()
        .map(|(i, (name, author))| {
            json!({
                "id": format!("wrld_00000000-0000-4000-8000-{:012}", i + 1), "name": name,
                "authorName": author, "occupants": ([24, 7, 0][i]), "releaseStatus": "public",
                "$favoriteGroupKey": "worlds1",
            })
        })
        .collect()
}

fn lists(slice: &mut Slice, friends: &[(String, String)]) {
    let mutual = friends
        .iter()
        .map(|(id, name)| json!({ "id": id, "displayName": name }))
        .collect();
    let groups = [("Pug Regulars", 812, MIRU), ("Synth Club", 143, "usr_x"), ("Night Owls", 57, "")]
        .iter()
        .enumerate()
        .map(|(i, (name, members, owner))| {
            json!({
                "groupId": format!("grp_{i}"), "name": name, "memberCount": members,
                "ownerId": owner, "mutualGroup": i == 1, "isRepresenting": i == 0,
            })
        })
        .collect();
    let avatars = ["Fox in a hoodie", "Paper moth"]
        .iter()
        .map(|name| json!({ "name": name, "authorName": "Miru", "releaseStatus": "public" }))
        .collect();
    let lists = &mut slice.lists;
    lists.set(Tab::Mutual, Load::Ready, mutual);
    lists.set(Tab::Groups, Load::Ready, groups);
    lists.set(Tab::Worlds, Load::Ready, worlds()[1..].to_vec());
    lists.set(Tab::FavoriteWorlds, Load::Ready, worlds());
    lists.set(Tab::Avatars, Load::Ready, avatars);
    lists.favorite_groups =
        vec![json!({ "name": "worlds1", "displayName": "Chill", "visibility": "public" })];
}

/// Busy in the evenings, more so at the weekend; `shift` moves the peak.
fn week(shift: usize) -> (Vec<f64>, Vec<f64>) {
    let raw: Vec<f64> = (0..168)
        .map(|index| {
            let (day, hour) = (index / 24, index % 24);
            let distance = (hour + 24 - 21 - shift) % 24;
            let near = 4usize.saturating_sub(distance.min(24 - distance));
            let weekend = if day == 0 || day >= 5 { 3 } else { 2 };
            (near * weekend * 9) as f64
        })
        .collect();
    let most = raw.iter().copied().fold(1.0, f64::max);
    let shade = raw.iter().map(|minutes| minutes / most).collect();
    (raw, shade)
}

fn activity() -> Activity {
    let (raw, shade) = week(0);
    let (both_raw, both_shade) = week(1);
    Activity {
        load: Load::Ready,
        view: json!({
            "rawBuckets": raw, "normalizedBuckets": shade, "peakDayIndex": 5,
            "peakHourStart": 20, "peakHourEnd": 23, "filteredEventCount": 342,
            "hasAnyData": true,
        }),
        overlap_load: Load::Ready,
        overlap: json!({
            "rawBuckets": both_raw, "normalizedBuckets": both_shade, "overlapPercent": 41,
            "bestDayIndex": 6, "bestHourStart": 21, "bestHourEnd": 23, "hasOverlapData": true,
        }),
        ..Activity::default()
    }
}

fn history(slice: &mut Slice, here: &str) {
    let at = |hour: u32| format!("2026-12-21T{hour:02}:10:00.000Z");
    slice.feed.load = Load::Ready;
    slice.feed.rows = vec![
        json!({ "type": "GPS", "created_at": at(20), "location": here,
                "worldName": "The Great Pug" }),
        json!({ "type": "Status", "created_at": at(19), "status": "join me",
                "statusDescription": "music worlds tonight" }),
        json!({ "type": "Avatar", "created_at": at(17), "avatarName": "Paper moth" }),
        json!({ "type": "Online", "created_at": at(16), "location": "private" }),
    ];
    slice.history.load = Load::Ready;
    slice.history.rows = [(21, 5_400_000), (18, 1_260_000), (13, 9_000_000)]
        .iter()
        .map(|&(hour, time)| {
            json!({ "createdAt": at(hour), "location": here, "time": time,
                    "worldName": "The Great Pug" })
        })
        .collect();
}

fn stats() -> Stats {
    Stats {
        time_spent_ms: 205_200_000,
        join_count: 63,
        last_seen: "2026-12-22T17:12:00.000Z".into(),
        friended_at: "2024-03-02T19:00:00.000Z".into(),
        relationship: vec![("Friend".into(), "2024-03-02T19:00:00.000Z".into())],
        ..Stats::default()
    }
}

/// The background is deliberately near white and yellow, the hardest to read on.
/// Opens Miru's profile in the dock; set `s.ui.detail_wide` for the full page.
pub fn demo(s: &mut State) {
    let here = s.store.roster.friends.get(MIRU).and_then(|f| f.instance()).map(str::to_owned);
    let here = here.unwrap_or_default();
    let mut friends: Vec<(String, String)> = s
        .store
        .roster
        .friends
        .values()
        .filter(|f| f.id != MIRU && f.instance().is_some())
        .map(|f| (f.id.clone(), f.name.clone()))
        .collect();
    friends.sort();

    let mut slice = Slice {
        id: MIRU.into(),
        load: Load::Ready,
        user: user(),
        memo: "Met at the Pug quiz. Likes puzzle worlds.".into(),
        stats: stats(),
        instance: json!({
            "world": { "name": "The Great Pug" }, "userCount": 24, "capacity": 40,
            "users": [{ "id": "usr_stranger", "displayName": "Pip" }],
        }),
        instance_location: here.clone(),
        represented: json!({
            "isRepresenting": true, "groupId": "grp_0", "name": "Pug Regulars",
            "ownerId": MIRU, "memberCount": 812,
        }),
        avatar_info: json!({ "avatarName": "Fox in a hoodie", "ownerId": MIRU }),
        activity: activity(),
        local: art::all(),
        decorations: [(
            "inv_plate".to_owned(),
            json!({ "metadata": { "assets": [{ "type": "base", "url": PLATE }] } }),
        )]
        .into(),
        ..Slice::default()
    };
    lists(&mut slice, &friends);
    history(&mut slice, &here);
    s.features.profile = slice;

    let online_since = chrono::Utc::now().timestamp_millis() - 8_100_000;
    if let Some(miru) = s.store.roster.friends.get_mut(MIRU) {
        miru.online_since = Some(online_since);
    }
    s.dialog.open(Kind::User, MIRU, "Miru");
    s.side_panel_open = true;
}
