//! The desktop runtime host's direct use of infrastructure.

use std::collections::BTreeSet;

use crate::persistence_scan::persistence_leaves;
use crate::support::{rust_sources_below, workspace_file};

#[test]
fn desktop_runtime_host_reaches_infrastructure_only_through_listed_modules() {
    const SOURCE_ROOT: &str = "crates/runtime-host-desktop/src";
    const PERSISTENCE_HANDLES: &[&str] = &["DatabaseService", "screenshot_cache::MetadataCacheDb"];
    const PERSISTENCE_QUERY_MODULES: &[&str] = &[
        "assistant_adapters.rs",
        "data_dir.rs",
        "feed_logger.rs",
        "game_log.rs",
        "game_log_import.rs",
        "game_state_store.rs",
        "instance_launch.rs",
        "integration_api.rs",
        "legacy_migration.rs",
        "mcp_adapters.rs",
        "notification/dispatcher.rs",
        "notification/indicator.rs",
    ];
    const VRCHAT_CLIENT_MODULES: &[&str] = &["privacy_lock.rs"];

    let root = workspace_file(SOURCE_ROOT);
    let mut persistence_queries = std::collections::BTreeMap::<String, BTreeSet<String>>::new();
    let mut vrchat_client_modules = BTreeSet::new();
    for path in rust_sources_below(SOURCE_ROOT) {
        let relative = path
            .strip_prefix(&root)
            .expect("desktop runtime source lives below its root")
            .to_string_lossy()
            .replace('\\', "/");
        let file_name = relative.rsplit('/').next().unwrap_or_default();
        if relative.starts_with("state/assembly/")
            || relative.starts_with("tests/")
            || relative.contains("/tests/")
            || file_name.ends_with("tests.rs")
            || file_name.ends_with("test_support.rs")
            || file_name == "assistant_llm_harness.rs"
        {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("read desktop runtime source");
        let queries: BTreeSet<String> = persistence_leaves(&source)
            .into_iter()
            .filter(|leaf| {
                !PERSISTENCE_HANDLES
                    .iter()
                    .any(|handle| leaf == handle || leaf.starts_with(&format!("{handle}::")))
            })
            .collect();
        if !queries.is_empty() {
            persistence_queries.insert(relative.clone(), queries);
        }
        if source.contains("vrcx_0_vrchat_client") {
            vrchat_client_modules.insert(relative);
        }
    }

    let unlisted_queries: Vec<String> = persistence_queries
        .iter()
        .filter(|(file, _)| !PERSISTENCE_QUERY_MODULES.contains(&file.as_str()))
        .flat_map(|(file, leaves)| {
            leaves.iter().map(move |leaf| {
                format!(
                    "{file}: vrcx_0_persistence::{leaf} — move this query behind an outbound adapter or add the file to PERSISTENCE_QUERY_MODULES"
                )
            })
        })
        .collect();
    assert!(
        unlisted_queries.is_empty(),
        "desktop runtime host reaches persistence queries directly:\n{}",
        unlisted_queries.join("\n")
    );

    let unlisted_vrchat_client: Vec<String> = vrchat_client_modules
        .iter()
        .filter(|file| !VRCHAT_CLIENT_MODULES.contains(&file.as_str()))
        .map(|file| {
            format!(
                "{file}: vrcx_0_vrchat_client — move this call behind an outbound adapter or add the file to VRCHAT_CLIENT_MODULES"
            )
        })
        .collect();
    assert!(
        unlisted_vrchat_client.is_empty(),
        "desktop runtime host reaches the VRChat client directly:\n{}",
        unlisted_vrchat_client.join("\n")
    );

    let stale_entries: Vec<String> = PERSISTENCE_QUERY_MODULES
        .iter()
        .filter(|file| !persistence_queries.contains_key(**file))
        .map(|file| {
            format!("{file}: no direct persistence query remains — remove it from PERSISTENCE_QUERY_MODULES")
        })
        .chain(
            VRCHAT_CLIENT_MODULES
                .iter()
                .filter(|file| !vrchat_client_modules.contains(**file))
                .map(|file| {
                    format!("{file}: no vrcx_0_vrchat_client use remains — remove it from VRCHAT_CLIENT_MODULES")
                }),
        )
        .collect();
    assert!(
        stale_entries.is_empty(),
        "desktop runtime host infrastructure allowlists must only shrink:\n{}",
        stale_entries.join("\n")
    );
}
