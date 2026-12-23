//! The overview: description, rooms, announcement, rules, events and basics;
//! and the raw answer.

use rune::{El, col, row, text};
use rune_kit::{ButtonVariant, Kit};
use serde_json::Value;

use super::model::{date, first, str_of, strings};
use super::widgets::{button, caption, scroller};
use super::{Tab, actions, events_view, head, load, posts, translate};
use crate::i18n;
use crate::state::State;
use crate::ui::text_button;

fn block(k: &Kit, title: &str, action: Option<El>, body: El) -> El {
    let head = row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(text(title.to_owned()).font(k.ty.ui_medium).color(k.c.text_base).grow(1.0).w(0.0).truncate())
        .children(action);
    col().w_full().gap(4.0).pb(16.0).child(head).child(body)
}

/// A name over its value, every value as tall as one that can be pressed.
fn fact(k: &Kit, label: &str, value: El) -> El {
    let value = row().w_full().min_h(24.0).items_center().child(value);
    col().w_full().child(caption(k, label)).child(value)
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, pad: f32) -> El {
    let gv = &s.features.groupview;
    let group = &gv.profile;
    let id = str_of(group, "id");
    // Each with roughly how tall it is.
    let mut blocks: Vec<(f32, El)> = Vec::new();

    // Who is where comes first: it is what people open a group to find out.
    let rooms = super::rooms_view::ordered(s);
    if !rooms.is_empty() {
        let label = super::rooms_view::show_all(rooms.len());
        let all = text_button(k, "group-open-instances", &label, |s, tx| {
            load::show(s, Tab::Instances, tx);
        });
        let mut list = col().w_full().gap(8.0);
        let member = str_of(&group["myMember"], "membershipStatus") == "member";
        for (at, room) in rooms.iter().take(3).enumerate() {
            list = list.child(super::rooms_view::card(s, k, layer, at, room, at == 0 && member));
        }
        let title = i18n::display("dialog.group.info.instances");
        blocks.push((rooms.len().min(3) as f32 * 4.0, block(k, &title, (rooms.len() > 3).then_some(all), list)));
    }

    let description = str_of(group, "description");
    if !description.is_empty() {
        let text = translate::block(s, k, &format!("group-description:{id}"), description, 4);
        blocks.push((4.0, block(k, &i18n::display("dialog.group.overview.description"), None, text)));
    }

    let announcement = posts::announcement(s);
    if !str_of(announcement, "id").is_empty() || !str_of(announcement, "title").is_empty() {
        blocks.push((4.0, block(
            k,
            &i18n::display("dialog.group.info.announcement"),
            None,
            posts::announced(s, k, announcement),
        )));
    }

    let rules = str_of(group, "rules");
    if !rules.is_empty() {
        let text = translate::block(s, k, &format!("group-rules:{id}"), rules, 3);
        blocks.push((4.0, block(k, &i18n::display("dialog.group.info.rules"), None, text)));
    }

    if events_view::has_summary(s) {
        let label = i18n::display("dialog.group.overview.open_events");
        let open = text_button(k, "group-open-events", &label, |s, tx| load::show(s, Tab::Events, tx));
        blocks.push((3.0, block(
            k,
            &i18n::display("dialog.group.overview.recent_events"),
            Some(open),
            events_view::summary(s, k),
        )));
    }

    blocks.push((7.0, block(k, &i18n::display("dialog.group.overview.basics"), None, basics(s, k))));
    let body = crate::ui::flow::columns(crate::shell::detail_width(s), 480.0, blocks);
    scroller("group-info", pad, body)
}

fn link_row(k: &Kit, key: &str, shown: &str, full: &str, openable: bool) -> El {
    let (copy, open) = (full.to_owned(), full.to_owned());
    let mut line = row()
        .w_full()
        .gap(16.0)
        .items_center()
        .child(text(shown.to_owned()).font(k.ty.small).color(k.c.text_base).grow(1.0).w(0.0).truncate());
    if openable {
        line = line.child(text_button(k, &format!("{key}-open"), &i18n::display("common.actions.open_link"), move |s, tx| {
            actions::open_link(s, tx, &open);
        }));
    }
    line.child(text_button(k, &format!("{key}-copy"), &i18n::display("common.actions.copy"), move |s, tx| {
        actions::copy(s, tx, &copy);
    }))
}

fn basics(s: &State, k: &Kit) -> El {
    let gv = &s.features.groupview;
    let group = &gv.profile;
    let mut body = col().w_full().gap(4.0);
    let plain = |value: String| text(value).font(k.ty.small).color(k.c.text_base).wrap();
    let created = first(group, &["createdAt", "created_at"]);
    if !created.is_empty() {
        body = body.child(fact(k, &i18n::display("dialog.group.info.created_at"), plain(date(created))));
    }
    if let Some(last) = gv.visits.first() {
        let (id, name) = (gv.id.clone(), str_of(group, "name").to_owned());
        let visited = text_button(k, "group-last-visited", &date(&last.at), move |s, tx| {
            crate::features::invites::previous_instances(s, crate::entitydialog::Kind::Group, &id, &name, tx);
        });
        body = body.child(fact(k, &i18n::display("dialog.group.info.last_visited"), visited));
    }
    let roles = super::model::roles(group).len();
    if roles > 0 {
        let open = text_button(k, "group-role-count", &roles.to_string(), |s, tx| {
            load::show(s, Tab::Members, tx);
        });
        body = body.child(fact(k, &i18n::display("dialog.group.info.roles"), open));
    }
    let tags: Vec<String> = strings(&group["tags"]).into_iter().filter(|tag| !tag.starts_with("admin_")).collect();
    if !tags.is_empty() {
        body = body.child(fact(k, &i18n::display("dialog.avatar.info.tags"), plain(tags.join(", "))));
    }
    let url = head::web_url(group);
    let short = url.trim_start_matches("https://").to_owned();
    body = body.child(fact(k, &i18n::display("dialog.group.info.url"), link_row(k, "group-url", &short, &url, true)));
    body = body.child(fact(k, &i18n::display("dialog.group.info.id"), link_row(k, "group-id", &gv.id, &gv.id, false)));
    let links = strings(&group["links"]);
    if !links.is_empty() {
        let mut list = col().w_full().gap(2.0);
        for (index, link) in links.iter().filter(|link| !link.is_empty()).enumerate() {
            list = list.child(link_row(k, &format!("group-link-{index}"), link, link, true));
        }
        body = body.child(fact(k, &i18n::display("dialog.group.info.links"), list));
    }
    body
}

/// The profile as the server sent it.
pub fn json(s: &State, k: &Kit, pad: f32) -> El {
    let pretty = pretty(&s.features.groupview.profile);
    let copy = pretty.clone();
    let bar = row().w_full().pb(8.0).child(button(k, "group-json-copy", &i18n::display("common.actions.copy"), ButtonVariant::Neutral, move |s, tx| {
        actions::copy(s, tx, &copy);
    }));
    let mut body = col().w_full().child(bar);
    for (index, line) in pretty.lines().enumerate().take(4000) {
        body = body.child(text(line.to_owned()).key(format!("json-{index}")).font(k.ty.mono).color(k.c.text_muted).wrap());
    }
    scroller("group-json", pad, body)
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}
