//! Privacy switches, the home world and the group worn on the profile.

use rune::{El, SurfaceFit, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde_json::{Value, json};

use super::{editor, host, model, widgets};
use crate::features::now::info;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

/// The label, the field, whether "on" means the field is false, and the two
/// toast keys.
const SWITCHES: [(&str, &str, bool, &str, &str); 4] = [
    (
        "dialog.user.info.avatar_cloning",
        "allowAvatarCopying",
        false,
        "dialog.user.success.avatar_cloning_setting_updated",
        "dialog.user.toast.failed_to_update_avatar_cloning_setting",
    ),
    (
        "dialog.user.info.booping",
        "isBoopingEnabled",
        false,
        "dialog.user.success.booping_setting_updated",
        "dialog.user.toast.failed_to_update_booping_setting",
    ),
    (
        "dialog.user.info.show_mutual_friends",
        "hasSharedConnectionsOptOut",
        true,
        "dialog.user.success.shared_connections_setting_updated",
        "dialog.user.toast.failed_to_update_shared_connections_setting",
    ),
    (
        "dialog.user.info.show_discord_connections",
        "hasDiscordFriendsOptOut",
        true,
        "dialog.user.success.discord_connections_setting_updated",
        "dialog.user.toast.failed_to_update_discord_connections_setting",
    ),
];

/// Booping is on unless VRChat says otherwise.
fn stored(user: &Value, field: &str) -> bool {
    match field {
        "isBoopingEnabled" => user.get(field).and_then(Value::as_bool) != Some(false),
        _ => model::flag(user, field),
    }
}

fn home_world(user: &Value) -> String {
    let home = model::text(user, "homeLocation");
    match parse_location(home).world_id {
        id if id.is_empty() => home.to_owned(),
        id => id,
    }
}

fn fetch_group(s: &mut State) {
    let me = s.store.me().to_owned();
    host::load(
        s,
        "app__vrchat_user_represented_group_get",
        move |host| async move { host::body(host.vrchat_remote().user_represented_group(me).await) },
        |s, result: Result<Value, String>, _tx| match result {
            Ok(group) => s.features.selfprofile.editor.represented = group,
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub(super) fn fetch(s: &mut State) {
    let user = host::me(s);
    let home = home_world(&user);
    if home.starts_with("wrld_") {
        info::load_world(s, home);
    }
    let me = s.store.me().to_owned();
    s.features.selfprofile.editor.groups.load = Load::Loading;
    host::load(
        s,
        "app__vrchat_group_user_groups_get",
        move |host| async move {
            let query = host::input(json!({ "userId": me }))?;
            host::body(host.groups().user_groups(query).await)
        },
        |s, result: Result<Value, String>, _tx| {
            let groups = &mut s.features.selfprofile.editor.groups;
            match result {
                Ok(rows) => {
                    groups.rows = rows.as_array().cloned().unwrap_or_default();
                    groups.load = Load::Ready;
                }
                Err(error) => groups.load = Load::Failed(error),
            }
        },
    );
    fetch_group(s);
    host::load(
        s,
        "app__current_log_location",
        |host| async move {
            serde_json::to_value(host.current_log_location_snapshot()).map_err(host::say)
        },
        |s, result: Result<Value, String>, _tx| {
            let here = result.ok().map(|snapshot| {
                parse_location(model::text(&snapshot, "location")).world_id
            });
            if let Some(here) = here.filter(|id| !id.is_empty()) {
                info::load_world(s, here.clone());
                s.features.selfprofile.editor.here = here;
            }
        },
    );
}

fn set_home(s: &mut State, location: String) {
    let done = i18n::display(if location.is_empty() {
        "dialog.world.toast.home_world_reset"
    } else {
        "message.world.home_updated"
    });
    host::patch(
        s,
        json!({ "homeLocation": location }),
        done,
        "dialog.world.toast.failed_to_update_home_world",
    );
}

fn represent(s: &mut State, group: String, on: bool) {
    let done = i18n::t("ui.selfprofile.representation_updated", "Represented group updated");
    host::change(
        s,
        "app__vrchat_group_representation_set",
        done,
        "dialog.group.toast.failed_to_update_group_representation",
        move |host| async move {
            let request = host::input(json!({ "groupId": group, "isRepresenting": on }))?;
            host::body(host.groups().set_representation(request).await)
        },
        |s, _: Value, _tx| fetch_group(s),
    );
}

fn world_name(s: &State, id: &str) -> String {
    s.features.now.info.world(id).map_or_else(|| id.to_owned(), |world| world.name.clone())
}

fn home(s: &State, k: &Kit, user: &Value) -> El {
    let me = &s.features.selfprofile;
    let home = home_world(user);
    let shown = if home.is_empty() {
        i18n::t("ui.selfprofile.no_home", "No home world set")
    } else {
        world_name(s, &home)
    };
    let shown = text(shown).font(k.ty.ui).color(k.c.text_base).truncate();
    let mut actions = Vec::new();
    let here = me.editor.here.clone();
    if !here.is_empty() && here != home {
        let spoken = i18n::t("ui.selfprofile.make_home", "Make {value} your home world")
            .replace("{value}", &world_name(s, &here));
        actions.push(
            Button::new(i18n::t("ui.selfprofile.use_current", "Use current world"))
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .help(spoken)
                .disabled(me.busy)
                .on_press(move |s: &mut State| set_home(s, here.clone()))
                .build(k)
                .key("home-here"),
        );
    }
    if !home.is_empty() {
        actions.push(
            Button::new(i18n::display("dialog.world.actions.reset_home"))
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .disabled(me.busy)
                .on_press(|s: &mut State| set_home(s, String::new()))
                .build(k)
                .key("home-reset"),
        );
    }
    let line = if crate::ui::phone() {
        let mut lines = col().w_full().gap(8.0).child(shown.w_full());
        if !actions.is_empty() {
            lines = lines.child(row().w_full().flex_wrap().gap(8.0).children(actions));
        }
        lines
    } else {
        let shown = shown.grow(1.0).shrink().min_w(0.0);
        row().w_full().gap(8.0).items_center().child(shown).children(actions)
    };
    widgets::block(k, &i18n::display("dialog.user.info.home_location"), None, line)
}

fn group_row(s: &State, k: &Kit, group: &Value) -> El {
    let pixels = s.ui.images.get(&s.backend, model::text(group, "iconUrl"), 28.0);
    let face = widgets::face(k, 28.0, pixels.clone(), SurfaceFit::Fill, &icons::BOXES);
    let face = match &pixels {
        Some(pixels) => crate::ui::sign(k, face, pixels),
        None => face,
    };
    row()
        .key(format!("represent-{}", group_id(group)))
        .w_full()
        .h(38.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(k.radius.sm)
        .child(face)
        .child(
            text(model::text(group, "name").to_owned())
                .font(k.ty.ui)
                .color(k.c.text_base)
                .truncate()
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
}

fn group_id(group: &Value) -> &str {
    match model::text(group, "groupId") {
        "" => model::text(group, "id"),
        id => id,
    }
}

fn group(s: &State, k: &Kit) -> El {
    let me = &s.features.selfprofile;
    let worn = group_id(&me.editor.represented).to_owned();
    let mut body = col().w_full().gap(2.0);
    if worn.is_empty() {
        body = body.child(widgets::note(
            k,
            &i18n::t("ui.selfprofile.no_group", "You are not representing a group."),
        ));
    }
    let groups = &me.editor.groups;
    if groups.load != Load::Ready {
        body = body.child(editor::waiting(k, &groups.load, |s, _| fetch(s)));
    }
    let mut rows: Vec<&Value> = groups.rows.iter().collect();
    rows.sort_by_key(|group| group_id(group) != worn);
    for entry in rows {
        let id = group_id(entry).to_owned();
        if id.is_empty() {
            continue;
        }
        let line = group_row(s, k, entry);
        // One is chosen by pressing it; only that one needs a button, to stop.
        body = body.child(if id == worn {
            let stop = Button::new(i18n::display("dialog.group.actions.unrepresent_tooltip"))
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .disabled(me.busy)
                .on_press(move |s: &mut State| represent(s, id.clone(), false))
                .build(k)
                .key("represent-stop");
            line.fill(k.c.hover).child(stop)
        } else if me.busy {
            line
        } else {
            line.role("button")
                .label(model::text(entry, "name").to_owned())
                .help(i18n::display("dialog.group.actions.represent_tooltip"))
                .hover_fill(k.c.hover)
                .on_press(move |s: &mut State| represent(s, id.clone(), true))
        });
    }
    widgets::block(k, &i18n::display("dialog.user.info.represented_group"), None, body)
}

pub(super) fn view(s: &State, k: &Kit) -> El {
    let user = host::me(s);
    let busy = s.features.selfprofile.busy;
    let switches = SWITCHES.map(|(label, field, inverted, done, failed)| {
        let on = stored(&user, field) != inverted;
        widgets::toggle(k, field, &i18n::display(label), on, busy, move |s, _tx| {
            // The new field value: flip what is shown, then undo the inversion.
            let value = !on != inverted;
            host::patch(s, json!({ field: value }), i18n::display(done), failed);
        })
    });
    col()
        .w_full()
        .gap(16.0)
        .child(col().w_full().children(switches))
        .child(home(s, k, &user))
        .child(group(s, k))
}
