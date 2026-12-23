//! The MCP server assistants connect to: its switches, port and token, and
//! the instructions for each client.

use std::future::Future;
use std::sync::Arc;

use rune::{El, TextEdit, Tx, col, text};
use rune_kit::{Kit, SegmentedControl, TextInput};
use vrcx_0_mcp::{McpInstallClient, McpServerState, McpServerStatus};

use super::api::typed_port;
use super::{Open, dialog};
use crate::backend::Host;
use crate::features::settings::rows;
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;

const PREFIX: &str = "view.settings.integrations.mcp_server";

#[derive(Debug, Clone, Default)]
pub struct Data {
    status: Option<McpServerStatus>,
    port: TextEdit,
    busy: bool,
    error: Option<String>,
    client: usize,
}

#[derive(Clone, Copy)]
enum Snippet {
    Remote,
    Command,
    Generic,
    Codex,
    Opencode,
}

struct Client {
    name: &'static str,
    guide: &'static str,
    install: Option<McpInstallClient>,
    snippet: Option<Snippet>,
}

const fn client(
    name: &'static str,
    guide: &'static str,
    install: Option<McpInstallClient>,
    snippet: Option<Snippet>,
) -> Client {
    Client { name, guide, install, snippet }
}

/// The last one has no name of its own: "another client".
const CLIENTS: [Client; 9] = [
    client("Claude Desktop", "claude_desktop", None, Some(Snippet::Remote)),
    client("Claude Code", "claude_code", None, Some(Snippet::Command)),
    client("Cherry Studio", "cherry_studio", Some(McpInstallClient::CherryStudio), None),
    client("Codex", "codex", None, Some(Snippet::Codex)),
    client("opencode", "opencode", None, Some(Snippet::Opencode)),
    client("Cursor", "cursor", Some(McpInstallClient::Cursor), Some(Snippet::Generic)),
    client("VS Code", "vscode", Some(McpInstallClient::VsCode), None),
    client("LM Studio", "lm_studio", Some(McpInstallClient::LmStudio), Some(Snippet::Generic)),
    client("", "other", None, Some(Snippet::Generic)),
];

fn data(s: &mut State) -> &mut Data {
    &mut s.features.settings.custom.mcp
}

fn words(key: &str) -> String {
    i18n::display(&format!("{PREFIX}.{key}"))
}

fn apply(s: &mut State, status: McpServerStatus) {
    let data = self::data(s);
    if let Some(port) = status.port {
        data.port = TextEdit::new(port.to_string());
    }
    data.error = status.last_error.clone();
    data.status = Some(status);
}

/// Runs a change and shows the status it answers with.
fn run<F, Fut>(s: &mut State, command: &'static str, done: Option<&'static str>, action: F)
where
    F: FnOnce(Arc<Host>) -> Fut + Send + 'static,
    Fut: Future<Output = Result<McpServerStatus, String>> + Send + 'static,
{
    self::data(s).busy = true;
    s.backend.call(
        command,
        move |host| async move {
            let kept = host.clone();
            match action(host).await {
                Ok(status) => Ok::<_, String>((Some(status), None)),
                Err(error) => Ok((kept.mcp().status().await.ok(), Some(error))),
            }
        },
        move |s, result, _tx| {
            self::data(s).busy = false;
            let (status, error) = match result {
                Ok(answer) => answer,
                Err(error) => (None, Some(error)),
            };
            if let Some(status) = status {
                apply(s, status);
            }
            if let Some(error) = error {
                self::data(s).error.get_or_insert_with(|| error.clone());
                s.ui.toasts.error(error);
            } else if let Some(done) = done {
                s.ui.toasts.success(words(done));
            }
        },
    );
}

pub fn load(s: &mut State) {
    run(s, "app__mcp_server_status", None, |host| async move {
        host.mcp().status().await.map_err(|error| error.to_string())
    });
}

fn apply_port(s: &mut State, _tx: &mut Tx) {
    let Some(port) = typed_port(&self::data(s).port.text) else {
        s.ui.toasts.error(words("port_invalid"));
        return;
    };
    run(s, "app__mcp_server_set_port", None, move |host| async move {
        host.mcp().set_port(port).await.map_err(|error| error.to_string())
    });
}

#[derive(Clone, Copy)]
enum Flag {
    Enabled,
    Lan,
    Writes,
}

fn set_flag(s: &mut State, flag: Flag, on: bool) {
    if self::data(s).busy {
        return;
    }
    let command = match flag {
        Flag::Enabled => "app__mcp_server_set_enabled",
        Flag::Lan => "app__mcp_server_set_allow_lan_connections",
        Flag::Writes => "app__mcp_server_set_allow_vrchat_writes",
    };
    run(s, command, None, move |host| async move {
        let server = host.mcp();
        match flag {
            Flag::Enabled => server.set_enabled(on).await,
            Flag::Lan => server.set_allow_lan_connections(on).await,
            Flag::Writes => server.set_allow_vrchat_writes(on).await,
        }
        .map_err(|error| error.to_string())
    });
}

fn switch(k: &Kit, key: &str, label: &str, on: bool, flag: Flag) -> El {
    rows::switch(k, key, label, on, move |s, value, _tx| set_flag(s, flag, value))
}

#[must_use]
pub fn row(s: &State, k: &Kit, entry: &Entry) -> Option<El> {
    let data = &s.features.settings.custom.mcp;
    let status = data.status.as_ref();
    let label = i18n::display(entry.label_key);
    let mut detail = entry.description_key.map(i18n::display);
    let control = match entry.id {
        "ai.mcp.enabled" => {
            let on = status.is_some_and(|status| status.enabled);
            switch(k, "switch:mcp", &label, on, Flag::Enabled)
        }
        "ai.mcp.allow-lan" => {
            let on = status.is_some_and(|status| status.allow_lan_connections);
            switch(k, "switch:mcp-lan", &label, on, Flag::Lan)
        }
        "ai.mcp.allow-vrchat-writes" => {
            // Writing needs a running server.
            if status.is_some_and(|status| status.enabled) {
                let on = status.is_some_and(|status| status.allow_vrchat_writes);
                switch(k, "switch:mcp-writes", &label, on, Flag::Writes)
            } else {
                text(words("status.disabled")).font(k.ty.small).color(k.c.text_muted)
            }
        }
        "ai.mcp.connect" => {
            if status.is_some_and(|status| status.client_config.is_some()) {
                rows::button(k, "mcp-connect", &words("connect_client_action"), |s, _tx| {
                    s.features.settings.custom.open = Open::Connect;
                })
            } else {
                text(words("status.disabled")).font(k.ty.small).color(k.c.text_muted)
            }
        }
        "ai.mcp.port" => {
            let field = TextInput::new(&data.port)
                .label(label.clone())
                .width(Some(90.0))
                .on_edit(|s: &mut State| &mut self::data(s).port)
                .on_submit(apply_port)
                .build(k)
                .key("mcp-port");
            let apply = rows::button(k, "mcp-port-apply", &words("port_apply"), apply_port);
            rows::controls([field, apply])
        }
        "ai.mcp.status" => {
            let state = match status.map(|status| &status.state) {
                None => "loading",
                Some(McpServerState::Disabled) => "disabled",
                Some(McpServerState::Running) => "running",
            };
            detail = data.error.clone().or_else(|| {
                let status = status?;
                Some(i18n::display_with(
                    &format!("{PREFIX}.port_active_connections"),
                    &[
                        ("port", &status.port?.to_string()),
                        ("count", &status.active_connections.to_string()),
                    ],
                ))
            });
            rows::controls([
                text(words(&format!("status.{state}"))).font(k.ty.small).color(k.c.text_muted),
                rows::button(k, "mcp-refresh", &i18n::display("common.actions.refresh"), |s, _tx| {
                    load(s);
                }),
            ])
        }
        "ai.mcp.token" => {
            let token = status.map(|status| status.token.clone()).unwrap_or_default();
            let shown = text(token.clone()).font(k.ty.small).color(k.c.text_base).max_w(300.0).wrap();
            let copy = rows::button(k, "mcp-copy", &i18n::display("common.actions.copy"), move |_s, tx| {
                if !token.is_empty() {
                    tx.copy(token.clone());
                }
            });
            rows::controls([shown, copy])
        }
        "ai.mcp.rotate-token" => rows::button(k, "mcp-rotate", &words("rotate_token"), |s, _tx| {
            if !self::data(s).busy {
                run(s, "app__mcp_server_rotate_token", Some("token_rotated"), |host| async move {
                    host.mcp().rotate_token().await.map_err(|error| error.to_string())
                });
            }
        }),
        _ => return None,
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

fn install(s: &mut State, which: McpInstallClient) {
    s.backend.call(
        "app__mcp_server_open_client_install",
        move |host| async move {
            let url =
                host.mcp().client_install_url(which).await.map_err(|error| error.to_string())?;
            tokio::task::spawn_blocking(move || {
                vrcx_0_host_desktop::shell_actions::open_secret_uri(&url)
            })
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn connect(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.settings.custom.mcp;
    let Some(status) = &data.status else { return };
    let Some(snippets) = &status.client_config else { return };
    let chosen = data.client.min(CLIENTS.len() - 1);
    let names: Vec<String> = CLIENTS
        .iter()
        .map(|client| {
            if client.name.is_empty() { words("client_other") } else { client.name.to_owned() }
        })
        .collect();
    let client = &CLIENTS[chosen];
    let tabs = SegmentedControl::new(&names, Some(chosen))
        .label(words("connect_client"))
        .on_pick(|s: &mut State, index, _tx| self::data(s).client = index)
        .build(k)
        .key("mcp-clients");
    let mut body = vec![
        rows::note(k, &words("connect_dialog_description")),
        rune::row().w_full().flex_wrap().child(tabs),
        rows::note(k, &words(&format!("guide.{}", client.guide))),
    ];
    if let Some(which) = client.install {
        let label = i18n::display_with(
            &format!("{PREFIX}.install_in_client"),
            &[("client", client.name)],
        );
        let button = rows::button(k, "mcp-install", &label, move |s, _tx| install(s, which));
        body.push(rune::row().w_full().child(button));
        body.push(rows::note(k, &words("install_requires_client")));
    }
    if let Some(snippet) = client.snippet {
        let code = match snippet {
            Snippet::Remote => &snippets.mcp_remote_json,
            Snippet::Command => &snippets.claude_code_command,
            Snippet::Generic => &snippets.generic_json,
            Snippet::Codex => &snippets.codex_toml,
            Snippet::Opencode => &snippets.opencode_json,
        }
        .clone();
        body.push(
            col()
                .key("mcp-snippet")
                .w_full()
                .max_h(260.0)
                .padding(10.0)
                .radius(8.0)
                .fill(k.c.surface_raised)
                .scroll(rune::ScrollSpec::default())
                .child(text(code.clone()).font(k.ty.small).color(k.c.text_base).wrap()),
        );
        let copy = rows::button(k, "mcp-snippet-copy", &i18n::display("common.actions.copy"), move |_s, tx| {
            tx.copy(code.clone());
        });
        body.push(rune::row().w_full().child(copy));
        if status.allow_lan_connections {
            body.push(rows::note(k, &words("lan_placeholder_note")));
        }
    }
    dialog(k, layer, "settings-mcp-connect", words("connect_client"), 760.0, body);
}
