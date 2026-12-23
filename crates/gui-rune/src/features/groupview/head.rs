//! The banner, who the group is, what the user can do with it, and the tabs.

use rune::{El, SurfaceFit, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

use super::model::{Standing, first, str_of, strings};
use super::{actions, menu};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// A picture from the network, or a quiet block while it is not there.
pub fn picture(s: &State, k: &Kit, url: &str, width: f32, height: f32) -> El {
    let block = el().h(height).radius(8.0);
    let block = if width > 0.0 { block.w(width) } else { block.w_full() };
    match s.ui.images.get(&s.backend, url, width.max(height).max(480.0)) {
        Some(pixels) if !url.is_empty() => block.pixels_fit(&pixels, SurfaceFit::Fill),
        _ => block.fill(k.c.surface_raised),
    }
}

/// A picture that opens large when pressed.
pub fn zoomable(s: &State, k: &Kit, key: &str, url: &str, title: &str, width: f32, height: f32) -> El {
    let (url_owned, title_owned) = (url.to_owned(), title.to_owned());
    let shown = picture(s, k, url, width, height);
    if url.is_empty() {
        return shown.key(key.to_owned());
    }
    shown
        .key(key.to_owned())
        .role("button")
        .label(title.to_owned())
        .on_press_tx(move |s: &mut State, _| {
            super::editor::open(
                s,
                super::editor::Open::Preview { url: url_owned.clone(), title: title_owned.clone() },
            );
        })
}

pub fn web_url(group: &serde_json::Value) -> String {
    let (code, disc) = (str_of(group, "shortCode"), str_of(group, "discriminator"));
    if code.is_empty() || disc.is_empty() {
        format!("https://vrchat.com/home/group/{}", str_of(group, "id"))
    } else {
        format!("https://vrc.group/{code}.{disc}")
    }
}

fn role_of(group: &serde_json::Value, standing: &Standing) -> String {
    if standing.owner {
        return super::model::role_name("Group Owner");
    }
    if standing.member {
        let mine = strings(&group["myMember"]["roleIds"]);
        let best = super::model::roles(group)
            .iter()
            .filter(|role| mine.iter().any(|id| id == str_of(role, "id")))
            .min_by_key(|role| role["order"].as_i64().unwrap_or(i64::MAX));
        return best.map_or_else(
            || super::model::role_name("Member"),
            |role| super::model::role_name(str_of(role, "name")),
        );
    }
    match standing.status.as_str() {
        "requested" => i18n::t("ui.groupview.requested", "Join requested"),
        "invited" => i18n::display("dialog.group.values.membership.invited"),
        "userblocked" => i18n::display("dialog.group.values.membership.userblocked"),
        _ => i18n::display("dialog.group.values.membership.inactive"),
    }
}

fn line(k: &Kit, content: &str) -> El {
    text(content.to_owned()).font(k.ty.small).color(k.c.text_muted).wrap()
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool, pad: f32) -> El {
    let gv = &s.features.groupview;
    let group = &gv.profile;
    let standing = Standing::of(group, s.store.me());
    let name = str_of(group, "name").to_owned();
    let code = format!("{}.{}", str_of(group, "shortCode"), str_of(group, "discriminator"));

    let banner = str_of(group, "bannerUrl");
    let banner = (!banner.is_empty())
        .then(|| {
            // The full page keeps the 3:1 that banners are drawn at.
            let (width, height) = if wide { (330.0, 110.0) } else { (0.0, 56.0) };
            zoomable(s, k, "group-banner", banner, &name, width, height)
        });

    let copy = name.clone();
    let mut title = row().w_full().gap(6.0).items_center().child(
        text(name.clone())
            .key("group-name")
            .role("button")
            .on_press_tx(move |s: &mut State, tx| actions::copy(s, tx, &copy))
            .font(k.ty.body_medium)
            .color(k.c.text_base)
            .wrap(),
    );
    if strings(&group["tags"]).iter().any(|tag| tag == "system_verified")
        || group["isVerified"].as_bool() == Some(true)
    {
        title = title.child(icon(&icons::BADGE_CHECK, 14.0).color(k.c.icon_base));
    }

    let languages = group["languages"].as_array().map(|_| strings(&group["languages"]));
    let languages = languages.unwrap_or_default();
    let facts = [
        code,
        super::model::value_label("privacy", str_of(group, "privacy")),
        i18n::plural("ui.groupview.members_count", group["memberCount"].as_u64().unwrap_or(0) as usize),
        i18n::t("ui.groupview.online_count", "{count} online")
            .replace("{count}", &group["onlineMemberCount"].as_u64().unwrap_or(0).to_string()),
    ];
    let join_state = str_of(group, "joinState");
    let mut own = vec![role_of(group, &standing)];
    if !join_state.is_empty() && join_state != "open" {
        own.push(super::model::value_label("join_state", join_state));
    }
    if !languages.is_empty() {
        let names: Vec<String> = languages.iter().map(|code| crate::trust::language_display_name(code)).collect();
        own.push(names.join(", "));
    }

    let mut who = col()
        .grow(1.0)
        .w(0.0)
        .gap(2.0)
        .child(title)
        .child(line(k, &facts.join(" · ")))
        .child(line(k, &own.join(" · ")));
    if !gv.owner_name.is_empty() {
        let (owner, label) = (str_of(group, "ownerId").to_owned(), gv.owner_name.clone());
        who = who.child(
            row()
                .key("group-owner")
                .role("button")
                .label(label.clone())
                .gap(4.0)
                .items_center()
                .on_press_tx(move |s: &mut State, tx| {
                    crate::shell::inspect(s, Kind::User, &owner, &label, tx);
                })
                .child(icon(&icons::SHIELD, 12.0).color(k.c.icon_faint))
                .child(line(k, &gv.owner_name)),
        );
    }

    let identity = row()
        .grow(1.0)
        .min_w(if wide { 280.0 } else { 0.0 })
        .gap(10.0)
        .child(zoomable(s, k, "group-icon", first(group, &["iconUrl"]), &name, 48.0, 48.0))
        .child(who);

    let top = if wide {
        row().w_full().flex_wrap().items_start().gap(16.0).children(banner).child(identity)
    } else {
        col().w_full().gap(8.0).children(banner).child(identity.w_full())
    };

    col()
        .w_full()
        .px(pad)
        .pt(pad)
        .pb(8.0)
        .gap(8.0)
        .child(top)
        .child(buttons(s, k, layer, &standing))
}

fn button(k: &Kit, key: &str, label: &str, variant: ButtonVariant, act: fn(&mut State, &mut Tx)) -> El {
    Button::new(label.to_owned()).variant(variant).on_press_tx(act).build(k).key(key.to_owned())
}

fn buttons(s: &State, k: &Kit, layer: &mut Vec<El>, standing: &Standing) -> El {
    let group = &s.features.groupview.profile;
    let mut bar = row().w_full().gap(6.0).flex_wrap().items_center();
    if standing.status == "requested" {
        bar = bar.child(button(
            k,
            "group-cancel-request",
            &i18n::display("dialog.group.actions.cancel_join_request_tooltip"),
            ButtonVariant::Neutral,
            actions::cancel_request,
        ));
    } else if let Some((key, english)) = standing.join(group) {
        bar = bar.child(button(k, "group-join", &i18n::t(key, english), ButtonVariant::Contrast, actions::join));
    }
    if standing.member {
        let label = if standing.representing {
            i18n::t("ui.groupview.stop_representing", "Stop representing")
        } else {
            i18n::t("ui.groupview.represent", "Represent")
        };
        // VRChat does not let a private group be worn.
        if standing.representing || str_of(group, "privacy") != "private" {
            bar = bar.child(button(k, "group-represent", &label, ButtonVariant::Neutral, actions::represent));
        }
        bar = bar.child(menu::settings(s, k, layer, standing));
    }
    bar.child(menu::favorite(s, k, layer)).child(menu::more(s, k, layer, standing))
}
