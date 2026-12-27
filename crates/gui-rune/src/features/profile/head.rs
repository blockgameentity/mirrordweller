//! The top of a profile: who, how they are, where they are and what to do.

use rune::{Align, El, SurfaceFit, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde_json::Value;

use super::cleanup::plain_symbols;
use super::load::{is_friend, is_me};
use super::model::{Trust, array, banner, first, picture, text as field};
use super::actions::{self, Request};
use super::{contrast, menu, pictures};
use crate::i18n;
use crate::state::State;
use crate::store::{Friend, Place, Presence};
use crate::ui::status_color;

/// One line about where a friend is.
pub(super) fn friend_whereabouts(friend: &Friend) -> String {
    let status = friend.status_text.as_str();
    match &friend.presence {
        Presence::Offline => i18n::display("dialog.user.status.offline"),
        Presence::Website => i18n::t("ui.profile.website", "Active on the website"),
        Presence::InGame(Place::Private) => i18n::display("user_hover_card.in_private_world"),
        Presence::InGame(Place::Traveling) => i18n::display("location.traveling"),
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
    // VRChat calls every stranger offline, also one who stands beside me.
    if field(&p.user, "state") == "offline" && !crate::features::now::with_me(s, &p.id) {
        return "offline".to_owned();
    }
    field(&p.user, "status").to_owned()
}

/// The name VRChat's menus give a status.
pub(super) fn status_word(status: &str) -> String {
    let (key, english) = match status {
        "join me" => ("join_me", "Join Me"),
        "active" => ("online", "Online"),
        "ask me" => ("ask_me", "Ask Me"),
        "busy" => ("busy", "Do Not Disturb"),
        "offline" => ("offline", "Offline"),
        other => return other.to_owned(),
    };
    i18n::t(&format!("dialog.user.status.{key}"), english)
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

fn trust_color(s: &State, k: &Kit, trust: Trust) -> rune::Color {
    let key = trust.colour_key();
    let custom = s.features.profile.prefs.trust_colors.get(key).and_then(Value::as_str);
    let hex = custom.map(str::to_owned).or_else(|| {
        crate::trust::TRUST_COLORS.iter().find(|c| c.key == key).map(|c| c.default.to_owned())
    });
    hex.and_then(|hex| crate::ui::contrast::hex_on_page(&hex, k)).unwrap_or_else(|| status_color(""))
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
    pictures::get(s, url, size)
}

fn portrait(s: &State, k: &Kit, name: &str) -> El {
    let p = &s.features.profile;
    let url = picture(&p.user);
    let face = match pictures::get(s, url, 64.0) {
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

/// How wide the card and the banner are on a full page, and how tall the banner:
/// the shape it has in the dock.
const WIDE_CARD: f32 = 376.0;
const WIDE_BANNER: f32 = 136.0;

fn banner_block(s: &State, k: &Kit, height: f32) -> Option<El> {
    let p = &s.features.profile;
    let url = banner(&p.user);
    let colour = (field(&p.user, "bannerType") == "color")
        .then(|| u32::from_str_radix(field(&p.user, "bannerColor").trim_start_matches('#'), 16).ok())
        .flatten();
    let picture = pictures::get(s, url, 512.0);
    if url.is_empty() && colour.is_none() {
        return None;
    }
    let base = el().key("banner").w_full().h(height).clip_rounded(10.0);
    let base = match (picture, colour) {
        (Some(pixels), _) => {
            // Of an avatar the frame crops the feet rather than the head.
            let avatar = url == field(&p.user, "currentAvatarImageUrl");
            let edge = if avatar { Align::Start } else { Align::Center };
            let picture = el().w_full().h(height).pixels_fit(&pixels, SurfaceFit::Fill);
            base.child(picture.surface_anchor(Align::Center, edge))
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
        crate::ui::detail::coloured_tag(k, &label, contrast::readable(s, k, color))
    };
    let mut tags = vec![tag(trust_label(trust.rank), trust_color(s, k, trust))];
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
                .map(|(_, key, english)| tag(i18n::t(key, english), contrast::ink(s, k))),
        );
    }
    row().key("tags").w_full().flex_wrap().gap(4.0).children(tags)
}

/// How long a friend has been online, when the runtime has said since when.
fn online_for(s: &State) -> Option<String> {
    let id = &s.features.profile.id;
    let friend = s.store.roster.friends.get(id)?;
    if !matches!(friend.presence, Presence::InGame(_)) {
        return None;
    }
    let since = s.store.roster.friends.get(id)?.online_since?;
    let spent = chrono::Utc::now().timestamp_millis() - since;
    (spent > 0).then(|| {
        let duration = super::model::duration(spent);
        i18n::display_with("dialog.user.info.estimated_online_for", &[("duration", &duration)])
    })
}

/// A friend request of theirs that waits for an answer.
fn request_banner(s: &State, k: &Kit) -> Option<El> {
    if is_me(s) || is_friend(s) || !actions::request_state(&s.features.profile.user).incoming {
        return None;
    }
    // Join, when there is one, stays the only bright button.
    let accept = if super::menu::joinable(s).is_some() {
        ButtonVariant::Neutral
    } else {
        ButtonVariant::Contrast
    };
    let answer = |key: &str, action: Request, variant: ButtonVariant| {
        Button::new(action.label())
            .variant(variant)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| actions::ask_friend_request(s, action))
            .build(k)
            .key(key.to_owned())
    };
    let line = i18n::display("dialog.user.friend_request.incoming_banner");
    Some(
        col()
            .key("request-banner")
            .w_full()
            .gap(8.0)
            .padding(10.0)
            .radius(8.0)
            .fill(k.c.surface_raised)
            .child(text(line).font(k.ty.ui).color(k.c.text_base).wrap_anywhere())
            .child(
                row()
                    .w_full()
                    .flex_wrap()
                    .gap(6.0)
                    .child(answer("accept", Request::Accept, accept))
                    .child(answer("decline", Request::Decline, ButtonVariant::Neutral)),
            ),
    )
}

/// The name, on its own patch of the layer when a nameplate is drawn under it.
fn name_text(k: &Kit, title: String, plated: bool) -> El {
    let name = text(title).font(rune::TextStyle::new(18.0, 600.0)).color(k.c.text_base).truncate();
    if !plated {
        return name;
    }
    // Its start stays in line with the words under it.
    row().pr(6.0).radius(6.0).fill(contrast::layer(k)).child(name)
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let p = &s.features.profile;
    let title = name(s);
    let pronouns = plain_symbols(field(&p.user, "pronouns"));
    let copy_name = title.clone();
    let nameplate = decoration(s, "nameplateEffect", p.prefs.nameplate, 260.0).map(|pixels| {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .pixels_fit(&pixels, SurfaceFit::Fill)
    });
    let plated = nameplate.is_some();
    let status_line = plain_symbols(field(&p.user, "statusDescription"));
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
                .clip_rounded(6.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| actions::copy(s, tx, &copy_name))
                .children(nameplate)
                .child(name_text(k, title, plated)),
        )
        .children((!pronouns.is_empty()).then(|| {
            text(pronouns.clone()).font(k.ty.small).color(contrast::ink(s, k)).truncate()
        }))
        .child(
            text(if status_line.is_empty() {
                status_word(&status(s))
            } else {
                status_line.clone()
            })
            .font(k.ty.ui)
            .color(contrast::ink(s, k))
            .wrap_anywhere(),
        );
    let words = col()
        .key("head-words")
        .w_full()
        .gap(10.0)
        .child(row().w_full().gap(12.0).items_center().child(portrait(s, k, &name(s))).child(identity))
        .children(online_for(s).map(|line| text(line).font(k.ty.small).color(contrast::ink(s, k))))
        .child(tags(s, k))
        .children(super::whereabouts::build(s, k))
        .child(menu::buttons(s, k, layer));
    let head = col()
        .key("profile-head")
        .w_full()
        .gap(10.0)
        .children(request_banner(s, k));
    let card = contrast::shield(s, k, words);
    if !crate::shell::detail_is_wide(s) {
        // A flat colour says as much in a strip.
        let flat = field(&p.user, "bannerType") == "color";
        return head.children(banner_block(s, k, if flat { 40.0 } else { 100.0 })).child(card);
    }
    // On a full page the card and the banner stand side by side: stretched
    // over the page, the banner would show as a strip of its middle.
    head.child(
        row()
            .key("head-pair")
            .w_full()
            .flex_wrap()
            .gap(10.0)
            .child(col().w(WIDE_CARD).child(card))
            .children(banner_block(s, k, WIDE_BANNER).map(|b| col().w(WIDE_CARD).child(b))),
    )
}
