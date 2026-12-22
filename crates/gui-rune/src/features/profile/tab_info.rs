//! The info tab: your notes on them, their bio, their profile and what this
//! machine has seen of them. Who they are is in `tab_details`.

use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde_json::Value;

use super::dialogs;
use super::load::{is_friend, is_me};
use super::lists::{self, Tab};
use super::model::{array, date_time, duration, flag, number, text as field};
use super::tab_details;
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{icons, section};

/// A label over its value; pressing it does something when it can. A row with
/// nothing to say is left out.
pub(super) fn stat(
    k: &Kit,
    key: &str,
    label: &str,
    value: &str,
    press: Option<Box<dyn Fn(&mut State, &mut Tx)>>,
) -> Option<El> {
    let shown = printable(value);
    if shown.trim().is_empty() {
        return None;
    }
    let named = if label.is_empty() { shown.clone() } else { format!("{label}: {shown}") };
    let mut block = col()
        .key(format!("stat-{key}"))
        .w_full()
        .gap(2.0)
        .px(12.0)
        .py(4.0)
        .children((!label.is_empty()).then(|| {
            text(label.to_owned()).font(k.ty.small).color(k.c.text_faint)
        }))
        .child(text(shown).font(k.ty.ui).color(k.c.text_base).wrap());
    if let Some(press) = press {
        block = block.role("button").label(named).radius(6.0).hover_fill(k.c.hover).on_press_tx(press);
    }
    Some(block)
}

/// A stat whose value is copied by pressing it.
pub(super) fn copyable(k: &Kit, key: &str, label: &str, value: &str) -> Option<El> {
    let copied = value.to_owned();
    let press: Option<Box<dyn Fn(&mut State, &mut Tx)>> = (!value.is_empty()).then(|| {
        Box::new(move |s: &mut State, tx: &mut Tx| super::actions::copy(s, tx, &copied)) as _
    });
    stat(k, key, label, value, press)
}

/// Text the font can draw: one kind of line break, no other control characters.
/// Full-width punctuation only has a glyph beside Japanese, Chinese or Korean,
/// so elsewhere it becomes the ordinary mark.
pub(super) fn printable(text: &str) -> String {
    let east_asian = text
        .chars()
        .any(|c| matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}'));
    text.replace("\r\n", "\n")
        .chars()
        .filter_map(|c| match c {
            '\r' | '\u{2028}' | '\u{2029}' => Some('\n'),
            '\t' => Some(' '),
            '\n' => Some(c),
            '\u{ff01}'..='\u{ff5e}' if !east_asian => char::from_u32(u32::from(c) - 0xfee0),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

/// Undoes the look-alike characters VRChat puts into free text.
pub(super) fn plain_symbols(text: &str) -> String {
    const SYMBOLS: [(char, char); 27] = [
        ('＠', '@'), ('＃', '#'), ('＄', '$'), ('％', '%'), ('＆', '&'), ('＝', '='),
        ('＋', '+'), ('⁄', '/'), ('＼', '\\'), (';', ';'), ('˸', ':'), ('‚', ','),
        ('？', '?'), ('ǃ', '!'), ('＂', '"'), ('≺', '<'), ('≻', '>'), ('․', '.'),
        ('＾', '^'), ('｛', '{'), ('｝', '}'), ('［', '['), ('］', ']'), ('（', '('),
        ('）', ')'), ('｜', '|'), ('∗', '*'),
    ];
    let mapped: String = printable(text)
        .chars()
        .map(|c| SYMBOLS.iter().find(|(from, _)| *from == c).map_or(c, |(_, to)| *to))
        .collect();
    let mut out = String::with_capacity(mapped.len());
    for c in mapped.chars() {
        if !(c == ' ' && out.ends_with(' ')) {
            out.push(c);
        }
    }
    out.trim_end().to_owned()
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

fn link_button(k: &Kit, index: usize, link: &str) -> El {
    let (open, copied) = (link.to_owned(), link.to_owned());
    row()
        .w_full()
        .px(12.0)
        .gap(4.0)
        .items_center()
        .child(
            col()
                .key(format!("bio-link-{index}"))
                .role("button")
                .label(link.to_owned())
                .grow(1.0)
                .w(0.0)
                .on_press_tx(move |s: &mut State, tx| super::actions::open_link(s, tx, &open))
                .child(text(link.to_owned()).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
        .child(
            rune_kit::IconButton::new(&icons::COPY)
                .label(i18n::display("common.actions.copy"))
                .on_press_tx(move |s: &mut State, tx| super::actions::copy(s, tx, &copied))
                .build(k)
                .key(format!("bio-copy-{index}")),
        )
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
    let translated = crate::features::assistant::translation(s, &key).map(str::to_owned);
    let mut parts = Vec::new();
    let shown = translated.clone().unwrap_or_else(|| source.clone());
    if !shown.is_empty() {
        parts.push(text(shown).font(k.ty.ui).color(k.c.text_base).px(12.0).wrap());
    }
    parts.extend(links.iter().enumerate().map(|(i, link)| link_button(k, i, link)));
    let mut actions = row().w_full().px(12.0).gap(4.0);
    if !source.is_empty() {
        let (key, source) = (key.clone(), source.clone());
        actions = actions.child(
            Button::new(i18n::t("ui.profile.translate", "Translate"))
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press_tx(move |s: &mut State, tx| {
                    crate::features::assistant::translate(s, key.clone(), source.clone(), tx);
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
        let shown = if world.is_empty() { home.clone() } else { world.clone() };
        let title = shown.clone();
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
            Button::new(i18n::t("ui.profile.launch_home", "Launch home"))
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

fn go_tab(tab: Tab) -> Option<Box<dyn Fn(&mut State, &mut Tx)>> {
    Some(Box::new(move |s: &mut State, tx: &mut Tx| lists::choose(s, tab, tx)))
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
            parts.extend(stat(k, "credits", &label, &credits.to_string(), None));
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
    let first: Vec<El> =
        [notes(s, k), bio(s, k), Some(profile(s, k))].into_iter().flatten().collect();
    let second: Vec<El> = activity(s, k)
        .into_iter()
        .chain([tab_details::identity(s, k), tab_details::badges(s, k)])
        .collect();
    if wide {
        row()
            .w_full()
            .items_start()
            .gap(16.0)
            .child(col().grow(1.0).w(0.0).children(first))
            .child(col().grow(1.0).w(0.0).children(second))
    } else {
        col().w_full().children(first).children(second)
    }
}
