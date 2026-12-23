//! Opening the new-instance form, remembering it and creating the room.

use std::collections::HashMap;

use rune::Tx;
use vrcx_0_application::game::{InstanceLaunchInput, InstanceLaunchMode, InstanceLaunchOutcome};

use super::create_model::{Form, Preset};

use super::model::answer;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;

pub fn open(s: &mut State, self_invite: bool, preset: Preset) {
    let seed = format!("{:05}", chrono::Utc::now().timestamp_subsec_micros() % 99_999 + 1);

    let me = s.store.me().to_owned();
    let wv = &mut s.features.worldview;
    let mut draft = Form { self_invite, seed: seed.clone(), ..Form::default() };
    preset.apply(&mut draft);
    wv.create = Some(draft);

    let generation = wv.generation;
    if wv.rooms.categories.is_empty() {
        super::instance_data::load(s);
    }
    let owner = me.clone();
    s.backend.blocking(
        "app__config_list_values",
        |host| host.local_data().config_list_values().map_err(|error| error.to_string()),
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let stored: HashMap<String, String> = match result {
                Ok(rows) => rows.into_iter().map(|row| (row.key, row.value)).collect(),
                Err(error) => {
                    s.ui.toasts.error(format!(
                        "{}: {error}",
                        i18n::display("dialog.world.toast.failed_to_load_new_instance_settings")
                    ));
                    HashMap::new()
                }
            };
            if let Some(form) = s.features.worldview.create.as_mut() {
                let groups = std::mem::take(&mut form.groups);
                *form = Form::restored(&stored, &owner, self_invite, seed);
                preset.apply(form);
                form.groups = groups;

            }
        },
    );
    my_groups(s, me);
}

fn my_groups(s: &mut State, me: String) {
    let generation = s.features.worldview.generation;
    s.backend.call(
        "app__vrchat_user_groups_get",
        move |host| async move {
            let input = serde_json::from_value(serde_json::json!({ "userId": me }))
                .map_err(|error| error.to_string())?;
            host.groups().user_groups(input).await.map_err(|error| error.to_string())
        },
        move |s, result: Result<_, String>, _| {
            let Ok(json) = result.and_then(|r| answer(r.status, &r.data)) else {
                return;
            };
            if !s.features.worldview.is(generation) {
                return;
            }
            let mut groups: Vec<(String, String)> = json
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|group| {
                    let id = group["groupId"].as_str().or_else(|| group["id"].as_str())?;
                    Some((id.to_owned(), group["name"].as_str().unwrap_or(id).to_owned()))
                })
                .collect();
            groups.sort_by_key(|(_, name)| name.to_lowercase());
            if let Some(form) = s.features.worldview.create.as_mut() {
                form.groups = groups;
            }
        },
    );
}

pub fn close(s: &mut State) {
    remember(s);
    s.features.worldview.create = None;
    s.ui.open = None;
}

/// Changes the form and remembers it.
pub fn change(s: &mut State, apply: impl FnOnce(&mut Form)) {
    if let Some(form) = s.features.worldview.create.as_mut() {
        apply(form);
    }
    remember(s);
}

pub fn remember(s: &mut State) {
    let me = s.store.me().to_owned();
    let Some(rows) = s.features.worldview.create.as_ref().filter(|form| form.ready).map(|form| form.rows(&me))
    else {
        return;
    };
    s.backend.send("app__config_set_values", move |host| async move { host.config_set_values(rows) });
}

pub fn submit(s: &mut State, _: &mut Tx) {
    change(s, Form::add_preset);
    let me = s.store.me().to_owned();
    let wv = &mut s.features.worldview;
    let world = wv.id.clone();
    let Some(form) = wv.create.as_mut().filter(|form| form.ready && !form.submitting) else {
        return;
    };
    let request = match form.request(&world, &me, &wv.rooms.categories, &wv.rooms.vibes) {
        Ok(request) => request,
        Err(error) => return s.ui.toasts.error(error),
    };
    let self_invite = form.self_invite;
    form.submitting = true;
    let generation = wv.generation;
    s.backend.call(
        "app__vrchat_instance_create",
        move |host| async move {
            let response = host.vrchat_remote().instance_create(request).await.map_err(|e| e.to_string())?;
            let json = answer(response.status, &response.data)?;
            let text = |key: &str| json[key].as_str().unwrap_or_default().to_owned();
            let id = text("id");
            let location = [text("location"), if id.contains(':') { id } else { String::new() }]
                .into_iter()
                .find(|value| !value.is_empty())
                .or_else(|| {
                    let instance = text("instanceId");
                    (!instance.is_empty()).then(|| format!("{world}:{instance}"))
                })
                .ok_or_else(|| {
                    i18n::display(
                        "dialog.world.label.the_instance_was_created_but_vrchat_did_not_return_a_launch_location",
                    )
                })?;
            let mut short = text("shortName");
            let parsed = parse_location(&location);
            if short.is_empty() {
                // Only makes the link shorter, so a failure is not one.
                let found = host
                    .vrchat_remote()
                    .instance_short_name(parsed.world_id.clone(), parsed.instance_id.clone(), String::new())
                    .await
                    .ok()
                    .and_then(|r| answer(r.status, &r.data).ok());
                short = found.and_then(|it| it["shortName"].as_str().map(str::to_owned)).unwrap_or_default();
            }
            Ok::<_, String>((location, short))
        },
        move |s, result: Result<(String, String), String>, tx| {
            if !s.features.worldview.is(generation) {
                return;
            }
            match result {
                Ok((location, short)) => {
                    close(s);
                    super::instance_data::detail(s, location.clone());
                    super::load::refresh(s);
                    if self_invite {
                        follow(s, location, short);
                    } else {
                        s.ui.toasts.success(i18n::display("dialog.world.success.instance_created"));
                        crate::features::invites::launch(s, &location, tx);
                    }
                }
                Err(error) => {
                    if let Some(form) = s.features.worldview.create.as_mut() {
                        form.submitting = false;
                    }
                    s.ui.toasts.error(error);
                }
            }
        },
    );
}

/// Opens the new room in the running game, or invites me to it.
fn follow(s: &mut State, location: String, short: String) {
    let parsed = parse_location(&location);
    let running = s.store.connection.game_running;
    let input = InstanceLaunchInput {
        location: format!("{}:{}", parsed.world_id, parsed.instance_id),
        short_name: short,
        mode: if running { InstanceLaunchMode::Auto } else { InstanceLaunchMode::SelfInviteOnly },
    };
    s.backend.call(
        "app__vrchat_instance_join",
        move |host| async move { host.instance_launch().join(input).await },
        move |s, result, tx| {
            let error = match result {
                Ok(InstanceLaunchOutcome::Opened) => {
                    return s.ui.toasts.success(i18n::display("dialog.world.success.vrchat_launch_request_sent"));
                }
                Ok(InstanceLaunchOutcome::SelfInvited) => {
                    return s
                        .ui
                        .toasts
                        .success(i18n::display("dialog.world.success.instance_created_and_self_invite_sent"));
                }
                Ok(InstanceLaunchOutcome::Failed { reason }) => reason,
                Err(error) => error,
            };
            s.ui.toasts.error(i18n::display_with(
                "dialog.world.toast.instance_created_but_self_invite_failed_value",
                &[("value", &error)],
            ));
            crate::features::invites::launch(s, &location, tx);
        },
    );
}

/// The legacy tab's buttons: the room exists as soon as someone goes there.
pub fn legacy(s: &mut State, location: &str, mode: InstanceLaunchMode) {
    remember(s);
    super::instance_actions::launch(s, location, mode);
}
