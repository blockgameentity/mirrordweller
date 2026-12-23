//! The avatar search providers: which there are, which is used, and asking it.

use std::sync::Arc;

use rune::{El, TextEdit, col, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, IconButton, IconButtonVariant, Kit, TextInput};
use serde_json::Value;
use vrcx_0_contracts::{ConfigWriteEntry, resolve_config_key};

use super::model;
use crate::backend::Host;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const DEFAULT: &str = "https://api.avtrdb.com/v3/avatar/search/vrcx";
const ENABLED_KEY: &str = "avatarRemoteDatabase";
const LIST_KEY: &str = "VRCX_avatarRemoteDatabaseProviderList";
const CHOSEN_KEY: &str = "VRCX_avatarRemoteDatabaseProvider";

#[derive(Debug, Clone, Default)]
pub struct Config {
    pub enabled: bool,
    pub list: Vec<String>,
    pub selected: String,
    /// The dialog's inputs, while it is open.
    pub editing: Option<Vec<TextEdit>>,
}

impl Config {
    pub fn usable(&self) -> bool {
        self.enabled && !self.selected.is_empty()
    }
}

/// Trims, drops dead and repeated addresses, and moves old ones forward.
pub fn normalize(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entry in list {
        let url = match entry.trim() {
            "https://avtr.just-h.party/vrcx_search.php" => continue,
            "https://api.avtrdb.com/v1/avatar/search/vrcx"
            | "https://api.avtrdb.com/v2/avatar/search/vrcx" => DEFAULT,
            url => url,
        };
        if !url.is_empty() && !out.iter().any(|known| known == url) {
            out.push(url.to_owned());
        }
    }
    out
}

fn write(host: &Host, entries: &[(&str, String)]) -> Result<(), String> {
    let entries = entries
        .iter()
        .filter_map(|(key, value)| {
            serde_json::from_value::<ConfigWriteEntry>(serde_json::json!({
                "key": resolve_config_key(key),
                "value": value,
            }))
            .ok()
        })
        .collect();
    host.config_set_values(entries).map_err(|error| error.to_string())
}

pub fn read(host: &Host) -> Result<Config, String> {
    let chosen = host.config_string(CHOSEN_KEY, "");
    let stored = host.config_string(LIST_KEY, "");
    let mut list: Vec<String> =
        serde_json::from_str(&stored).unwrap_or_else(|_| vec![DEFAULT.to_owned()]);
    if !chosen.is_empty() && !list.contains(&chosen) {
        list.push(chosen.clone());
    }
    let list = normalize(&list);
    let written = serde_json::to_string(&list).map_err(|error| error.to_string())?;
    if written != stored {
        write(host, &[(LIST_KEY, written)])?;
    }
    let selected = if list.contains(&chosen) {
        chosen
    } else {
        list.first().cloned().unwrap_or_default()
    };
    let enabled = host.config_bool(ENABLED_KEY, true) && !list.is_empty();
    Ok(Config { enabled, list, selected, editing: None })
}

/// The id a provider counts requests by.
fn vrcx_id(host: &Host) -> Result<String, String> {
    let id = host.config_string("id", "");
    if !id.is_empty() {
        return Ok(id);
    }
    use std::hash::{BuildHasher, Hasher};
    // Each `RandomState` is seeded from the system's randomness.
    let word = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let hex = format!("{:016x}{:016x}", word(), word());
    let id = format!(
        "{}-{}-4{}-a{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    );
    write(host, &[("id", id.clone())])?;
    Ok(id)
}

/// The provider address with the query and the row limit added.
pub fn address(provider: &str, query: &str) -> String {
    let mut encoded = String::new();
    for byte in query.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    let join = if provider.contains('?') { '&' } else { '?' };
    format!("{provider}{join}search={encoded}&n=5000")
}

pub async fn search(host: Arc<Host>, provider: String, query: String) -> Result<Vec<Value>, String> {
    let id = vrcx_id(&host)?;
    let response = host
        .external_api()
        .avatar_search(address(&provider, &query), id)
        .await
        .map_err(|error| error.to_string())?;
    if response.status != 200 {
        return Err(if response.server_blocked {
            i18n::display("view.search.toast.avatar_provider_blocked")
        } else {
            i18n::display_with(
                "view.search.toast.avatar_search_http_error",
                &[("status", &response.status.to_string())],
            )
        });
    }
    let data: Value = serde_json::from_str(&response.data).unwrap_or(Value::Null);
    let Some(rows) = data.as_array() else {
        return Err(i18n::t(
            "ui.worlds.provider_bad_answer",
            "The provider sent something that is not a list of avatars.",
        ));
    };
    Ok(rows.iter().map(model::avatar).collect())
}

pub fn choose(s: &mut State, provider: String) {
    s.ui.open = None;
    let page = &mut s.features.worlds.discover;
    page.providers.selected = provider.clone();
    page.avatars.reset();
    s.backend.blocking(
        "app__config_set_values",
        move |host| write(host, &[(CHOSEN_KEY, provider)]),
        report,
    );
}

fn report(s: &mut State, result: Result<(), String>, _tx: &mut rune::Tx) {
    if let Err(error) = result {
        s.ui.toasts.error(format!(
            "{}: {error}",
            i18n::display(
                "component.avatar_provider_settings.toast.failed_to_save_avatar_providers"
            )
        ));
    }
}

pub fn edit(s: &mut State) {
    s.ui.open = None;
    let config = &mut s.features.worlds.discover.providers;
    let mut inputs: Vec<TextEdit> =
        config.list.iter().map(|url| TextEdit::new(url.clone())).collect();
    if inputs.is_empty() {
        inputs.push(TextEdit::default());
    }
    config.editing = Some(inputs);
}

/// Stores what the inputs say.
pub fn save(s: &mut State) {
    let config = &mut s.features.worlds.discover.providers;
    let Some(inputs) = &config.editing else { return };
    let typed: Vec<String> = inputs.iter().map(|input| input.text.clone()).collect();
    let list = normalize(&typed);
    if list == config.list {
        return;
    }
    config.list = list.clone();
    config.enabled = !list.is_empty();
    if !list.contains(&config.selected) {
        config.selected = list.first().cloned().unwrap_or_default();
    }
    let (enabled, selected) = (config.enabled, config.selected.clone());
    s.backend.blocking(
        "app__config_set_values",
        move |host| {
            let list = serde_json::to_string(&list).map_err(|error| error.to_string())?;
            write(
                host,
                &[(ENABLED_KEY, enabled.to_string()), (LIST_KEY, list), (CHOSEN_KEY, selected)],
            )
        },
        report,
    );
}

fn close(s: &mut State) {
    save(s);
    s.features.worlds.discover.providers.editing = None;
}

pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(inputs) = &s.features.worlds.discover.providers.editing else { return };
    let title = i18n::display("dialog.avatar_database_provider.header");
    let mut body = col().w_full().gap(8.0);
    for (at, input) in inputs.iter().enumerate() {
        let number = (at + 1).to_string();
        let remove = i18n::display_with(
            "accessibility.remove_avatar_provider",
            &[("number", &number)],
        );
        let field = TextInput::new(input)
            .placeholder(DEFAULT)
            .label(format!("{title} {number}"))
            .width(Some(400.0))
            .on_change(|s: &mut State, _tx| save(s))
            .on_edit(move |s: &mut State| -> &mut TextEdit {
                let config = &mut s.features.worlds.discover.providers;
                let inputs = config.editing.get_or_insert_with(Vec::new);
                if inputs.len() <= at {
                    inputs.resize_with(at + 1, TextEdit::default);
                }
                &mut inputs[at]
            })
            .build(k)
            .key(format!("provider-{at}"));
        let button = IconButton::new(&icons::X)
            .variant(IconButtonVariant::GhostMuted)
            .label(remove.clone())
            .help(remove)
            .on_press(move |s: &mut State| {
                let editing = s.features.worlds.discover.providers.editing.as_mut();
                if let Some(inputs) = editing.filter(|inputs| at < inputs.len()) {
                    inputs.remove(at);
                }
                save(s);
            })
            .build(k)
            .key(format!("provider-remove-{at}"));
        body = body.child(row().w_full().gap(6.0).items_center().child(field).child(button));
    }
    body = body.child(
        row().child(
            Button::new(i18n::display("dialog.avatar_database_provider.add_provider"))
                .icon(&icons::PLUS)
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut State| {
                    if let Some(inputs) = s.features.worlds.discover.providers.editing.as_mut() {
                        inputs.push(TextEdit::default());
                    }
                })
                .build(k)
                .key("provider-add"),
        ),
    );
    let description = text(i18n::display("dialog.avatar_database_provider.description"))
        .font(k.ty.small)
        .color(k.c.text_muted)
        .wrap();
    Dialog::new("providers", title)
        .open(true)
        .width(480.0)
        .child(col().w_full().gap(10.0).child(description).child(body))
        .on_close(close)
        .build(k, layer);
}

/// Takes what is stored now, which Settings may have changed. Avatar results
/// from another provider are dropped.
pub fn refresh(s: &mut State, stored: Config) {
    let page = &mut s.features.worlds.discover;
    // An open dialog keeps what is being typed.
    if page.providers.editing.is_some() {
        return;
    }
    if stored.usable() != page.providers.usable() || stored.selected != page.providers.selected {
        page.avatars.reset();
    }
    page.providers = stored;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_provider_addresses_are_moved_or_dropped() {
        let list = [
            " https://api.avtrdb.com/v1/avatar/search/vrcx ",
            "https://api.avtrdb.com/v2/avatar/search/vrcx",
            "https://avtr.just-h.party/vrcx_search.php",
            "",
            "https://example.invalid/s",
        ]
        .map(str::to_owned);
        assert_eq!(normalize(&list), [DEFAULT, "https://example.invalid/s"]);
    }

    #[test]
    fn the_query_is_encoded_into_the_address() {
        assert_eq!(address("https://x/s", "a b&c"), "https://x/s?search=a%20b%26c&n=5000");
        assert_eq!(address("https://x/s?k=1", "a"), "https://x/s?k=1&search=a&n=5000");
    }

    #[test]
    fn a_provider_changed_in_settings_replaces_the_old_one() {
        let mut s = State::default();
        let stored = |url: &str| Config {
            enabled: true,
            list: vec![url.to_owned()],
            selected: url.to_owned(),
            editing: None,
        };
        refresh(&mut s, stored("https://a.example"));
        s.features.worlds.discover.avatars.query = Some("fox".to_owned());
        refresh(&mut s, stored("https://b.example"));
        assert_eq!(s.features.worlds.discover.providers.selected, "https://b.example");
        assert_eq!(s.features.worlds.discover.avatars.query, None);
    }
}
