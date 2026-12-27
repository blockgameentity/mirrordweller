//! The group's posts: the announcement on the overview and the searchable list.

use rune::{El, TextEdit, col, row, text};
use rune_kit::{ButtonVariant, Kit, TextInput};
use serde_json::{Value, json};

use super::api::group_call;
use super::model::{can, date, first, list, roles, str_of, strings};
use super::widgets::{button, caption, note, problem, scroller};
use super::{head, post_form, translate};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::Confirm;

#[derive(Debug, Clone, Default)]
pub struct Posts {
    pub load: Load,
    pub rows: Vec<Value>,
    pub search: TextEdit,
}

const PAGE: usize = 100;

pub fn ensure(s: &mut State) {
    if s.features.groupview.posts.load == Load::Idle {
        reload(s);
    }
}

pub fn reload(s: &mut State) {
    s.features.groupview.posts.load = Load::Loading;
    page(s, 0, Vec::new());
}

fn page(s: &mut State, offset: usize, mut rows: Vec<Value>) {
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let input = json!({ "groupId": id, "n": PAGE, "offset": offset });
    group_call!(s, posts, input, move |s: &mut State, result: Result<Value, String>, _| {
        if !s.features.groupview.is(&id, generation) {
            return;
        }
        match result {
            Ok(body) => {
                let batch = list(body, "posts");
                let more = batch.len() >= PAGE && offset < 5000;
                rows.extend(batch);
                if more {
                    page(s, offset + PAGE, rows);
                } else {
                    s.features.groupview.posts.rows = rows;
                    s.features.groupview.posts.load = Load::Ready;
                    name_people(s);
                }
            }
            Err(error) => s.features.groupview.posts.load = Load::Failed(error),
        }
    });
}

/// The newest post, or the announcement the profile carries.
pub fn announcement(s: &State) -> &Value {
    let gv = &s.features.groupview;
    match gv.posts.load {
        Load::Ready => gv.posts.rows.first().unwrap_or(&Value::Null),
        _ => &gv.profile["announcement"],
    }
}

pub fn can_manage(s: &State) -> bool {
    let group = &s.features.groupview.profile;
    str_of(group, "ownerId") == s.store.me() || can(group, "group-announcement-manage")
}

fn role_names(s: &State, post: &Value) -> Vec<String> {
    let known = roles(&s.features.groupview.profile);
    strings(&post["roleIds"])
        .into_iter()
        .map(|id| {
            known.iter().find(|role| str_of(role, "id") == id).map_or(id.clone(), |role| super::model::role_name(str_of(role, "name")))
        })
        .collect()
}

/// The name of `id`, when anything here knows it.
fn known_name(s: &State, id: &str, given: &str) -> Option<String> {
    if !given.is_empty() {
        return Some(given.to_owned());
    }
    if id == s.store.me() {
        return Some(i18n::t("ui.groupview.you", "You"));
    }
    let friend = s.store.roster.friends.get(id).map(|friend| friend.name.clone());
    friend.or_else(|| s.features.groupview.names.get(id).cloned()).filter(|name| !name.is_empty())
}

/// Asks for the authors and editors of `posts` that nothing names, once each.
pub fn name_people(s: &mut State) {
    let gv = &s.features.groupview;
    let posts = gv.posts.rows.iter().chain(std::iter::once(&gv.profile["announcement"]));
    let mut missing: Vec<String> = Vec::new();
    for post in posts {
        for (ids, names) in [
            (["authorId", "authorUserId"], ["authorDisplayName", "authorName"]),
            (["editorId", "editorUserId"], ["editorDisplayName", "editorName"]),
        ] {
            let id = first(post, &ids);
            if !id.is_empty()
                && known_name(s, id, first(post, &names)).is_none()
                && !gv.names.contains_key(id)
                && !missing.iter().any(|it| it == id)
            {
                missing.push(id.to_owned());
            }
        }
    }
    for user in missing {
        s.features.groupview.names.insert(user.clone(), String::new());
        let (asked, generation) = (user.clone(), s.features.groupview.generation);
        s.backend.call(
            "group_post_author_get",
            move |host| async move { super::api::unwrap(host.vrchat_remote().user_profile(asked, false).await) },
            move |s, result: Result<Value, String>, _| {
                if s.features.groupview.generation != generation {
                    return;
                }
                // An unknown author is left out, so a refusal needs no message.
                if let Ok(body) = result {
                    s.features.groupview.names.insert(user, str_of(&body, "displayName").to_owned());
                }
            },
        );
    }
}

/// A person named by id, once their name is known.
fn person(s: &State, k: &Kit, key: &str, prefix: &str, id: &str, known: &str) -> Option<El> {
    if id.is_empty() {
        return (!known.is_empty()).then(|| note(k, &format!("{prefix} {known}")));
    }
    let name = known_name(s, id, known)?;
    let (user, title) = (id.to_owned(), name.clone());
    let label = format!("{prefix} {name}");
    Some(crate::ui::text_link(k, key, label.trim(), move |s, tx| {
        crate::shell::inspect(s, Kind::User, &user, &title, tx);
    }))
}

fn byline(s: &State, k: &Kit, key: &str, post: &Value) -> El {
    let mut line = row().w_full().gap(8.0).items_center().flex_wrap();
    let author = first(post, &["authorId", "authorUserId"]);
    let author_name = first(post, &["authorDisplayName", "authorName"]);
    line = line.children(person(s, k, &format!("{key}-author"), "", author, author_name));
    let created = str_of(post, "createdAt");
    if !created.is_empty() {
        line = line.child(note(k, &date(created)));
    }
    let updated = str_of(post, "updatedAt");
    if edited(created, updated) {
        line = line.child(note(k, &format!("{} {}", i18n::display("dialog.group.posts.edited_at"), date(updated))));
        let editor = first(post, &["editorId", "editorUserId"]);
        if editor != author {
            let name = first(post, &["editorDisplayName", "editorName"]);
            let prefix = i18n::display("dialog.group.posts.edited_by");
            line = line.children(person(s, k, &format!("{key}-editor"), &prefix, editor, name));
        }
    }
    let visible = role_names(s, post);
    if !visible.is_empty() {
        line = line.child(note(k, &format!("{} {}", i18n::display("dialog.group.posts.visibility"), visible.join(", "))));
    }
    line
}

/// An edit counts when it came more than a minute after the post.
pub fn edited(created: &str, updated: &str) -> bool {
    let at = |text: &str| chrono::DateTime::parse_from_rfc3339(text).ok();
    matches!((at(created), at(updated)), (Some(a), Some(b)) if (b - a).num_seconds() > 60)
}

fn body(s: &State, k: &Kit, key: &str, post: &Value) -> El {
    let mut content = col().grow(1.0).w(0.0).gap(4.0);
    let source = str_of(post, "text");
    if !source.is_empty() {
        content = content.child(translate::block(s, k, key, source));
    }
    let image = str_of(post, "imageUrl");
    let title = str_of(post, "title");
    let mut line = row().w_full().gap(8.0).items_start().child(content);
    // The picture of an old post may be gone from VRChat.
    if !image.is_empty() && !s.ui.images.failed(image) {
        line = line.child(head::zoomable(s, k, &format!("{key}-image"), image, title, 64.0, 64.0));
    }
    line
}

/// The announcement as the overview shows it.
pub fn announced(s: &State, k: &Kit, post: &Value) -> El {
    let key = format!("announcement:{}", str_of(post, "id"));
    let title = first(post, &["title"]);
    let title = if title.is_empty() { i18n::display("dialog.group.info.announcement") } else { title.to_owned() };
    col()
        .w_full()
        .gap(4.0)
        .child(text(title).font(k.ty.ui_medium).color(k.c.text_base).wrap_anywhere())
        .child(body(s, k, &key, post))
        .child(byline(s, k, &key, post))
}

pub fn matching<'a>(rows: &'a [Value], query: &str) -> Vec<&'a Value> {
    let query = query.trim().to_lowercase();
    rows.iter()
        .filter(|post| {
            query.is_empty()
                || ["title", "text", "authorId"].iter().any(|key| str_of(post, key).to_lowercase().contains(&query))
        })
        .collect()
}

fn delete(s: &mut State, post: &Value) {
    let (post_id, title) = (str_of(post, "id").to_owned(), str_of(post, "title").to_owned());
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("dialog.group.modal.delete_group_post"),
            title,
            i18n::display("common.actions.delete"),
            move |s, _| {
                let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
                let input = json!({ "groupId": id, "postId": post_id });
                let gone = post_id.clone();
                group_call!(s, delete_post, input, move |s: &mut State, result: Result<Value, String>, _| {
                    match result {
                        Ok(_) => {
                            s.ui.toasts.success(i18n::display("dialog.group.success.group_post_deleted"));
                            if s.features.groupview.is(&id, generation) {
                                s.features.groupview.posts.rows.retain(|row| str_of(row, "id") != gone);
                            }
                        }
                        Err(error) => s.ui.toasts.error(i18n::labelled(i18n::display("dialog.group.toast.failed_to_delete_group_post"), &error)),
                    }
                });
            },
        )
        .danger(),
    );
}

fn card(s: &State, k: &Kit, post: &Value) -> El {
    let id = str_of(post, "id");
    let key = format!("post:{id}");
    let title = str_of(post, "title");
    let mut head = row().w_full().gap(4.0).items_center().child(
        text(title.to_owned()).font(k.ty.ui_medium).color(k.c.text_base).grow(1.0).w(0.0).wrap_anywhere(),
    );
    if can_manage(s) {
        let (edit, remove) = (post.clone(), post.clone());
        head = head
            .child(button(k, &format!("post-edit-{id}"), &i18n::display("common.actions.edit"), ButtonVariant::Neutral, move |s, _| {
                post_form::open(s, Some(&edit));
            }))
            .child(button(k, &format!("post-delete-{id}"), &i18n::display("common.actions.delete"), ButtonVariant::Neutral, move |s, _| {
                delete(s, &remove);
            }));
    }
    col()
        .key(format!("post-{id}"))
        .w_full()
        .py(8.0)
        .gap(4.0)
        .child(head)
        .child(byline(s, k, &key, post))
        .child(body(s, k, &key, post))
}

pub fn view(s: &State, k: &Kit, pad: f32) -> El {
    let posts = &s.features.groupview.posts;
    let rows = matching(&posts.rows, &posts.search.text);
    let count = format!("{}/{} {}", rows.len(), posts.rows.len(), i18n::display("dialog.group.posts.header"));
    let mut bar = row().w_full().gap(8.0).items_center().child(
        TextInput::new(&posts.search).leading_icon(&crate::ui::icons::SEARCH)
            .label(i18n::display("dialog.group.posts.search_placeholder"))
            .placeholder(i18n::display("dialog.group.posts.search_placeholder"))
            .on_edit(|s: &mut State| &mut s.features.groupview.posts.search)
            .build(k)
            .key("post-search")
            .grow(1.0)
            .w(0.0),
    );
    if can_manage(s) {
        bar = bar.child(button(k, "post-create", &i18n::display("dialog.group.actions.create_post"), ButtonVariant::Neutral, |s, _| {
            post_form::open(s, None);
        }));
    }
    let mut body = col().gap(8.0).child(bar).child(caption(k, &count));
    match &posts.load {
        Load::Idle | Load::Loading => body = body.child(rune_kit::Spinner::new().build(k)),
        Load::Failed(error) => {
            body = body.child(problem(k, error)).child(button(k, "post-retry", &i18n::display("device_login.retry"), ButtonVariant::Neutral, |s, _| {
                reload(s);
            }));
        }
        Load::Ready if rows.is_empty() => {
            body = body.child(note(k, &i18n::t("ui.groupview.no_posts", "No posts")));
        }
        Load::Ready => body = {
            let cards = rows.into_iter().map(|post| card(s, k, post)).collect();
            body.child(crate::ui::flow::spread(s, 420.0, cards))
        },
    }
    scroller("group-posts", pad, body)
}
