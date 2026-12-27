//! Reads one picture's embedded metadata and file facts.

use std::sync::Arc;

use serde_json::Value;

use super::state::Meta;
use crate::state::State;

fn text(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// The `VRChat_2026-12-01_12-34-56.123` stamp in a file name, as local time.
fn name_time(name: &str) -> Option<i64> {
    let at = name.find("VRChat_")? + "VRChat_".len();
    let rest = name.get(at..)?;
    // Old names carry the size first: `VRChat_1920x1080_2020-01-01_...`.
    let rest = match rest.split_once('_') {
        Some((size, tail)) if size.contains('x') => tail,
        _ => rest,
    };
    let time = chrono::NaiveDateTime::parse_from_str(rest.get(..19)?, "%Y-%m-%d_%H-%M-%S").ok()?;
    time.and_local_timezone(chrono::Local).earliest().map(|time| time.timestamp_millis())
}

fn parse_time(value: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(value).ok().map(|time| time.timestamp_millis())
}

/// Joins what the file says about itself with what the folder says about it.
pub fn parse(metadata: &Value, extra: &Value) -> Meta {
    let path = match text(extra, "filePath") {
        path if path.is_empty() => text(metadata, "sourceFile"),
        path => path,
    };
    let name = match text(extra, "fileName") {
        name if name.is_empty() => super::model::file_name(&path).to_owned(),
        name => name,
    };
    let taken_ms = parse_time(&text(metadata, "timestamp"))
        .or_else(|| name_time(&name))
        .or_else(|| parse_time(&text(extra, "creationDate")))
        .unwrap_or(0);
    let world = metadata.get("world").cloned().unwrap_or_default();
    let author = metadata.get("author").cloned().unwrap_or_default();
    let players = metadata
        .get("players")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|player| (text(player, "id"), text(player, "displayName")))
        .collect();
    Meta {
        previous: (text(extra, "previousFilePath"), text(extra, "previousFolderPath")),
        next: (text(extra, "nextFilePath"), text(extra, "nextFolderPath")),
        resolution: text(extra, "resolution"),
        size: extra.get("fileSizeBytes").and_then(Value::as_i64).unwrap_or(0),
        taken_ms,
        world_id: text(&world, "id"),
        world_name: text(&world, "name"),
        instance: text(&world, "instanceId"),
        author_id: text(&author, "id"),
        author_name: text(&author, "displayName"),
        players,
        note: text(metadata, "note"),
        application: text(metadata, "application"),
        error: text(metadata, "error"),
        path,
        name,
    }
}

pub fn load(s: &mut State, path: &str) {
    let detail = &mut s.features.media.detail;
    detail.generation += 1;
    let generation = detail.generation;
    detail.path = path.to_owned();
    detail.meta = None;
    detail.error = None;
    detail.loading = true;
    let path = path.to_owned();
    let invalid = crate::i18n::display("dialog.screenshot_metadata.invalid_file");
    s.backend.blocking(
        "app__get_screenshot_metadata",
        move |host| {
            let screenshots = host.screenshots();
            screenshots.ensure_read_allowed(&path).map_err(|error| error.to_string())?;
            let json = screenshots.metadata_json(&path).map_err(|error| error.to_string())?;
            let metadata: Value = serde_json::from_str(&json).unwrap_or_default();
            let source = text(&metadata, "sourceFile");
            if source.is_empty() {
                return Err(invalid);
            }
            let extra =
                screenshots.extra_data(&source, true).map_err(|error| error.to_string())?;
            let extra: Value = serde_json::from_str(&extra).map_err(|error| error.to_string())?;
            Ok(parse(&metadata, &extra))
        },
        move |s, result: Result<Meta, String>, _tx| {
            let media = &mut s.features.media;
            if media.detail.generation != generation {
                return;
            }
            media.detail.loading = false;
            match result {
                Ok(meta) => {
                    if !meta.path.is_empty() {
                        media.detail.path = meta.path.clone();
                    }
                    let author = (!meta.author_id.is_empty() && meta.author_name.is_empty())
                        .then(|| meta.author_id.clone());
                    media.detail.meta = Some(Arc::new(meta));
                    if let Some(author) = author {
                        author_name(s, author, generation);
                    }
                }
                Err(error) => {
                    media.detail.error = Some(error.clone());
                    s.ui.toasts.error(error);
                }
            }
        },
    );
}

/// The file only names the photographer's id: ask who that is.
fn author_name(s: &mut State, id: String, generation: u64) {
    let known = s.store.roster.friends.get(&id).map(|friend| friend.name.clone());
    if let Some(name) = known {
        set_author(s, name, generation);
        return;
    }
    s.backend.call(
        "app__vrchat_user_get",
        move |host| async move { host.get_user_via_cache(id, false, false, None).await },
        move |s, result, _tx| {
            // A name is a nicety: the id stays when it cannot be read.
            let Ok(response) = result else { return };
            let user: Value = serde_json::from_str(&response.data).unwrap_or_default();
            let name = text(&user, "displayName");
            if !name.is_empty() {
                set_author(s, name, generation);
            }
        },
    );
}

fn set_author(s: &mut State, name: String, generation: u64) {
    let detail = &mut s.features.media.detail;
    if detail.generation != generation {
        return;
    }
    if let Some(meta) = &mut detail.meta {
        Arc::make_mut(meta).author_name = name;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_file_without_a_timestamp_takes_the_time_in_its_name() {
        let meta = parse(
            &json!({ "sourceFile": "/p/VRChat_2026-12-01_10-30-00.000_1920x1080.png" }),
            &json!({ "fileSizeBytes": 2048 }),
        );
        assert_eq!(super::super::model::date_time(meta.taken_ms), "1 Dec 2026, 10:30");
        assert_eq!(meta.name, "VRChat_2026-12-01_10-30-00.000_1920x1080.png");
        assert_eq!(meta.size, 2048);
    }
}
