//! What the About dialog loads: contributors and the licence notices.

use std::collections::HashMap;
use std::path::Path;

use rune::{TextEdit, Tx};
use serde_json::Value;

use super::common::{self, str_at};
use crate::state::State;

const CONTRIBUTORS: &str =
    "https://api.github.com/repos/Map1en/VRCX-0/contributors?per_page=100";

#[derive(Debug, Clone, Default)]
pub(super) struct About {
    /// `None` until they arrive.
    pub contributors: Option<Result<Vec<Value>, ()>>,
    /// The licence notices are shown instead of the About page.
    pub licences: bool,
    pub search: TextEdit,
    /// The generated manifest, when the build ships one.
    pub manifest: Option<Result<Value, ()>>,
    /// The picked package's id.
    pub selected: String,
}

fn data(s: &mut State) -> &mut About {
    &mut s.features.maintenance.about
}

pub(super) fn load(s: &mut State) {
    data(s).licences = false;
    if matches!(data(s).contributors, Some(Ok(_))) {
        return;
    }
    data(s).contributors = None;
    s.backend.call(
        "app__external_api_github_contributors_get",
        |host| async move {
            let accept = ("Accept".to_owned(), "application/vnd.github+json".to_owned());
            let response = host
                .external_api()
                .github_contributors(CONTRIBUTORS.into(), HashMap::from([accept]))
                .await
                .map_err(|error| error.to_string())?;
            if response.status != 200 {
                return Err(format!("GitHub answered {}", response.status));
            }
            serde_json::from_str::<Value>(&response.data).map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            data(s).contributors = Some(result.map(|list| people(&list)).map_err(|_| ()));
        },
    );
}

/// The contributors who are people.
pub(super) fn people(list: &Value) -> Vec<Value> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter(|person| {
            let login = str_at(person, "login");
            !login.is_empty()
                && person["type"] != "Bot"
                && login != "fossabot"
                && !login.ends_with("[bot]")
        })
        .cloned()
        .collect()
}

pub(super) fn show_licences(s: &mut State, _tx: &mut Tx) {
    data(s).licences = true;
    if matches!(data(s).manifest, Some(Ok(_))) {
        return;
    }
    data(s).manifest = None;
    s.backend.blocking(
        "read_third_party_licenses",
        |_host| {
            let exe = std::env::current_exe().map_err(|error| error.to_string())?;
            let folder = exe.parent().ok_or("the program has no folder")?;
            // Linux packages keep it in share/ next to bin/.
            // Android unpacks it from the APK, and the program there is the system's own.
            let unpacked = vrcx_0_platform::mobile::files_dir().unwrap_or(folder);
            read_manifest(unpacked)
                .or_else(|_| read_manifest(&folder.join("../share/mirrordweller")))
                // And a macOS app in its Resources.
                .or_else(|_| read_manifest(&folder.join("../Resources")))
        },
        |s, result, _tx| {
            let manifest = result.map_err(|_| ());
            data(s).selected = manifest
                .as_ref()
                .ok()
                .map(|manifest| str_at(&manifest["entries"][0], "id").to_owned())
                .unwrap_or_default();
            data(s).manifest = Some(manifest);
        },
    );
}

/// The manifest the release build writes (`cargo run -p mirrordweller-licenses -- --app <folder>/licenses`).
pub(super) fn read_manifest(folder: &Path) -> Result<Value, String> {
    let path = folder.join("licenses").join("third-party-licenses.json");
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

/// Entries whose name, version, licence or project matches `query`.
pub(super) fn matching<'a>(manifest: &'a Value, query: &str) -> Vec<&'a Value> {
    let query = query.trim().to_lowercase();
    manifest["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| {
            query.is_empty()
                || ["name", "version", "license", "sourceLabel"]
                    .iter()
                    .any(|key| str_at(entry, key).to_lowercase().contains(&query))
                || entry["projects"]
                    .to_string()
                    .to_lowercase()
                    .contains(&query)
        })
        .collect()
}

/// An entry's notice, stored inline or by index into the shared texts.
pub(super) fn notice_text(manifest: &Value, entry: &Value) -> String {
    let inline = str_at(entry, "noticeText");
    if !inline.is_empty() {
        return inline.to_owned();
    }
    entry["noticeTextIndexes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|index| manifest["noticeTexts"][index.as_u64()? as usize].as_str())
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub(super) fn platform() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        _ => "Linux",
    }
}

pub(super) fn open_profile(s: &mut State, tx: &mut Tx, url: &str) {
    common::open_url(s, tx, url);
}
