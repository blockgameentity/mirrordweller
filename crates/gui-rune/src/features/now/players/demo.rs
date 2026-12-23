//! A made-up instance for offline snapshots.

use serde_json::{Value, json};

use super::model::{Context, Moderation, Source};
use crate::features::now::info::now_ms;
use crate::state::State;
use crate::store::{Load, Place, Presence};

/// Name, trust tag, platform, status, status text, minutes here.
type Player = (&'static str, &'static str, &'static str, &'static str, &'static str, i64);

const STRANGERS: &[Player] = &[
    ("Marlow", "system_trust_veteran", "standalonewindows", "active", "exploring", 41),
    ("Quillon", "system_trust_trusted", "android", "join me", "quest user, say hi", 33),
    ("Ember Vale", "system_trust_known", "standalonewindows", "ask me", "", 27),
    ("xX_Noisy_Xx", "system_probable_troll", "android", "active", "", 22),
    ("Rin", "system_trust_basic", "ios", "active", "on my phone", 14),
    ("Somebody with a very long display name indeed", "", "standalonewindows", "busy", "do not disturb", 9),
    ("Pip", "", "android", "active", "", 3),
    ("Ozzie", "system_trust_trusted", "standalonewindows", "active", "", 1),
];

fn profile(trust: &str, platform: &str, status: &str, words: &str) -> Value {
    let mut tags = vec!["language_eng"];
    // Each rank carries the tags of the ranks below it.
    let ranks = ["system_trust_basic", "system_trust_known", "system_trust_trusted", "system_trust_veteran"];
    if let Some(rank) = ranks.iter().position(|tag| *tag == trust) {
        tags.extend(&ranks[..=rank]);
    } else if !trust.is_empty() {
        tags.push(trust);
    }
    json!({ "tags": tags, "last_platform": platform, "status": status, "statusDescription": words })
}

/// Puts me in the instance my first friends are in, with about a dozen people.
pub fn demo(s: &mut State) {
    let mut friends: Vec<_> = s.store.roster.friends.values().collect();
    friends.sort_by(|a, b| a.id.cmp(&b.id));
    let Some(location) = friends.iter().find_map(|friend| match &friend.presence {
        Presence::InGame(Place::Instance(tag)) => Some(tag.clone()),
        _ => None,
    }) else {
        return;
    };
    let here: Vec<(String, String)> = friends
        .iter()
        .filter(|friend| friend.instance() == Some(location.as_str()))
        .map(|friend| (friend.id.clone(), friend.name.clone()))
        .collect();
    let me = s.store.me().to_owned();
    if let Some(session) = &mut s.store.session {
        session.user = profile("system_trust_known", "standalonewindows", "active", "");
        session.user["displayName"] = json!(session.display_name);
    }
    let now = now_ms();
    let joined = |minutes: i64| now - minutes * 60_000;
    let players = &mut s.features.now.players;
    players.profiles.insert(me.clone(), profile("system_trust_known", "standalonewindows", "active", ""));
    let mut sources = vec![Source { user_id: me, name: "You".into(), joined_ms: joined(46) }];
    for (index, (id, name)) in here.iter().enumerate() {
        let trust = ["system_trust_veteran", "system_trust_trusted", "system_trust_known"][index % 3];
        let platform = ["standalonewindows", "android", "standalonewindows"][index % 3];
        let mut record = profile(trust, platform, "join me", "music worlds tonight");
        if index == 0 {
            record["ageVerificationStatus"] = json!("18+");
            record["note"] = json!("Met at the Pug");
            record["bioLinks"] = json!(["https://example.com/a", "https://example.com/b"]);
        }
        players.profiles.insert(id.clone(), record);
        sources.push(Source { user_id: id.clone(), name: name.clone(), joined_ms: joined(44 - index as i64 * 7) });
    }
    for (index, (name, trust, platform, status, words, minutes)) in STRANGERS.iter().enumerate() {
        let id = format!("usr_00000000-0000-4000-9000-{index:012}");
        players.profiles.insert(id.clone(), profile(trust, platform, status, words));
        if *name == "xX_Noisy_Xx" {
            players.moderation.insert(id.clone(), Moderation { block: true, mute: false });
        }
        sources.push(Source { user_id: id, name: (*name).into(), joined_ms: joined(*minutes) });
    }
    players.location.clone_from(&location);
    players.players = sources;
    players.context = Context { facts_known: true, ..Context::default() };
    players.load = Load::Ready;
    s.features.now.live.game_running = true;
    s.features.now.live.location = location;
    s.features.now.live.started_at = joined(46).to_string();
    // And one who is somewhere private, for the short rows among favorites.
    let private = s.store.roster.friends.values().filter(|f| f.presence == Presence::InGame(Place::Private));
    if let Some(id) = private.map(|f| f.id.clone()).min() {
        s.store.favorites.friend_ids.push(id);
    }
    if let Some((id, _)) = here.get(1) {
        s.store.favorites.friend_ids.push(id.clone());
    }
    super::demo_looks::fill(s);
}
