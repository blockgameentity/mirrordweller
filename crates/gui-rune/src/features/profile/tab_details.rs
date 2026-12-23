//! Who they are: ids, dates, earlier names, languages and badges.

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::Kit;
use serde_json::Value;

use super::load::is_friend;
use super::model::{array, date, date_time, first, flag, number, previous_names, text as field};
use super::tab_info::{copyable, stat};
use crate::i18n;
use crate::state::State;
use crate::ui::section;

/// The person who makes this app.
const DEVELOPER: &str = "usr_63f57413-1470-4703-b655-50b7c0845414";

pub(super) fn platform_name(user: &Value) -> String {
    crate::ui::people::platform_name(first(user, &["$platform", "last_platform", "platform"]))
}

/// The languages in their tags, by name where the app knows one.
pub(super) fn languages(user: &Value) -> Vec<String> {
    array(user, "tags")
        .iter()
        .filter_map(Value::as_str)
        .filter_map(|tag| tag.strip_prefix("language_"))
        .map(|code| {
            crate::trust::LANGUAGE_NAMES
                .iter()
                .find(|(known, _)| *known == code)
                .map_or_else(|| code.to_uppercase(), |(_, name)| (*name).to_owned())
        })
        .collect()
}

pub(super) fn profile_url(id: &str) -> String {
    format!("https://vrchat.com/home/user/{id}")
}

pub(super) fn identity(s: &State, k: &Kit) -> El {
    let p = &s.features.profile;
    let user = &p.user;
    let mut parts = Vec::new();
    if p.id == DEVELOPER {
        let developer = i18n::display("dialog.user.badges.developer");
        parts.push(text(developer).font(k.ty.ui_medium).color(k.c.text_base).px(12.0));
    }
    let username = field(user, "username");
    if !username.is_empty() {
        let label = i18n::display("dialog.user.info.username");
        parts.extend(copyable(k, "username", &label, username));
    }
    parts.extend(copyable(k, "id", &i18n::display("dialog.user.info.id"), &p.id));
    let url = profile_url(&p.id);
    parts.extend(copyable(k, "url", &i18n::display("dialog.user.info.url"), &url));
    let joined = date(field(user, "date_joined"));
    if !joined.is_empty() {
        let label = i18n::display("dialog.user.info.date_joined");
        parts.extend(stat(k, "joined", &label, &joined, None));
    }
    let discord = field(user, "discordId").to_owned();
    if !discord.is_empty() {
        let label = i18n::display("dialog.user.tags.open_in_discord");
        parts.extend(stat(
            k,
            "discord",
            "Discord",
            &label,
            Some(Box::new(move |s: &mut State, _tx| {
                let discord = discord.clone();
                s.backend.blocking(
                    "open_discord_profile",
                    move |_| vrcx_0_host_desktop::shell_actions::open_discord_profile(&discord),
                    |s, opened, _| {
                        if let Err(error) = opened {
                            s.ui.toasts.error(error);
                        }
                    },
                );
            })),
        ));
    }
    let past: Vec<(String, String)> = array(user, "pastDisplayNames")
        .iter()
        .map(|name| {
            let at = first(name, &["updated_at", "updatedAt"]);
            (field(name, "displayName").to_owned(), at.to_owned())
        })
        .collect();
    let names = previous_names(
        field(user, "displayName"),
        &[&p.stats.friend_names, &p.stats.game_names, &past],
    );
    for (index, (name, at)) in names.iter().enumerate() {
        let label = if at.is_empty() {
            i18n::t("ui.profile.previous_name", "Previous name")
        } else {
            format!("{} · {}", i18n::t("ui.profile.previous_name", "Previous name"), date(at))
        };
        parts.extend(copyable(k, &format!("previous-{index}"), &label, name));
    }
    let spoken = languages(user);
    if !spoken.is_empty() {
        let label = i18n::display("dialog.user.label.languages");
        parts.extend(stat(k, "languages", &label, &spoken.join(" · "), None));
    }
    let mut marks = Vec::new();
    let platform = platform_name(user);
    if !platform.is_empty() {
        marks.push(platform);
    }
    if field(user, "ageVerificationStatus") == "18+" {
        marks.push("18+".to_owned());
    } else if flag(user, "ageVerified") {
        marks.push(i18n::display("dialog.user.label.age_verified"));
    }
    if flag(user, "isEconomyCreator") {
        marks.push(i18n::display("dialog.user.label.economy_creator"));
    }
    let friend_number = match number(user, "$friendNumber") {
        0 => number(user, "friendNumber"),
        found => found,
    };
    if friend_number > 0 && is_friend(s) {
        marks.push(format!("{} #{friend_number}", i18n::display("common.affinity.friend")));
    }
    if !marks.is_empty() {
        parts.push(row().w_full().px(12.0).py(4.0).child(
            text(marks.join(" · ")).font(k.ty.small).color(k.c.text_muted).wrap(),
        ));
    }
    section(k, &i18n::display("dialog.avatar.info.sections.details"), parts)
}

fn badge(s: &State, k: &Kit, index: usize, value: &Value) -> El {
    let url = field(value, "badgeImageUrl").to_owned();
    let name = field(value, "badgeName").to_owned();
    let mut detail = field(value, "badgeDescription").to_owned();
    let assigned = date_time(field(value, "assignedAt"));
    if !assigned.is_empty() {
        detail = format!("{detail}\n{assigned}");
    }
    if flag(value, "hidden") {
        detail = format!("{detail}\n{}", i18n::display("dialog.user.badges.hidden"));
    }
    let picture = match s.ui.images.get(&s.backend, &url, 36.0) {
        Some(pixels) => el().size(36.0, 36.0).pixels_fit(&pixels, SurfaceFit::Fit),
        None => el().size(36.0, 36.0).radius(6.0).fill(k.c.surface_raised),
    };
    row()
        .key(format!("badge-{index}"))
        .role("button")
        .label(name.clone())
        .w_full()
        .gap(10.0)
        .px(12.0)
        .py(4.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| super::actions::open_link(s, tx, &url))
        .child(picture)
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(text(name).font(k.ty.ui_medium).color(k.c.text_base).wrap())
                .child(text(detail).font(k.ty.small).color(k.c.text_muted).wrap()),
        )
}

/// Their badges, the showcased ones first. Empty when there are none.
pub(super) fn badges(s: &State, k: &Kit) -> El {
    let mut found: Vec<&Value> = array(&s.features.profile.user, "badges")
        .iter()
        .filter(|b| !field(b, "badgeImageUrl").is_empty())
        .collect();
    if found.is_empty() {
        return col();
    }
    found.sort_by_key(|b| !flag(b, "showcased"));
    let rows = found.iter().enumerate().map(|(i, b)| badge(s, k, i, b));
    section(k, &i18n::t("ui.profile.badges", "Badges"), rows)
}
