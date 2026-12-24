//! Where they are now, and who is there with them.

use rune::{El, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde_json::Value;

use super::load::location;
use super::model::{array, duration, first, flag, number, text as field};
use crate::i18n;
use crate::location::{ParsedLocation, parse_location};
use crate::state::State;
use crate::store::{Place, Presence};
use crate::ui::icons;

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
    let mut lines = col().w_full().gap(4.0).child(
        row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(icon(&icons::MAP_PIN, 14.0).color(k.c.icon_faint))
            .child(text(line).font(k.ty.ui_medium).color(k.c.text_base).truncate()),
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
    let history = tag.clone();
    lines = lines.child(
        row()
            .w_full()
            .gap(4.0)
            .items_center()
            .child(text(facts.join(" · ")).font(k.ty.small).color(super::contrast::ink(s, k)).truncate())
            .child(rune::spacer())
            .child(tool(k, "open-world", &icons::GLOBE, "ui.profile.open_world", "Open world", {
                let world = parsed.world_id.clone();
                move |s, tx| {
                    crate::shell::inspect(s, crate::entitydialog::Kind::World, &world, "", tx);
                }
            }))
            .child(tool(k, "launch", &icons::ROCKET, "ui.profile.join", "Join", move |s, tx| {
                crate::features::invites::launch(s, &history, tx);
            }))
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
    rune_kit::IconButton::new(picture)
        .label(label.clone())
        .help(label)
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}

/// Who made the instance: its record says, or else its tag.
fn owner(instance: &Value, parsed: &ParsedLocation) -> String {
    match field(instance, "ownerId") {
        "" => parsed.user_id.clone().unwrap_or_default(),
        owner => owner.to_owned(),
    }
}

/// What to say beside someone here: that they made the room, and since when.
fn note(s: &State, id: &str, tag: &str, creator: &str) -> String {
    let made = (id == creator).then(|| i18n::display("dialog.user.info.instance_creator"));
    let stayed = crate::shell::dwell_since(s, id, tag)
        .map(|since| duration(chrono::Utc::now().timestamp_millis() - since));
    made.into_iter().chain(stayed).collect::<Vec<_>>().join(" \u{b7} ")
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
    let noted = |id: &str, chip: El| {
        let note = note(s, id, tag, &creator);
        if note.is_empty() {
            return chip;
        }
        let note = text(note).font(k.ty.small).color(super::contrast::ink(s, k));
        row().key(format!("here-{id}")).items_center().gap(4.0).child(chip).child(note)
    };
    let mut chips: Vec<El> = here
        .into_iter()
        .map(|friend| noted(&friend.id, crate::ui::person_chip(s, k, friend)))
        .collect();
    let friends: Vec<&str> = s.store.roster.friends.keys().map(String::as_str).collect();
    let others = array(&p.instance, "users").iter().filter(|user| {
        let id = field(user, "id");
        id != p.id && !friends.contains(&id)
    });
    for user in others {
        let (id, who) = (field(user, "id").to_owned(), field(user, "displayName").to_owned());
        let title = who.clone();
        let chip = Button::new(who)
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press_tx(move |s: &mut State, tx| {
                crate::shell::inspect(s, crate::entitydialog::Kind::User, &id, &title, tx);
            })
            .build(k)
            .key(format!("company-{}", field(user, "id")));
        chips.push(noted(field(user, "id"), chip));
    }
    (!chips.is_empty()).then(|| row().key("company").w_full().flex_wrap().items_center().gap(4.0).children(chips))
}
