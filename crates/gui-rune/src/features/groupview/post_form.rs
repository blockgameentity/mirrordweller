//! Writing and editing a post.

use rune::{El, TextEdit};
use rune_kit::{Kit, SegmentedControl};
use serde_json::{Value, json};

use super::editor::{self, Open};
use super::model::{role_name, roles, str_of, strings};
use super::widgets::{area, check, checks, flip, footer, form, group, input, note, scrolling};
use super::{Tab, image_field, posts};
use crate::i18n;
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub struct Form {
    /// Empty for a new post.
    pub post_id: String,
    pub title: TextEdit,
    pub text: TextEdit,
    pub notify: bool,
    pub public: bool,
    pub role_ids: Vec<String>,
}

impl Form {
    pub fn of(post: Option<&Value>) -> Self {
        let Some(post) = post else {
            return Self { notify: true, ..Self::default() };
        };
        Self {
            post_id: str_of(post, "id").to_owned(),
            title: TextEdit::new(str_of(post, "title").to_owned()),
            text: TextEdit::new(str_of(post, "text").to_owned()),
            notify: post["sendNotification"].as_bool().unwrap_or(false),
            public: str_of(post, "visibility") == "public",
            role_ids: strings(&post["roleIds"]),
        }
    }

    pub fn complete(&self) -> bool {
        !self.title.text.trim().is_empty() && !self.text.text.trim().is_empty()
    }

    pub fn params(&self, image_id: &str) -> Value {
        let role_ids = if self.public { Vec::new() } else { self.role_ids.clone() };
        json!({
            "title": self.title.text.trim(),
            "text": self.text.text.trim(),
            "sendNotification": self.notify,
            "visibility": if self.public { "public" } else { "group" },
            "roleIds": role_ids,
            "imageId": (!image_id.is_empty()).then_some(image_id),
        })
    }
}

pub fn open(s: &mut State, post: Option<&Value>) {
    editor::open(s, Open::Post);
    s.features.groupview.forms.post = Form::of(post);
    let image = post.map_or("", |post| str_of(post, "imageId"));
    image_field::open(s, image);
}

fn submit(s: &mut State) {
    let forms = &s.features.groupview.forms;
    if forms.saving || !forms.post.complete() {
        return;
    }
    let params = forms.post.params(forms.images.id.text.trim());
    let post_id = forms.post.post_id.clone();
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let new = post_id.is_empty();
    let done = i18n::display(if new {
        "dialog.group.toast.group_post_created"
    } else {
        "dialog.group.toast.group_post_updated"
    });
    s.features.groupview.forms.saving = true;
    let land = {
        let id = id.clone();
        move |s: &mut State, result: Result<Value, String>, _: &mut rune::Tx| {
            let failed = i18n::display("dialog.group.toast.failed_to_save_group_post");
            if editor::done(s, &id, generation, result.map(drop), &done, &failed) {
                s.features.groupview.tab = Tab::Posts;
                posts::reload(s);
            }
        }
    };
    if new {
        let input = json!({ "groupId": id, "params": params });
        super::api::group_call!(s, create_post, input, land);
    } else {
        let input = json!({ "groupId": id, "postId": post_id, "params": params });
        super::api::group_call!(s, edit_post, input, land);
    }
}

pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let gv = &s.features.groupview;
    let post = &gv.forms.post;
    let new = post.post_id.is_empty();
    let mut body = form("group-post-form")
        .child(input(k, "post-title", &i18n::display("dialog.group_post_edit.title"), &post.title, |s| {
            &mut s.features.groupview.forms.post.title
        }))
        .child(area(k, "post-text", &i18n::display("table.notification.message"), &post.text, 4, |s| {
            &mut s.features.groupview.forms.post.text
        }));
    if new {
        body = body.child(check(k, "post-notify", &i18n::t("ui.groupview.notify_members", "Notify the group's members"), post.notify, true, |s| {
            let notify = &mut s.features.groupview.forms.post.notify;
            *notify = !*notify;
        }));
    }
    let labels = [i18n::display("dialog.new_instance.access_type_public"), i18n::display("dialog.new_instance.access_type_group")];
    let seen = i18n::display("dialog.group.posts.visibility");
    let seen = seen.trim_end_matches([':', '：']).to_owned();
    let visibility = SegmentedControl::new(&labels, Some(usize::from(!post.public)))
        .label(seen.clone())
        .on_pick(|s: &mut State, at, _| s.features.groupview.forms.post.public = at == 0)
        .fit()
        .build(k)
        .key("post-visibility");
    body = body.child(group(k, &seen, visibility));
    if !post.public {
        let mut list = Vec::new();
        for role in roles(&gv.profile) {
            let id = str_of(role, "id").to_owned();
            let on = post.role_ids.contains(&id);
            list.push(check(k, &format!("post-role-{id}"), &role_name(str_of(role, "name")), on, !id.is_empty(), move |s| {
                flip(&mut s.features.groupview.forms.post.role_ids, &id);
            }));
        }
        if roles(&gv.profile).is_empty() {
            list.push(note(k, &i18n::display("dialog.group.empty.no_roles")));
        }
        body = body.child(group(k, &i18n::display("dialog.group.info.roles"), checks(list)));
    }
    body = body.child(image_field::view(s, k));
    let (title, action) = if new {
        (i18n::t("ui.groupview.create_post_title", "Create group post"), i18n::t("ui.groupview.create_post", "Create post"))
    } else {
        (i18n::t("ui.groupview.edit_post_title", "Edit group post"), i18n::t("ui.groupview.save_post", "Save post"))
    };
    let enabled = !gv.forms.saving && post.complete();
    let body = form("group-post-dialog-body")
        .child(scrolling("group-post", body))
        .child(footer(k, &action, enabled, None, |s, _| submit(s)));
    editor::shell(k, layer, "group-post-dialog", &title, str_of(&gv.profile, "name"), 560.0, body);
}
