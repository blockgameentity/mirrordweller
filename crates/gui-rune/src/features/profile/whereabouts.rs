//! Where they are now, and who is there with them.

use rune::{El, col, icon, row, text};
use rune_kit::Kit;
use serde_json::Value;

use super::load::location;
use super::model::{array, duration, first, flag, number, text as field};
use crate::i18n;
use crate::location::{ParsedLocation, parse_location};
use crate::state::State;
use crate::store::{Place, Presence};
use crate::ui::detail::{Guest, guest, guests};
use crate::ui::{icon_button, icons, text_link};

/// Where they are and who is with them.
pub(super) fn build(s: &State, k: &Kit) -> Option<El> {
    let tag = location(s);
    if tag.is_empty() || tag == "offline" {
        return None;
    }
    let parsed = parse_location(&tag);
    let p = &s.features.profile;
    let line = if parsed.world_id.is_empty() {
        match tag.as_str() {
            "private" => i18n::display("user_hover_card.in_private_world"),
            "traveling" => i18n::display("location.traveling"),
            other => other.to_owned(),
        }
    } else {
        let world = first(&p.instance, &["worldName"]);
        let world = p.instance.get("world").map_or(world, |w| field(w, "name"));
        if world.is_empty() { field(&p.user, "worldName").to_owned() } else { world.to_owned() }
    };
    let place = if parsed.world_id.is_empty() || line.is_empty() {
        text(line).font(k.ty.ui_medium).color(k.c.text_base).truncate()
    } else {
        let (world, title) = (parsed.world_id.clone(), line.clone());
        text_link(k, "open-world", &line, move |s, tx| {
            crate::shell::inspect(s, crate::entitydialog::Kind::World, &world, &title, tx);
        })
    };
    let mut lines = col().w_full().gap(4.0).child(
        row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(icon(&icons::MAP_PIN, 14.0).color(k.c.icon_faint))
            .child(place),
    );
    if parsed.world_id.is_empty() {
        return Some(lines);
    }
    let mut facts = vec![crate::accesstype::name(&parsed.access_type_name)];
    let users = number(&p.instance, "n_users").max(number(&p.instance, "userCount"));
    let capacity = number(&p.instance, "capacity");
    if capacity > 0 {
        facts.push(format!("{users}/{capacity}"));
    }
    if parsed.age_gate {
        // In words: it stands on the colour the person chose.
        facts.push("18+".to_owned());
    }
    if number(&p.instance, "queueSize") > 0 {
        facts.push(i18n::t("ui.worldview.queued", "{n} queued").replace("{n}", &number(&p.instance, "queueSize").to_string()));
    }
    if flag(&p.instance, "closedAt") || !field(&p.instance, "closedAt").is_empty() {
        facts.push(i18n::display("dialog.world.instances.closed"));
    }
    if owner(&p.instance, &parsed) == p.id {
        facts.push(i18n::display("dialog.user.info.instance_creator"));
    }
    facts.retain(|fact| !fact.is_empty());
    lines = lines.child(
        row()
            .w_full()
            .gap(4.0)
            .items_center()
            .children(crate::ui::location_flag(k, &tag))
            .child(text(facts.join(" · ")).font(k.ty.small).color(super::contrast::ink(s, k)).truncate())
            .child(rune::spacer())
            .children(crate::shell::can_self_invite(s, &tag).then(|| {
                let here = tag.clone();
                tool(
                    k,
                    "invite-myself",
                    &icons::LOG_IN,
                    "dialog.user.info.self_invite_tooltip",
                    "Invite Yourself",
                    move |s, _| crate::shell::self_invite(s, &here),
                )
            }))
            .child(tool(
                k,
                "reload-instance",
                &icons::REFRESH_CW,
                "dialog.user.info.refresh_instance_info",
                "Refresh instance",
                super::facts::reload_instance,
            )),
    );
    Some(lines.children(company(s, k, &tag)))
}

fn tool(
    k: &Kit,
    key: &str,
    picture: &'static rune::Icon,
    label_key: &str,
    english: &str,
    press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    let label = i18n::t(label_key, english);
    icon_button(k, key, picture, &label, false, press)
}

/// Who made the instance: its record says, or else its tag.
fn owner(instance: &Value, parsed: &ParsedLocation) -> String {
    match field(instance, "ownerId") {
        "" => parsed.user_id.clone().unwrap_or_default(),
        owner => owner.to_owned(),
    }
}

/// How long someone has been here, if their arrival was seen.
fn stayed(s: &State, id: &str, tag: &str) -> String {
    crate::shell::dwell_since(s, id, tag)
        .map(|since| duration(chrono::Utc::now().timestamp_millis() - since))
        .unwrap_or_default()
}

/// Friends in the same instance, then anyone else its record names.
fn company(s: &State, k: &Kit, tag: &str) -> Option<El> {
    let p = &s.features.profile;
    let mut here: Vec<_> = s
        .store
        .roster
        .friends
        .values()
        .filter(|friend| friend.id != p.id)
        .filter(|friend| {
            matches!(&friend.presence, Presence::InGame(Place::Instance(at)) if at == tag)
        })
        .collect();
    // The roster is a hash map, whose order changes from frame to frame.
    here.sort_by_cached_key(|friend| (friend.name.to_lowercase(), friend.id.clone()));
    let creator = owner(&p.instance, &parse_location(tag));
    let mut chips: Vec<El> = here
        .into_iter()
        .map(|friend| Guest {
            id: friend.id.clone(),
            name: friend.name.clone(),
            creator: friend.id == creator,
            note: stayed(s, &friend.id, tag),
        })
        .map(|friend| guest(s, k, format!("chip-{}", friend.id), &friend))
        .collect();
    let friends: Vec<&str> = s.store.roster.friends.keys().map(String::as_str).collect();
    let others = array(&p.instance, "users").iter().filter(|user| {
        let id = field(user, "id");
        id != p.id && !friends.contains(&id)
    });
    for user in others {
        let id = field(user, "id").to_owned();
        let someone = Guest {
            name: field(user, "displayName").to_owned(),
            creator: id == creator,
            note: stayed(s, &id, tag),
            id,
        };
        chips.push(guest(s, k, format!("company-{}", someone.id), &someone));
    }
    guests(chips).map(|line| line.key("company"))
}
