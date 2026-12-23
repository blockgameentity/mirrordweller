//! The info tab: your notes on them, their bio, their profile and what this
//! machine has seen of them. Who they are is in `tab_details`.

use rune::{El, Tx, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde_json::Value;

use super::cleanup::{plain_symbols, printable};
use super::dialogs;
use super::load::{is_friend, is_me};
use super::lists::{self, Tab};
use super::model::{array, date_time, duration, flag, number, text as field};
use super::tab_details;
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::section;

/// What pressing a row does.
type Press = Box<dyn Fn(&mut State, &mut Tx)>;

const LABEL: f32 = 128.0;

/// A label and its value; pressing it does something when it can. A row with
/// nothing to say is left out.
pub(super) fn stat(
    k: &Kit,
    key: &str,
    label: &str,
    value: &str,
    press: Option<Press>,
) -> Option<El> {
    let shown = printable(value);
    if shown.trim().is_empty() {
        return None;
    }
    line(k, key, label, &shown, text(shown.clone()).wrap(), press)
}

fn line(k: &Kit, key: &str, label: &str, shown: &str, value: El, press: Option<Press>) -> Option<El> {
    if shown.trim().is_empty() {
        return None;
    }
    let named = if label.is_empty() { shown.to_owned() } else { format!("{label}: {shown}") };
    // Beside its label a value takes one line instead of two.
    let mut block = row()
        .key(format!("stat-{key}"))
        .w_full()
        .gap(12.0)
        .px(12.0)
        .py(3.0)
        .items_start()
        .children((!label.is_empty()).then(|| {
            text(label.to_owned()).font(k.ty.ui).color(k.c.text_faint).w(LABEL).wrap()
        }))
        .child(value.font(k.ty.ui).color(k.c.text_base).grow(1.0).w(0.0).min_w(0.0));
    if let Some(press) = press {
        block = block.role("button").label(named).radius(6.0).hover_fill(k.c.hover).on_press_tx(press);
    }
    Some(block)
}

/// A stat whose value is copied by pressing it.
pub(super) fn copyable(k: &Kit, key: &str, label: &str, value: &str) -> Option<El> {
    let copied = value.to_owned();
    let shown = value.strip_prefix("https://").unwrap_or(value);
    let press: Option<Press> = (!value.is_empty()).then(|| {
        Box::new(move |s: &mut State, tx: &mut Tx| super::actions::copy(s, tx, &copied)) as _
    });
    // One line each: they are for copying, not for reading.
    let shown = printable(shown);
    line(k, key, label, &shown, text(shown.clone()).truncate(), press)
}

fn notes(s: &State, k: &Kit) -> Option<El> {
    let p = &s.features.profile;
    let note = if p.prefs.hide_notes { "" } else { field(&p.user, "note") };
    let memo = if p.prefs.hide_memos { "" } else { p.memo.as_str() };
    if note.is_empty() && memo.is_empty() {
        return None;
    }
    let title = i18n::display(match (note.is_empty(), memo.is_empty()) {
        (false, false) => "dialog.user.info.notes_memo",
        (false, true) => "dialog.user.info.note",
        _ => "dialog.user.info.memo",
    });
    let edit = || Some(Box::new(|s: &mut State, _: &mut Tx| dialogs::open_memo(s)) as _);
    let both = !note.is_empty() && !memo.is_empty();
    let parts: Vec<El> = [("note", note), ("memo", memo)]
        .into_iter()
        .filter_map(|(key, value)| {
            // Alone, the section's own title already says which this is.
            let label = if both {
                i18n::display(&format!("dialog.user.info.{key}"))
            } else {
                String::new()
            };
            stat(k, key, &label, value, edit())
        })
        .collect();
    Some(section(k, &title, parts))
}

fn bio(s: &State, k: &Kit) -> Option<El> {
    let user = &s.features.profile.user;
    let source = plain_symbols(field(user, "bio"));
    let me = is_me(s);
    let links: Vec<&str> = array(user, "bioLinks")
        .iter()
        .filter_map(Value::as_str)
        .filter(|link| !link.is_empty())
        .collect();
    if source.is_empty() && links.is_empty() && !me {
        return None;
    }
    let key = format!("bio:{}", s.features.profile.id);
    let translated = crate::features::translate::translation(s, &key).map(str::to_owned);
    let mut parts = Vec::new();
    let shown = translated.clone().unwrap_or_else(|| source.clone());
    if !shown.is_empty() {
        parts.push(text(shown).font(k.ty.ui).color(k.c.text_base).px(12.0).wrap());
    }
    let status = crate::features::translate::translation_status(s, k, &key);
    parts.extend(status.map(|line| line.px(12.0)));
    parts.extend((!links.is_empty()).then(|| super::links::buttons(k, &links)));
    // The buttons pad themselves, so their words line up with the text above.
    let mut actions = row().w_full().pl(2.0).pr(12.0).gap(4.0);
    if !source.is_empty() {
        let (key, source) = (key.clone(), source.clone());
        actions = actions.child(
            Button::new(i18n::display("translation.translate"))
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press_tx(move |s: &mut State, tx| {
                    crate::features::translate::translate(s, key.clone(), source.clone(), tx);
                })
                .build(k)
                .key("bio-translate"),
        );
    }
    if me {
        actions = actions.child(
            Button::new(i18n::display("dialog.user.actions.edit_profile"))
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut State| s.ui.open = Some("selfprofile".to_owned()))
                .build(k)
                .key("bio-edit"),
        );
    }
    parts.push(actions);
    Some(section(k, &i18n::display("dialog.user.info.bio"), parts))
}

fn represented(s: &State, k: &Kit) -> Option<El> {
    let p = &s.features.profile;
    let label = i18n::display("dialog.user.info.represented_group");
    if p.represented_load == Load::Loading {
        return stat(k, "group", &label, &i18n::display("dialog.user.loading.loading"), None);
    }
    let group = &p.represented;
    if !flag(group, "isRepresenting") {
        return None;
    }
    let name = field(group, "name").to_owned();
    let mut value = name.clone();
    if field(group, "ownerId") == p.id {
        value = format!("{value} · {}", i18n::display("dialog.group.label.owner_2"));
    }
    let members = number(group, "memberCount");
    if members > 0 {
        value = format!(
            "{value} · {}",
            i18n::display_with(
                "host.tools_dialogs.group_moderation.member_count",
                &[("count", &members.to_string())],
            )
        );
    }
    let id = field(group, "groupId").to_owned();
    stat(
        k,
        "group",
        &label,
        &value,
        Some(Box::new(move |s: &mut State, tx: &mut Tx| {
            crate::shell::inspect(s, Kind::Group, &id, &name, tx);
        })),
    )
}

/// The avatar their picture shows; pressing it opens whoever made it.
fn avatar_of_picture(s: &State, k: &Kit) -> Option<El> {
    let found = &s.features.profile.avatar_info;
    let (name, owner) = (field(found, "avatarName"), field(found, "ownerId").to_owned());
    if name.is_empty() && owner.is_empty() {
        return None;
    }
    let shown = if name.is_empty() {
        i18n::display("dialog.user.info.unknown_avatar")
    } else {
        name.to_owned()
    };
    let press: Option<Press> = (!owner.is_empty()).then(|| {
        Box::new(move |s: &mut State, tx: &mut Tx| {
            crate::shell::inspect(s, Kind::User, &owner, "", tx);
        }) as _
    });
    stat(k, "picture-avatar", &i18n::display("dialog.user.info.avatar_info"), &shown, press)
}

fn profile(s: &State, k: &Kit) -> El {
    let p = &s.features.profile;
    let me = is_me(s);
    let mut parts = Vec::new();
    if me {
        let avatar = field(&p.user, "currentAvatar").to_owned();
        let name = field(&p.user, "currentAvatarName").to_owned();
        if !avatar.is_empty() {
            let label = i18n::display("dialog.user.info.avatar_info");
            let shown = if name.is_empty() { avatar.clone() } else { name.clone() };
            parts.extend(stat(
                k,
                "avatar",
                &label,
                &shown,
                Some(Box::new(move |s: &mut State, tx: &mut Tx| {
                    crate::shell::inspect(s, Kind::Avatar, &avatar, &name, tx);
                })),
            ));
        }
    } else {
        parts.extend(avatar_of_picture(s, k));
        let cloning = i18n::display(if flag(&p.user, "allowAvatarCopying") {
            "dialog.user.info.avatar_cloning_allow"
        } else {
            "dialog.user.info.avatar_cloning_deny"
        });
        let label = i18n::display("dialog.user.info.avatar_cloning");
        parts.extend(stat(k, "cloning", &label, &cloning, None));
    }
    parts.extend(represented(s, k));
    let home = field(&p.user, "homeLocation").to_owned();
    if !home.is_empty() && home != "offline" && home != "private" {
        let world = crate::location::parse_location(&home).world_id;
        let label = i18n::display("dialog.user.info.home_location");
        let title = p.home_name.clone();
        let shown = match title.as_str() {
            "" => i18n::display("browse_history.unknown.world"),
            name => name.to_owned(),
        };
        parts.extend(stat(
            k,
            "home",
            &label,
            &shown,
            Some(Box::new(move |s: &mut State, tx: &mut Tx| {
                crate::shell::inspect(s, Kind::World, &world, &title, tx);
            })),
        ));
        parts.push(row().px(12.0).child(
            Button::new(i18n::t("ui.profile.join_home", "Join home"))
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press_tx(move |s: &mut State, tx| {
                    crate::features::invites::launch(s, &home, tx);
                })
                .build(k)
                .key("home-launch"),
        ));
    }
    section(k, &i18n::display("dialog.user.info.profile_details"), parts)
}

fn go_tab(tab: Tab) -> Option<Press> {
    Some(Box::new(move |s: &mut State, tx: &mut Tx| lists::choose(s, tab, tx)))
}

/// A credit balance as VRChat writes it: thousands grouped, then "V".
pub(super) fn amount(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let sign = if value < 0 { "-" } else { "" };
    format!("{sign}{grouped}V")
}

fn activity(s: &State, k: &Kit) -> Option<El> {
    let p = &s.features.profile;
    let me = is_me(s);
    let stats = &p.stats;
    let mut parts = Vec::new();
    if !me {
        let seen = date_time(&stats.last_seen);
        let label = i18n::display("dialog.user.info.last_seen");
        parts.extend(stat(k, "seen", &label, &seen, None));
    }
    let active = date_time(field(&p.user, "last_activity"));
    let label = i18n::display("dialog.user.info.last_activity");
    let feed = if is_friend(s) { go_tab(Tab::Feed) } else { None };
    parts.extend(stat(k, "active", &label, &active, feed));
    let spent = if stats.time_spent_ms > 0 { duration(stats.time_spent_ms) } else { String::new() };
    if me {
        let label = i18n::display("dialog.user.info.play_time");
        parts.extend(stat(k, "play", &label, &spent, go_tab(Tab::Instances)));
        if let Some(credits) = p.credits {
            let label = i18n::display("dialog.user.info.vrc_credits");
            // The balance is asked again and the history opened, as React does.
            let open: Press = Box::new(|s: &mut State, tx: &mut Tx| {
                super::load::credits(s);
                crate::features::tooldialogs::open(s, "purchase-history", tx);
            });
            parts.extend(stat(k, "credits", &label, &amount(credits), Some(open)));
        }
    } else {
        let label = i18n::display("dialog.user.info.join_count");
        let count = stats.join_count.to_string();
        parts.extend(stat(k, "joins", &label, &count, go_tab(Tab::Instances)));
        let label = i18n::display("dialog.user.info.time_together");
        parts.extend(stat(k, "together", &label, &spent, None));
        let unfriended =
            stats.relationship.first().is_some_and(|(kind, _)| kind == "Unfriend");
        let at = if unfriended {
            stats.relationship.first().map(|(_, at)| date_time(at)).unwrap_or_default()
        } else {
            date_time(&stats.friended_at)
        };
        if !at.is_empty() {
            let label = i18n::display(if unfriended {
                "dialog.user.info.unfriended"
            } else {
                "dialog.user.info.friended"
            });
            parts.extend(stat(k, "friended", &label, &at, None));
        }
        if stats.relationship.len() > 1 {
            let history: Vec<String> = stats
                .relationship
                .iter()
                .map(|(kind, at)| {
                    let kind = i18n::display(&format!("view.friend_log.filters.{kind}"));
                    format!("{kind}: {}", date_time(at))
                })
                .collect();
            let label = i18n::display("dialog.user.info.relationship_history");
            parts.extend(stat(k, "history", &label, &history.join("\n"), None));
        }
    }
    (!parts.is_empty()).then(|| section(k, &i18n::display("dialog.user.info.activity_summary"), parts))
}

pub(super) fn build(s: &State, k: &Kit, wide: bool) -> El {
    // Each with roughly how tall it is.
    let blocks = [
        (3.0, notes(s, k)),
        (6.0, bio(s, k)),
        (4.0, Some(profile(s, k))),
        (6.0, activity(s, k)),
        (8.0, Some(tab_details::identity(s, k))),
        (4.0, Some(tab_details::badges(s, k))),
    ];
    let blocks = blocks.into_iter().filter_map(|(tall, block)| Some((tall, block?))).collect();
    let width = if wide { crate::shell::detail_width(s) } else { 0.0 };
    crate::ui::flow::columns(width, 480.0, blocks)
}
