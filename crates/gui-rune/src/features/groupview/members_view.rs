//! The member list: search, everyone or friends, grouped by their highest role.

use rune::{El, GrowthSpec, SurfaceFit, col, el, row, text};
use rune_kit::{ButtonVariant, IconButton, Kit, Menu, SegmentedControl, Spinner, TextInput};
use serde_json::Value;

use super::members::{self, Members};
use super::model::{first, role_name, str_of, strings};
use super::widgets::{button, note, problem};
use super::menu;
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{flow, icons};

const CHIPS: usize = 2;
/// A bucket larger than this starts closed.
const BASE: &str = "members";

#[derive(Debug)]
pub struct Bucket<'a> {
    pub key: String,
    pub title: String,
    pub rows: Vec<&'a Value>,
    pub count: usize,
    pub open: bool,
}

/// Each role's holders under their highest role, then everyone else.
pub fn buckets<'a>(s: &'a State, pool: &[&'a Value], total: usize) -> Vec<Bucket<'a>> {
    let data = &s.features.groupview.members;
    let ranked = members::ranked(&s.features.groupview.profile);
    let mut lists: Vec<Vec<&Value>> = vec![Vec::new(); ranked.len()];
    let mut base = Vec::new();
    for &row in pool {
        let held = strings(&row["roleIds"]);
        match ranked.iter().position(|role| held.iter().any(|id| id == str_of(role, "id"))) {
            Some(at) => lists[at].push(row),
            None => base.push(row),
        }
    }
    let in_roles: usize = lists.iter().map(Vec::len).sum();
    let mut all: Vec<(String, String, Vec<&Value>, usize)> = ranked
        .iter()
        .zip(lists)
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(role, rows)| {
            let count = rows.len();
            (str_of(role, "id").to_owned(), role_name(str_of(role, "name")), rows, count)
        })
        .collect();
    let count = if data.friends_only { base.len() } else { total.saturating_sub(in_roles).max(base.len()) };
    if count > 0 {
        all.push((BASE.to_owned(), role_name("Everyone"), base, count));
    }
    all.into_iter()
        .map(|(key, title, rows, count)| {
            let scoped = format!("{}:{key}", data.friends_only);
            // A crowd is open too: folding by its size would shut it while it is read.
            let open = !data.toggled.contains(&scoped);
            Bucket { key, title, rows, count, open }
        })
        .collect()
}

fn is_friend(s: &State, row: &Value) -> bool {
    s.store.roster.friends.contains_key(members::user_id(row))
}

fn pool(s: &State) -> Vec<Value> {
    let data = &s.features.groupview.members;
    let mut pool = data.staff.clone();
    members::append_unique(&mut pool, data.rows.clone());
    if data.friends_only {
        pool.retain(|row| is_friend(s, row));
    }
    pool
}

fn total(s: &State) -> usize {
    let data = &s.features.groupview.members;
    s.features.groupview.profile["memberCount"].as_u64().map_or(data.rows.len(), |count| count as usize)
}

fn face(s: &State, k: &Kit, row: &Value, name: &str) -> El {
    let user = &row["user"];
    let url = first(
        user,
        &["iconUrl", "userIcon", "profilePicOverrideThumbnail", "profilePicOverride", "thumbnailUrl", "currentAvatarThumbnailImageUrl", "currentAvatarImageUrl"],
    );
    let face = el().size(30.0, 30.0).radius(15.0);
    match s.ui.images.get(&s.backend, url, 30.0).filter(|_| !url.is_empty()) {
        Some(pixels) => face.pixels_fit(&pixels, SurfaceFit::Fill),
        None => face.fill(k.c.surface_raised).center().child(
            text(name.chars().next().unwrap_or('?').to_uppercase().to_string()).font(k.ty.small_medium).color(k.c.text_muted),
        ),
    }
}

fn member(s: &State, k: &Kit, row_value: &Value, omit: &str) -> El {
    let id = members::user_id(row_value).to_owned();
    let user = &row_value["user"];
    let name = match first(user, &["displayName", "username"]) {
        "" => id.clone(),
        name => name.to_owned(),
    };
    let held = strings(&row_value["roleIds"]);
    let names: Vec<String> = members::ranked(&s.features.groupview.profile)
        .iter()
        .filter(|role| str_of(role, "id") != omit && held.iter().any(|it| it == str_of(role, "id")))
        .map(|role| role_name(str_of(role, "name")))
        .collect();
    let mut facts = names.iter().take(CHIPS).cloned().collect::<Vec<_>>();
    if names.len() > CHIPS {
        facts.push(format!("+{}", names.len() - CHIPS));
    }
    if row_value["isRepresenting"].as_bool() == Some(true) {
        facts.push(i18n::display("dialog.group.members.representing"));
    }
    let visibility = str_of(row_value, "visibility");
    if is_friend(s, row_value) && !visibility.is_empty() && visibility != "visible" {
        let key = if visibility == "friends" { "friends" } else { "hidden" };
        facts.push(i18n::display(&format!("dialog.user.label.visibility_{key}")));
    }
    let mut words = col()
        .grow(1.0)
        .w(0.0)
        .child(text(name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate());
    if !facts.is_empty() {
        words = words.child(text(facts.join(" · ")).font(k.ty.small).color(k.c.text_muted).truncate());
    }
    let (user_id, title) = (id.clone(), name.clone());
    row()
        .key(format!("member-{id}"))
        .role("button")
        .label(name.clone())
        .w_full()
        .h(44.0)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            if !user_id.is_empty() {
                crate::shell::inspect(s, Kind::User, &user_id, &title, tx);
            }
        })
        .child(face(s, k, row_value, &name))
        .child(words)
}

fn head_line(k: &Kit, key: &str, title: &str, count: usize, open: bool, friends_only: bool) -> El {
    let scoped = format!("{friends_only}:{key}");
    let chevron = if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    row()
        .key(format!("bucket-{key}"))
        .role("button")
        .label(title.to_owned())
        .w_full()
        .h(44.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| {
            let toggled = &mut s.features.groupview.members.toggled;
            if !toggled.remove(&scoped) {
                toggled.insert(scoped.clone());
            }
        })
        .child(rune::icon(chevron, 14.0).color(k.c.icon_faint))
        .child(text(format!("{title} · {count}")).font(k.ty.small_medium).color(k.c.text_muted))
}

fn footer(s: &State, k: &Kit) -> El {
    let data = &s.features.groupview.members;
    let loaded = i18n::display_with(
        "dialog.group.members.loaded_of_total",
        &[("loaded", &data.rows.len().to_string()), ("total", &total(s).to_string())],
    );
    let mut line = row().key("members-footer").w_full().h(44.0).px(8.0).gap(8.0).items_center().child(note(k, &loaded));
    if !data.error.is_empty() {
        line = line.child(problem(k, &data.error));
    }
    if data.loading_more {
        line = line.child(Spinner::new().build(k));
    } else if data.has_more && data.search.text.trim().is_empty() {
        line = line.child(button(k, "members-more", &i18n::display("common.load_more"), ButtonVariant::Neutral, |s, _| {
            members::load_more(s);
        }));
    }
    line
}

fn bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let data = &s.features.groupview.members;
    let search = TextInput::new(&data.search)
        .label(i18n::display("dialog.group.members.search"))
        .placeholder(i18n::display("dialog.group.members.search"))
        .on_edit(|s: &mut State| &mut s.features.groupview.members.search)
        .on_change(|s: &mut State, _| members::searched(s))
        .build(k)
        .key("member-search")
        .w_full();
    let labels = [i18n::display("dialog.group.members.view_all"), i18n::display("dialog.group.members.friends")];
    let mode = SegmentedControl::new(&labels, Some(usize::from(data.friends_only)))
        .label(i18n::display("dialog.group.members.header"))
        .on_pick(|s: &mut State, at, _| s.features.groupview.members.friends_only = at == 1)
        .fit()
        .build(k)
        .key("member-view");
    let refresh = IconButton::new(&icons::REFRESH_CW)
        .label(i18n::display("common.actions.refresh"))
        .help(i18n::display("common.actions.refresh"))
        .on_press(|s: &mut State| members::refresh(s))
        .build(k)
        .key("member-refresh");
    let trigger = button(k, "member-more", &i18n::display("accessibility.more"), ButtonVariant::Ghost, |s, _| {
        s.ui.toggle("member-menu");
    });
    let loaded = data.rows.len().to_string();
    let mut list = Menu::new("member-menu")
        .trigger(trigger)
        .open(s.ui.is_open("member-menu"))
        .on_close(|s: &mut State| s.ui.open = None);
    if !data.rows.is_empty() {
        let label = i18n::display_with("dialog.group.members.export_loaded", &[("count", &loaded)]);
        list = list.item(menu::item(&label, |s, tx| members::export(s, tx, false)));
    }
    let all = i18n::display_with("dialog.group.members.export_all", &[("count", &total(s).to_string())]);
    if data.has_more || data.rows.is_empty() {
        list = list.item(menu::item(&all, |s, tx| members::export(s, tx, true)));
    }
    let controls = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(mode)
        .child(rune::spacer())
        .child(refresh)
        .child(list.build(k, layer));
    flow::search_line(s, search, controls)
}

fn state_of(k: &Kit, data: &Members) -> Option<El> {
    let searching = !data.search.text.trim().is_empty();
    let header = i18n::display("dialog.group.members.header");
    if searching {
        return match &data.search_load {
            Load::Loading if data.found.is_empty() => Some(Spinner::new().build(k)),
            Load::Failed(error) => Some(problem(k, error)),
            Load::Ready if members::matches(data).is_empty() => Some(note(k, &header)),
            _ => None,
        };
    }
    match &data.load {
        Load::Loading if data.rows.is_empty() && data.staff.is_empty() => Some(Spinner::new().build(k)),
        Load::Failed(error) if data.rows.is_empty() => Some(problem(k, error)),
        _ => None,
    }
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, pad: f32) -> El {
    let data = &s.features.groupview.members;
    let mut body = col()
        .key("group-members")
        .w_full()
        .px(pad)
        .gap(6.0)
        .child(bar(s, k, layer));
    if let Some(state) = state_of(k, data) {
        return body.child(state);
    }
    let lines = std::rc::Rc::new(lines(s));
    let columns = match crate::shell::detail_width(s) {
        width if width > 0.0 => flow::across(width - 2.0 * pad, 300.0),
        _ => 1,
    };
    let whole = |at: usize| !matches!(lines.get(at), Some(Line::Member(..)));
    // With every heading folded the end is always in sight, and all would be read.
    let reading = lines.iter().any(|line| matches!(line, Line::Member(..)));
    let dealt = std::rc::Rc::new(flow::lines(lines.len(), columns, whole));
    let count = dealt.len();
    let places = std::rc::Rc::clone(&dealt);
    let keys = lines.clone();
    let friends_only = data.friends_only;
    let kit = k.clone();
    // Not `ui::rows`: the toolkit also wants a growth rule on the virtual list.
    let list = col()
        .key("member-rows-list")
        .w_full()
        .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
            count,
            44.0,
            move |_, at| std::borrow::Cow::Owned(places.get(at).and_then(|line| keys.get(line.from)).map_or_else(String::new, Line::key)),
            move |s, at| {
                let cell = |at: usize| match lines.get(at) {
                    Some(Line::Head { key, title, count, open }) => {
                        head_line(&kit, key, title, *count, *open, friends_only)
                    }
                    Some(Line::Member(row, omit)) => member(s, &kit, row, omit),
                    Some(Line::Footer) => footer(s, &kit),
                    None => col(),
                };
                dealt.get(at).map_or_else(col, |line| flow::line(*line, columns, cell))
            },
        )
        .on_visible_rows(move |s: &mut State, range| {
            let data = &s.features.groupview.members;
            // A failed page waits for the button rather than retrying forever.
            let more = reading && range.end + 8 >= count && data.error.is_empty() && data.search.text.trim().is_empty();
            if more {
                members::load_more(s);
            }
            more
        })
        .growth(GrowthSpec::default());
    body = body.child(list);
    if !data.search.text.trim().is_empty() {
        let found = members::matches(data).len().to_string();
        body = body.child(note(k, &i18n::display_with("dialog.group.members.search_results", &[("count", &found)])));
    }
    body
}

/// One line of the virtual list.
enum Line {
    Head { key: String, title: String, count: usize, open: bool },
    /// A member and the role their bucket already says.
    Member(Value, String),
    Footer,
}

impl Line {
    /// The key of the row as drawn, which the virtual list must know.
    fn key(&self) -> String {
        match self {
            Line::Head { key, .. } => format!("bucket-{key}"),
            Line::Member(row, _) => format!("member-{}", members::user_id(row)),
            Line::Footer => "members-footer".to_owned(),
        }
    }
}

/// What the list shows, top to bottom.
fn lines(s: &State) -> Vec<Line> {
    let data = &s.features.groupview.members;
    if !data.search.text.trim().is_empty() {
        return members::matches(data).into_iter().map(|row| Line::Member(row.clone(), String::new())).collect();
    }
    let pool = pool(s);
    let pool: Vec<&Value> = pool.iter().collect();
    let mut lines = Vec::new();
    for bucket in buckets(s, &pool, total(s)) {
        let omit = if bucket.key == BASE { String::new() } else { bucket.key.clone() };
        lines.push(Line::Head { key: bucket.key, title: bucket.title, count: bucket.count, open: bucket.open });
        if bucket.open {
            lines.extend(bucket.rows.into_iter().map(|row| Line::Member(row.clone(), omit.clone())));
        }
    }
    if data.has_more || !data.rows.is_empty() {
        lines.push(Line::Footer);
    }
    lines
}
