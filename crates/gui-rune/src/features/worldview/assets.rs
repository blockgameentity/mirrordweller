//! The world's download: package sizes per platform and the local cache.

use serde_json::Value;
use vrcx_0_host_desktop::{asset_bundle_cache, shell_actions};

use super::model::{Platform, World, answer};
use crate::fileutils::{extract_file_id, extract_file_version, extract_variant_version};
use crate::i18n;
use crate::state::State;

/// What VRChat's cache files a package under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub file_id: String,
    pub version: i32,
    pub variant: String,
    pub variant_version: i32,
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// The last package of `platform` that VRChat would load.
fn package_value(world: &World, platform: Platform) -> Option<&Value> {
    world.packages().iter().rev().find(|package| {
        Platform::parse(field(package, "platform")) == Some(platform)
            && matches!(field(package, "variant"), "" | "none" | "standard" | "security")
    })
}

fn parse(url: &str, variant: &str) -> Option<Package> {
    let file_id = extract_file_id(url);
    let version = extract_file_version(url).parse().ok()?;
    let variant = match variant {
        "" | "standard" | "none" => "security",
        other => other,
    };
    let variant_version = extract_variant_version(url).parse().unwrap_or(0);
    (!file_id.is_empty()).then(|| Package { file_id, version, variant: variant.to_owned(), variant_version })
}

/// The package this computer would download.
#[must_use]
pub fn pc_package(world: &World) -> Option<Package> {
    match package_value(world, Platform::Pc) {
        Some(package) => parse(field(package, "assetUrl"), field(package, "variant")),
        None => parse(field(&world.raw, "assetUrl"), ""),
    }
}

pub fn load(s: &mut State) {
    let wv = &s.features.worldview;
    let generation = wv.generation;
    let Some(world) = wv.world.as_ref() else {
        return;
    };
    let analyses: Vec<(&'static str, Package)> = [Platform::Pc, Platform::Quest, Platform::Ios]
        .into_iter()
        .filter_map(|platform| {
            let package = package_value(world, platform)?;
            Some((platform.label(), parse(field(package, "assetUrl"), field(package, "variant"))?))
        })
        .collect();
    for (label, package) in analyses {
        s.backend.call(
            "file_analysis",
            move |host| async move {
                host.vrchat_remote()
                    .file_analysis(package.file_id, i64::from(package.version), package.variant)
                    .await
            },
            move |s, result, _| {
                if !s.features.worldview.is(generation) {
                    return;
                }
                let Some(json) = result.ok().and_then(|r| {
                    (r.status != 202).then(|| answer(r.status, &r.data).ok()).flatten()
                }) else {
                    return;
                };
                if let Some(bytes) = json.get("fileSize").and_then(Value::as_f64) {
                    let size = format!("{:.2} MB", bytes / 1_048_576.0);
                    s.features.worldview.personal.sizes.insert(label, size);
                }
            },
        );
    }
    check_cache(s);
}

fn check_cache(s: &mut State) {
    let wv = &s.features.worldview;
    let generation = wv.generation;
    let Some(package) = wv.world.as_ref().and_then(pc_package) else {
        return;
    };
    s.backend.blocking(
        "asset_bundle__check_vrchat_cache",
        move |_| {
            let found = asset_bundle_cache::check_vrchat_cache(
                &package.file_id,
                package.version,
                &package.variant,
                package.variant_version,
            );
            serde_json::to_value(found).map_err(|error| error.to_string())
        },
        move |s, result: Result<Value, String>, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let cached = result.ok().and_then(|found| {
                let folder = field(&found, "Item3").to_owned();
                let size = found.get("Item1").and_then(Value::as_i64).unwrap_or(-1);
                (!folder.is_empty()).then(|| (u64::try_from(size).unwrap_or(0), folder))
            });
            s.features.worldview.personal.cache = cached;
        },
    );
}

pub fn open_folder(s: &mut State) {
    let Some((_, folder)) = s.features.worldview.personal.cache.clone() else {
        return;
    };
    s.backend.blocking(
        "app__open_folder_and_select_item",
        move |_| shell_actions::open_folder_and_select_item(&folder, true).map_err(|e| e.to_string()),
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn delete_cache(s: &mut State) {
    let Some(package) = s.features.worldview.world.as_ref().and_then(pc_package) else {
        return;
    };
    let generation = s.features.worldview.generation;
    s.backend.blocking(
        "asset_bundle__delete_cache",
        move |_| {
            asset_bundle_cache::delete_cache(
                &package.file_id,
                package.version,
                &package.variant,
                package.variant_version,
            );
            Ok::<(), String>(())
        },
        move |s, result, _| {
            match result {
                Ok(()) => s.ui.toasts.success(i18n::display("dialog.world.success.world_cache_deleted")),
                Err(error) => s.ui.toasts.error(error),
            }
            if s.features.worldview.is(generation) {
                s.features.worldview.personal.cache = None;
                check_cache(s);
            }
        },
    );
}
