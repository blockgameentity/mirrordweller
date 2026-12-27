//! The launch dialog: start VRChat in an instance, join it in the running game,
//! invite oneself or others, or copy its links.

use std::time::Duration;

use rune::Tx;
use vrcx_0_application::game::{InstanceLaunchInput, InstanceLaunchMode, InstanceLaunchOutcome};

use crate::backend::Host;
use crate::i18n;
use crate::location::{is_real_instance, ParsedLocation};
use crate::state::State;
use crate::ui::Confirm;
use crate::vrchatweburls::{launch_url, LaunchUrl};

use super::launch_avatars::{current_avatar, Avatar};
use super::{common, config, invite, send};

const AVATAR_TIMEOUT: Duration = Duration::from_secs(3);

/// Everything the dialog needs to know about the instance.
#[derive(Debug, Clone, Default)]
pub(super) struct Details {
    /// `world:instance`, what is launched and copied.
    pub location: String,
    pub url: String,
    pub short_url: String,
    pub short_name: String,
    /// The token that lets VRChat into the instance.
    pub token: String,
    pub world_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Vr,
    Desktop,
    InGame,
    SelfInvite,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Launch {
    pub generation: u64,
    pub tag: String,
    pub details: Option<Details>,
    pub busy: Option<Action>,
    pub game_running: bool,
    /// The avatar section is open.
    pub switching: bool,
    pub avatar: String,
    pub avatar_query: rune::TextEdit,
    pub avatars: Vec<Avatar>,
    pub avatars_loading: bool,
}

/// `world:instance` of a tag, or just the world.
pub(super) fn launch_location(tag: &str) -> String {
    let parsed = crate::location::parse_location(tag);
    match (parsed.world_id.is_empty(), parsed.instance_id.is_empty()) {
        (true, _) => tag.trim().to_owned(),
        (false, true) => parsed.world_id,
        (false, false) => format!("{}:{}", parsed.world_id, parsed.instance_id),
    }
}

/// What a link brought along to get into its instance with.
#[derive(Debug, Clone, Default)]
pub(super) struct Given {
    pub short_name: String,
    pub token: String,
}

/// The short name and token to start from: the link's own before the tag's.
fn tokens(given: Given, parsed_short_name: &str) -> (String, String) {
    let either = |first: String, second: &str| {
        let first = first.trim();
        if first.is_empty() { second.to_owned() } else { first.to_owned() }
    };
    let short_name = either(given.short_name, parsed_short_name);
    let token = either(given.token, &short_name);
    (short_name, token)
}

/// Fills in the links, asking VRChat for the short name when none came along.
async fn resolve(host: &Host, tag: String, given: Given) -> Result<Details, String> {
    let Some(parsed) = common::concrete(&tag).filter(|_| is_real_instance(&tag)) else {
        return Ok(Details { location: tag, ..Details::default() });
    };
    let (mut short_name, mut token) = tokens(given, &parsed.short_name);
    if token.is_empty() {
        let response = host
            .vrchat_remote()
            .instance_short_name(
                parsed.world_id.clone(),
                parsed.instance_id.clone(),
                String::new(),
            )
            .await;
        match common::vrchat_json(response) {
            Ok(json) => {
                short_name = common::field(&json, "shortName");
                token = if short_name.is_empty() {
                    common::field(&json, "secureName")
                } else {
                    short_name.clone()
                };
            }
            // The instance can still be launched by its location.
            Err(error) => tracing::warn!(%error, "could not resolve the instance's short name"),
        }
    }
    let world_name = send::world_name(host, &parsed.world_id).await;
    Ok(details(&tag, &parsed, short_name, token, world_name))
}

fn details(
    tag: &str,
    parsed: &ParsedLocation,
    short_name: String,
    token: String,
    world_name: String,
) -> Details {
    let url = launch_url(LaunchUrl {
        world_id: &parsed.world_id,
        instance_id: &parsed.instance_id,
        short_name: &short_name,
    });
    let short_url = if short_name.is_empty() {
        String::new()
    } else {
        format!("https://vrch.at/{short_name}")
    };
    Details {
        location: launch_location(tag),
        url,
        short_url,
        short_name,
        token,
        world_name,
    }
}

pub(super) fn current(s: &mut State, generation: u64) -> Option<&mut Launch> {
    s.features.invites.launch.as_mut().filter(|launch| launch.generation == generation)
}

pub(super) fn open(s: &mut State, location: &str, given: Given, _tx: &mut Tx) {
    let tag = location.trim().to_owned();
    if tag.is_empty() {
        return;
    }
    let generation = s.features.invites.next();
    let game_running =
        s.backend.host().map_or(s.store.connection.game_running, |host| host.is_game_running());
    let avatar = current_avatar(s);
    s.features.invites.launch = Some(Launch {
        generation,
        tag: tag.clone(),
        game_running,
        avatar,
        ..Launch::default()
    });
    s.backend.call(
        "app__vrchat_instance_short_name_get",
        move |host| async move { resolve(&host, tag, given).await },
        move |s, result, _tx| {
            let Some(launch) = current(s, generation) else { return };
            match result {
                Ok(details) => launch.details = Some(details),
                Err(error) => {
                    launch.details =
                        Some(Details { location: launch.tag.clone(), ..Details::default() });
                    s.ui.toasts.error(error);
                }
            }
        },
    );
}

/// Starts `action`, asking first when it would start a second game.
pub(super) fn act(s: &mut State, action: Action) {
    let Some(launch) = s.features.invites.launch.as_ref() else { return };
    if launch.busy.is_some() || launch.details.is_none() {
        return;
    }
    if matches!(action, Action::Vr | Action::Desktop) && launch.game_running {
        s.ui.confirm = Some(Confirm::new(
            i18n::display("host.launch_dialog.modal.launch_vrchat"),
            i18n::display(
                "host.launch_dialog.modal.vrchat_is_already_running_continue_launching_this_instance",
            ),
            i18n::display("host.launch_dialog.modal.launch"),
            move |s: &mut State, _tx: &mut Tx| run(s, action),
        ));
    } else {
        run(s, action);
    }
}

/// How an action ended, when it did not fail.
enum Done {
    Launched,
    Opened,
    SelfInvited { fell_back: bool },
}

fn run(s: &mut State, action: Action) {
    let current_id = current_avatar(s);
    let Some(launch) = s.features.invites.launch.as_mut() else { return };
    let Some(details) = launch.details.clone() else { return };
    let avatar = (launch.switching && !launch.avatar.is_empty() && launch.avatar != current_id)
        .then(|| launch.avatar.clone());
    launch.busy = Some(action);
    let generation = launch.generation;
    let switched = avatar.is_some();
    s.backend.call(
        match action {
            Action::Vr | Action::Desktop => "app__start_game",
            _ => "app__vrchat_instance_join",
        },
        move |host| async move {
            if let Some(avatar) = avatar {
                tokio::time::timeout(AVATAR_TIMEOUT, host.avatars().select(avatar))
                    .await
                    .map_err(|_| i18n::display("dialog.launch.avatar_switch.timeout"))?
                    .map_err(|error| error.to_string())?;
            }
            let token = if details.token.is_empty() {
                details.short_name.clone()
            } else {
                details.token.clone()
            };
            let mode = match action {
                Action::Vr | Action::Desktop => {
                    return start(&host, &details.location, &token, action == Action::Desktop)
                        .await
                        .map(|()| Done::Launched);
                }
                Action::InGame => InstanceLaunchMode::Auto,
                Action::SelfInvite => InstanceLaunchMode::SelfInviteOnly,
            };
            let outcome = host
                .instance_launch()
                .join(InstanceLaunchInput {
                    location: details.location.clone(),
                    short_name: token,
                    mode,
                })
                .await
                .map_err(|error| error.to_string())?;
            match outcome {
                InstanceLaunchOutcome::Opened => Ok(Done::Opened),
                InstanceLaunchOutcome::SelfInvited => {
                    Ok(Done::SelfInvited { fell_back: action == Action::InGame })
                }
                InstanceLaunchOutcome::Failed { reason } => Err(reason),
            }
        },
        move |s, result, _tx| {
            if let Some(launch) = current(s, generation) {
                launch.busy = None;
            }
            match result {
                Ok(done) => {
                    if switched {
                        s.ui.toasts.success(i18n::display("dialog.avatar.success.avatar_selected"));
                    }
                    match done {
                        Done::Launched => {
                            s.ui.toasts.success(i18n::display("common.label.vrchat_launched"));
                        }
                        Done::Opened => {}
                        Done::SelfInvited { fell_back } => {
                            if fell_back {
                                s.ui.toasts.error(i18n::display(
                                    "common.error.failed_open_instance_in_vrchat_falling_back_to_self_invite",
                                ));
                            }
                            s.ui.toasts.success(i18n::display("message.invite.self_sent"));
                        }
                    }
                    if action != Action::SelfInvite && current(s, generation).is_some() {
                        s.features.invites.launch = None;
                    }
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Starts the game at `location`, with the user's launch options.
pub(super) async fn start(host: &Host, location: &str, token: &str, desktop: bool) -> Result<(), String> {
    let rows = config::read(host)?;
    let url = vrc_launch_url(host, location, token).await;
    let mut arguments = vec![url];
    let extra = config::get(&rows, "launchArguments");
    if !extra.is_empty() {
        arguments.push(extra.to_owned());
    }
    if desktop {
        arguments.push("--no-vr".to_owned());
    }
    let arguments = arguments.join(" ");
    let path = config::get(&rows, "vrcLaunchPathOverride");
    let launched = if path.is_empty() {
        vrcx_0_host_desktop::game_launch::start_game(&arguments)
            .map_err(|error| error.to_string())?
    } else {
        host.start_game_from_path(path.to_owned(), arguments)
            .map_err(|error| error.to_string())?
    };
    if launched {
        Ok(())
    } else if path.is_empty() {
        Err(i18n::t(
            "ui.invites.game_not_found",
            "VRChat wasn't found on this computer. Set its path in VRChat launch options.",
        ))
    } else {
        Err(i18n::t(
            "ui.invites.game_path_failed",
            "VRChat couldn't be started from the path set in VRChat launch options.",
        ))
    }
}

/// The `vrchat://` address of an instance. A public instance needs a token of
/// its own rather than the one someone shared.
async fn vrc_launch_url(host: &Host, location: &str, token: &str) -> String {
    let Some(parsed) = common::concrete(location) else {
        return build_url(location, token);
    };
    let public = parsed.access_type == "public"
        || parsed.group_access_type.as_deref() == Some("public");
    let mut token = token.to_owned();
    if token.is_empty() || public {
        let response = host
            .vrchat_remote()
            .instance_short_name(parsed.world_id, parsed.instance_id, String::new())
            .await;
        if let Ok(json) = common::vrchat_json(response) {
            let short = common::field(&json, "shortName");
            token = if short.is_empty() { common::field(&json, "secureName") } else { short };
        }
    }
    build_url(location, &token)
}

pub(super) fn build_url(location: &str, token: &str) -> String {
    let mut url = format!("vrchat://launch?id={location}");
    if !token.is_empty() {
        url.push_str("&shortName=");
        url.push_str(token);
    }
    url
}

/// Opens the invite dialog for this instance.
pub(super) fn invite_others(s: &mut State, tx: &mut Tx) {
    let Some(details) = s.features.invites.launch.as_ref().and_then(|l| l.details.clone()) else {
        return;
    };
    let token = if details.token.is_empty() { details.short_name } else { details.token };
    invite::open_with(s, details.location, token, details.world_name, tx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_links_own_token_wins() {
        let given = |short: &str, token: &str| Given {
            short_name: short.into(),
            token: token.into(),
        };
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(tokens(given("s", "t"), "p"), pair("s", "t"));
        assert_eq!(tokens(given("", "t"), "p"), pair("p", "t"));
        assert_eq!(tokens(given("s", ""), ""), pair("s", "s"));
        assert_eq!(tokens(given("", ""), ""), pair("", ""));
    }
}
