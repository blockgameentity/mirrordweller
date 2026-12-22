//! The top of a profile: who, how they are, where they are and what to do.

use rune::{El, SurfaceFit, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde_json::Value;

use super::load::{is_friend, is_me, location};
use super::model::{Trust, array, banner, first, flag, number, picture, text as field};
use super::{actions, menu};
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::store::{Friend, Place, Presence};
use crate::ui::{icons, status_color};

/// One line about where a friend is.
pub(super) fn friend_whereabouts(friend: &Friend) -> String {
    let status = friend.status_text.as_str();
    match &friend.presence {
        Presence::Offline => i18n::t("ui.profile.offline", "Offline"),
        Presence::Website => i18n::t("ui.profile.website", "Active on the website"),
        Presence::InGame(Place::Private) => i18n::t("ui.profile.private", "In a private world"),
        Presence::InGame(Place::Traveling) => i18n::t("ui.profile.traveling", "Traveling"),
        Presence::InGame(_) => status.to_owned(),
    }
}

/// Their status word, or "offline" when they are not about.
pub(super) fn status(s: &State) -> String {
    let p = &s.features.profile;
    if let Some(friend) = s.store.roster.friends.get(&p.id) {
        return match friend.presence {
            Presence::Offline => "offline".to_owned(),
            _ => friend.status.clone(),
        };
    }
    if field(&p.user, "state") == "offline" {
        return "offline".to_owned();
    }
    field(&p.user, "status").to_owned()
}

pub(super) fn name(s: &State) -> String {
    let p = &s.features.profile;
    let found = first(&p.user, &["displayName", "username"]);
    if !found.is_empty() {
        return found.to_owned();
    }
    s.dialog.active.as_ref().map(|active| active.title.clone()).unwrap_or_default()
}

pub(super) fn trust_label(rank: &str) -> String {
    let key = match rank {
        "veteran" => "trusted_user",
        "trusted" => "known_user",
        "known" => "user",
        "basic" => "new_user",
        _ => "visitor",
    };
    i18n::display(&format!("view.settings.appearance.user_colors.trust_levels.{key}"))
}

fn trust_color(s: &State, trust: Trust) -> rune::Color {
    let key = trust.colour_key();
    let custom = s.features.profile.prefs.trust_colors.get(key).and_then(Value::as_str);
    let hex = custom.map(str::to_owned).or_else(|| {
        crate::trust::TRUST_COLORS.iter().find(|c| c.key == key).map(|c| c.default.to_owned())
    });
    let value = hex.and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok());
    value.map_or_else(|| status_color(""), crate::ui::kit::rgb)
}

/// The picture of a worn decoration, when it is shown and has arrived.
fn decoration(s: &State, slot: &str, shown: bool, size: f32) -> Option<rune::Pixels> {
    let p = &s.features.profile;
    let id = shown.then(|| field(&p.user, slot)).filter(|id| !id.is_empty())?;
    let item = p.decorations.get(id)?;
    let assets = item.get("metadata").map(|m| array(m, "assets")).unwrap_or_default();
    let url = ["base", "mainAnimation"].iter().find_map(|kind| {
        assets.iter().find(|a| field(a, "type") == *kind).map(|a| field(a, "url"))
    })?;
    s.ui.images.get(&s.backend, url, size)
}

fn portrait(s: &State, k: &Kit, name: &str) -> El {
    let p = &s.features.profile;
    let url = picture(&p.user);
    let face = match s.ui.images.get(&s.backend, url, 64.0) {
        Some(pixels) => el().size(64.0, 64.0).radius(32.0).pixels_fit(&pixels, SurfaceFit::Fill),
        None => el().size(64.0, 64.0).radius(32.0).fill(k.c.surface_raised).center().child(
            text(name.chars().next().unwrap_or('?').to_uppercase().to_string())
                .font(k.ty.body_medium)
                .color(k.c.text_muted),
        ),
    };
    let frame = decoration(s, "iconFrame", p.prefs.frame, 80.0).map(|pixels| {
        el().pin(Some(-8.0), Some(-8.0), None, None)
            .size(80.0, 80.0)
            .pixels_fit(&pixels, SurfaceFit::Fit)
    });
    let dot = el()
        .pin(None, None, Some(0.0), Some(0.0))
        .size(16.0, 16.0)
        .radius(8.0)
        .fill(status_color(&status(s)))
        .border(3.0, k.c.page);
    let url = url.to_owned();
    el().key("portrait")
        .role("button")
        .label(i18n::display("dialog.user.action.open_user_icon"))
        .size(64.0, 64.0)
        
        .on_press_tx(move |s: &mut State, tx| actions::open_link(s, tx, &url))
        .child(face)
        .children(frame)
        .child(dot)
}

fn banner_block(s: &State, k: &Kit, wide: bool) -> Option<El> {
    let p = &s.features.profile;
    let height = if wide { 180.0 } else { 100.0 };
    let url = banner(&p.user);
    let colour = (field(&p.user, "bannerType") == "color")
        .then(|| u32::from_str_radix(field(&p.user, "bannerColor").trim_start_matches('#'), 16).ok())
        .flatten();
    let picture = s.ui.images.get(&s.backend, url, 512.0);
    if url.is_empty() && colour.is_none() {
        return None;
    }
    let base = el().key("banner").w_full().h(height).clip_rounded(10.0);
    let base = match (picture, colour) {
        (Some(pixels), _) => {
            base.child(el().w_full().h(height).pixels_fit(&pixels, SurfaceFit::Fill))
        }
        (None, Some(value)) => base.fill(crate::ui::kit::rgb(value)),
        (None, None) => base.fill(k.c.surface_raised),
    };
    let effect = decoration(s, "profileEffect", p.prefs.effect, 512.0).map(|pixels| {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .pixels_fit(&pixels, SurfaceFit::Fill)
    });
    Some(base.children(effect))
}

/// The names a person may go by here: trust, flags, relationship.
fn tags(s: &State, k: &Kit) -> El {
    let p = &s.features.profile;
    let trust = Trust::of(&p.user);
    let tag = |label: String, color: rune::Color| {
        row()
            .h(20.0)
            .px(8.0)
            .items_center()
            .radius(10.0)
            .border(1.0, k.c.border_muted)
            .child(text(label).font(k.ty.small).color(color))
    };
    let mut tags = vec![tag(trust_label(trust.rank), trust_color(s, trust))];
    if trust.moderator {
        tags.push(tag(i18n::display("dialog.user.label.moderator"), k.c.text_base));
    }
    if trust.troll {
        let label = i18n::display("view.settings.appearance.user_colors.trust_levels.nuisance");
        tags.push(tag(label, k.c.danger.icon));
    }
    if trust.probable_troll {
        tags.push(tag(i18n::display("view.favorite.avatars.almost_nuisance"), k.c.danger.icon));
    }
    if let Some(label) = p.user.get("$customTag").and_then(Value::as_str).filter(|t| !t.is_empty()) {
        tags.push(tag(label.to_owned(), k.c.text_base));
    }
    if !is_me(s) {
        let request = actions::request_state(&p.user);
        let relation = [
            (is_friend(s), "ui.profile.friend", "Friend"),
            (!is_friend(s) && request.incoming, "ui.profile.request_received", "Sent you a request"),
            (!is_friend(s) && request.outgoing, "ui.profile.request_sent", "Request sent"),
            (p.mods.block, "ui.profile.blocked", "Blocked"),
            (p.mods.mute, "ui.profile.muted", "Muted"),
            (p.mods.hide_avatar, "ui.profile.avatar_hidden", "Avatar hidden"),
            (p.mods.show_avatar, "ui.profile.avatar_shown", "Avatar always shown"),
            (p.mods.interact_off, "ui.profile.interaction_off", "Interaction off"),
            (p.mods.mute_chat, "ui.profile.chatbox_muted", "Chatbox muted"),
        ];
        tags.extend(
            relation
                .into_iter()
                .filter(|(on, _, _)| *on)
                .map(|(_, key, english)| tag(i18n::t(key, english), k.c.text_muted)),
        );
    }
    row().key("tags").w_full().flex_wrap().gap(4.0).children(tags)
}

/// Where they are and who is with them.
fn whereabouts(s: &State, k: &Kit) -> Option<El> {
    let tag = location(s);
    if tag.is_empty() || tag == "offline" {
        return None;
    }
    let parsed = parse_location(&tag);
    let p = &s.features.profile;
    let line = if parsed.world_id.is_empty() {
        match tag.as_str() {
            "private" => i18n::t("ui.profile.private", "In a private world"),
            "traveling" => i18n::t("ui.profile.traveling", "Traveling"),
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
    let mut facts = vec![crate::location::display_location(&tag, "", "")];
    let users = number(&p.instance, "n_users").max(number(&p.instance, "userCount"));
    let capacity = number(&p.instance, "capacity");
    if capacity > 0 {
        facts.push(format!("{users}/{capacity}"));
    }
    if number(&p.instance, "queueSize") > 0 {
        facts.push(format!(
            "{} {}",
            number(&p.instance, "queueSize"),
            i18n::t("ui.profile.queued", "queued")
        ));
    }
    if flag(&p.instance, "closedAt") || !field(&p.instance, "closedAt").is_empty() {
        facts.push(i18n::t("ui.profile.closed", "Closed"));
    }
    facts.retain(|fact| !fact.is_empty());
    let history = tag.clone();
    lines = lines.child(
        row()
            .w_full()
            .gap(4.0)
            .items_center()
            .child(text(facts.join(" · ")).font(k.ty.small).color(k.c.text_muted).truncate())
            .child(rune::spacer())
            .child(tool(k, "open-world", &icons::GLOBE, "ui.profile.open_world", "Open world", {
                let world = parsed.world_id.clone();
                move |s, tx| {
                    crate::shell::inspect(s, crate::entitydialog::Kind::World, &world, "", tx);
                }
            }))
            .child(tool(k, "launch", &icons::ROCKET, "ui.profile.launch", "Launch", move |s, tx| {
                crate::features::invites::launch(s, &history, tx);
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

/// Friends in the same instance, then anyone else its record names.
fn company(s: &State, k: &Kit, tag: &str) -> Option<El> {
    let p = &s.features.profile;
    let mut chips: Vec<El> = s
        .store
        .roster
        .friends
        .values()
        .filter(|friend| friend.id != p.id)
        .filter(|friend| {
            matches!(&friend.presence, Presence::InGame(Place::Instance(at)) if at == tag)
        })
        .map(|friend| crate::ui::person_chip(s, k, friend))
        .collect();
    let friends: Vec<&str> = s.store.roster.friends.keys().map(String::as_str).collect();
    let others = array(&p.instance, "users").iter().filter(|user| {
        let id = field(user, "id");
        id != p.id && !friends.contains(&id)
    });
    for user in others {
        let (id, who) = (field(user, "id").to_owned(), field(user, "displayName").to_owned());
        let title = who.clone();
        chips.push(
            Button::new(who)
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press_tx(move |s: &mut State, tx| {
                    crate::shell::inspect(s, crate::entitydialog::Kind::User, &id, &title, tx);
                })
                .build(k)
                .key(format!("company-{}", field(user, "id"))),
        );
    }
    (!chips.is_empty()).then(|| row().key("company").w_full().flex_wrap().gap(4.0).children(chips))
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    let p = &s.features.profile;
    let title = name(s);
    let pronouns = field(&p.user, "pronouns");
    let copy_name = title.clone();
    let nameplate = decoration(s, "nameplateEffect", p.prefs.nameplate, 260.0).map(|pixels| {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .pixels_fit(&pixels, SurfaceFit::Fill)
    });
    let status_line = super::tab_info::printable(field(&p.user, "statusDescription"));
    let identity = col()
        .grow(1.0)
        .w(0.0)
        .gap(2.0)
        .child(
            row()
                .key("name")
                .role("button")
                .label(title.clone())
                .radius(6.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| actions::copy(s, tx, &copy_name))
                .children(nameplate)
                .child(
                    text(title)
                        .font(rune::TextStyle::new(18.0, 600.0))
                        .color(k.c.text_base)
                        .truncate(),
                ),
        )
        .children((!pronouns.is_empty()).then(|| {
            text(pronouns.to_owned()).font(k.ty.small).color(k.c.text_muted).truncate()
        }))
        .child(
            text(if status_line.is_empty() {
                i18n::t(&format!("ui.profile.status_{}", status(s).replace(' ', "_")), &status(s))
            } else {
                status_line.clone()
            })
            .font(k.ty.ui)
            .color(k.c.text_muted)
            .truncate(),
        );
    col()
        .key("profile-head")
        .w_full()
        .gap(10.0)
        .children(banner_block(s, k, wide))
        .child(row().w_full().gap(12.0).items_center().child(portrait(s, k, &name(s))).child(identity))
        .child(tags(s, k))
        .children(whereabouts(s, k))
        .child(menu::buttons(s, k, layer))
}
