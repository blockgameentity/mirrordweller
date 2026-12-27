//! The roles dialog: the list, or one role's editor.

use rune::{El, Tx, col, el, row, spacer, text};
use rune_kit::{Badge, ButtonVariant, IconButton, Kit, Spinner};
use serde_json::Value;

use super::editor::shell;
use super::model::{role_name, str_of};
use super::roles::{self, NEW};
use super::roles_model::{self, DESCRIPTION_MAX, NAME_MAX, flag};
use super::widgets::{area, button, checks, explained, group, input, note, problem, scrolling};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{Confirm, icons};

fn t(key: &str) -> String {
    i18n::display(&format!("dialog.group_roles.{key}"))
}

fn badges(k: &Kit, role: &Value, assigned: bool) -> Option<El> {
    let mut names = Vec::new();
    if assigned {
        names.push("assigned_to_you");
    }
    for (key, name) in [
        ("defaultRole", "default_role"),
        ("isSelfAssignable", "self_assignable"),
        ("isAddedOnJoin", "added_on_join"),
        ("requiresTwoFactor", "requires_two_factor"),
        ("requiresPurchase", "requires_purchase"),
    ] {
        if flag(role, key) {
            names.push(name);
        }
    }
    if names.is_empty() {
        return None;
    }
    Some(row().gap(4.0).flex_wrap().children(names.into_iter().map(|name| Badge::new(t(name)).build(k))))
}

fn line(s: &State, k: &Kit, role: &Value, section: &[String]) -> El {
    let data = &s.features.groupview.roles;
    let viewer = roles::viewer(s);
    let id = str_of(role, "id").to_owned();
    let name = role_name(str_of(role, "name"));
    let movable = viewer.manage && !roles_model::is_locked(role, &data.rows, &viewer) && !data.saving;
    let open = id.clone();
    let title = col()
        .key(format!("role-{id}"))
        .role("button")
        .label(name.clone())
        .grow(1.0)
        .shrink()
        .w(0.0)
        .gap(4.0)
        .on_press_tx(move |s: &mut State, _: &mut Tx| roles::select(s, &open))
        .child(text(name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
        .children(badges(k, role, data.mine.contains(&id)));
    let mut head = row()
        .key(format!("role-row-{id}"))
        .w_full()
        .min_h(36.0)
        .px(8.0)
        .py(6.0)
        .gap(4.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .child(title);
    if movable {
        for (up, icon, label) in [
            (true, &icons::CHEVRON_UP, "ui.groupview.move_up"),
            (false, &icons::CHEVRON_DOWN, "ui.groupview.move_down"),
        ] {
            if roles_model::reorder(&data.rows, section, &id, up, &viewer).is_none() {
                continue;
            }
            let english = if up { "Move up" } else { "Move down" };
            let (section, id) = (section.to_vec(), id.clone());
            let label = i18n::t(label, english);
            head = head.child(
                IconButton::new(icon)
                    .variant(rune_kit::IconButtonVariant::GhostMuted)
                    .label(label.clone())
                    .help(label)
                    .on_press(move |s: &mut State| roles::shift(s, &section, &id, up))
                    .build(k)
                    .key(format!("role-move-{up}-{}", str_of(role, "id"))),
            );
        }
        let (role_id, described) = (str_of(role, "id").to_owned(), name.clone());
        let label = i18n::display("common.actions.delete");
        head = head.child(
            IconButton::new(&icons::TRASH2)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .label(label.clone())
                .help(label)
                .on_press(move |s: &mut State| {
                    let role_id = role_id.clone();
                    s.ui.confirm = Some(
                        Confirm::new(
                            t("delete_confirm"),
                            described.clone(),
                            i18n::display("common.actions.delete"),
                            move |s, _| roles::delete(s, role_id.clone()),
                        )
                        .danger(),
                    );
                })
                .build(k)
                .key(format!("role-delete-{id}")),
        );
    }
    head
}

fn list_body(s: &State, k: &Kit) -> El {
    let data = &s.features.groupview.roles;
    let mut body = col().w_full().gap(12.0);
    for (management, title) in [(true, "management_roles"), (false, "member_roles")] {
        let rows: Vec<&Value> = data.rows.iter().filter(|it| flag(it, "isManagementRole") == management).collect();
        if rows.is_empty() {
            continue;
        }
        let section: Vec<String> = rows.iter().map(|it| str_of(it, "id").to_owned()).collect();
        let lines = rows.into_iter().map(|role| line(s, k, role, &section));
        body = body.child(group(k, &t(title), col().w_full().children(lines)));
    }
    if data.rows.is_empty() {
        body = body.child(note(k, &t("no_roles")));
    }
    body
}

fn grid(s: &State, k: &Kit, management: bool, read_only: bool) -> Option<El> {
    let data = &s.features.groupview.roles;
    let permissions: Vec<_> = data.permissions.iter().filter(|it| it.management == management).collect();
    if permissions.is_empty() {
        return None;
    }
    let all = data.form.permissions.iter().any(|it| it == "*");
    let title = t(if management { "management_permissions" } else { "permissions" });
    let boxes = permissions.into_iter().map(|permission| {
        let on = all || data.form.permissions.contains(&permission.name);
        let name = permission.name.clone();
        let words = (permission.label.as_str(), permission.help.as_str());
        explained(k, &format!("permission-{name}"), words, on, !read_only, move |s| {
            super::widgets::flip(&mut s.features.groupview.roles.form.permissions, &name);
        })
    });
    Some(group(k, &title, checks(boxes)))
}

fn editor_body(s: &State, k: &Kit) -> El {
    let data = &s.features.groupview.roles;
    let may = roles::editability(s);
    let locked = may.read_only || data.saving;
    let form = &data.form;
    let count = |key: &str, length: usize, max: usize| format!("{} ({length}/{max})", t(key));
    let name_label = count("name", form.name.text.chars().count(), NAME_MAX);
    let description_label = count("description", form.description.text.chars().count(), DESCRIPTION_MAX);
    let mut body = col().w_full().gap(12.0);
    if locked || may.details {
        body = body
            .child(group(k, &t("name"), note(k, &role_name(&form.name.text))));
        if !form.description.text.trim().is_empty() {
            body = body.child(group(k, &t("description"), note(k, &form.description.text)));
        }
    } else {
        body = body
            .child(input(k, "role-name", &name_label, &form.name, |s| &mut s.features.groupview.roles.form.name))
            .child(area(k, "role-description", &description_label, &form.description, 3, |s| {
                &mut s.features.groupview.roles.form.description
            }));
    }
    type Flip = fn(&mut roles_model::Form);
    let flags: [(&str, bool, bool, Flip); 4] = [
        ("self_assignable", form.self_assignable, may.flags, |f| f.self_assignable = !f.self_assignable),
        ("added_on_join", form.added_on_join, may.flags, |f| f.added_on_join = !f.added_on_join),
        ("requires_two_factor", form.requires_two_factor, may.details, |f| {
            f.requires_two_factor = !f.requires_two_factor;
        }),
        ("requires_purchase", form.requires_purchase, may.flags, |f| f.requires_purchase = !f.requires_purchase),
    ];
    let boxes = flags.into_iter().map(|(key, on, read_only, flip)| {
        let (label, help) = (t(key), t(&format!("{key}_description")));
        explained(k, &format!("role-{key}"), (&label, &help), on, !(locked || read_only), move |s| {
            flip(&mut s.features.groupview.roles.form);
        })
    });
    let body = body.child(checks(boxes));
    let read_only = locked || may.permissions;
    body.children(grid(s, k, false, read_only)).children(grid(s, k, true, read_only))
}

fn footer_bar(s: &State, k: &Kit) -> El {
    let data = &s.features.groupview.roles;
    let may = roles::editability(s);
    let viewer = roles::viewer(s);
    let mut bar = row().w_full().gap(8.0).pt(8.0).flex_wrap().items_center();
    if let Some(role) = roles::role(&data.rows, &data.selected) {
        if roles_model::can_toggle_own(role, &data.rows, &viewer) && !data.saving {
            let id = data.selected.clone();
            let label = t(if data.mine.contains(&id) { "remove_self" } else { "add_self" });
            bar = bar.child(button(k, "role-self", &label, ButtonVariant::Neutral, move |s, _| {
                roles::toggle_own(s, id.clone());
            }));
        }
    }
    bar = bar.child(spacer()).child(button(k, "role-back", &i18n::display("common.actions.cancel"), ButtonVariant::Neutral, |s, _| {
        roles::select(s, "");
    }));
    if data.saving {
        bar = bar.child(Spinner::new().build(k));
    } else if !may.read_only && !data.form.name.text.trim().is_empty() {
        let label = t(if data.selected == NEW { "create" } else { "save" });
        bar = bar.child(button(k, "role-save", &label, ButtonVariant::Contrast, |s, _| roles::save(s)));
    }
    bar
}

pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.groupview.roles;
    let editing = !data.selected.is_empty();
    let mut body = col().key("roles-dialog").w_full().shrink().min_h(0.0).gap(8.0);
    if editing {
        body = body.child(scrolling("role-editor", editor_body(s, k))).child(footer_bar(s, k));
    } else {
        let mut bar = row().w_full().gap(6.0).items_center();
        if roles::viewer(s).manage {
            bar = bar.child(button(k, "role-new", &t("new_role"), ButtonVariant::Neutral, |s, _| roles::select(s, NEW)));
        }
        bar = bar.child(spacer()).child(crate::ui::refresh_button(k, "role-refresh", false, |s, _| {
            roles::reload(s);
        }));
        body = body.child(bar);
        body = match &data.load {
            Load::Idle | Load::Loading if data.rows.is_empty() => {
                body.child(el().w_full().h(120.0).center().child(Spinner::new().build(k)))
            }
            Load::Failed(error) if data.rows.is_empty() => body.child(problem(k, error)),
            _ => body.child(scrolling("role-list", list_body(s, k))),
        };
    }
    let title = t(if roles::may_edit(&s.features.groupview.profile) { "header" } else { "view_header" });
    let group = str_of(&s.features.groupview.profile, "name");
    shell(k, layer, "group-roles", &title, group, 520.0, body);
}
