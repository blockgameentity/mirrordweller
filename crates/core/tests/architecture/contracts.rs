//! Contract, protocol and consumer crates keep narrow dependencies.

use std::collections::BTreeSet;

use crate::support::{normal_dependency_names, rust_sources_below};

#[test]
fn shared_contracts_stay_synchronous_data_and_protocol_only() {
    for package in ["vrcx-0-contracts", "vrcx-0-runtime-event"] {
        let dependencies = normal_dependency_names(package);
        for forbidden in ["tokio", "tokio-util", "async-trait", "futures"] {
            assert!(
                !dependencies.contains(forbidden),
                "shared contract crate {package} gained async runtime dependency {forbidden}"
            );
        }
    }

    for path in ["crates/contracts/src", "crates/runtime-event/src"] {
        for source in rust_sources_below(path) {
            let text = std::fs::read_to_string(&source).expect("read shared contract source");
            for forbidden in ["async fn", ".await", "tokio::"] {
                assert!(
                    !text.contains(forbidden),
                    "shared contract source uses {forbidden}; contracts stay synchronous data and \
                     protocol only, orchestration belongs to application crates: {}",
                    source.display()
                );
            }
        }
    }
}

#[test]
fn shared_application_contracts_are_infrastructure_free() {
    for package in [
        "vrcx-0-core",
        "vrcx-0-contracts",
        "vrcx-0-runtime-event",
        "vrcx-0-vrchat-protocol",
    ] {
        let dependencies = normal_dependency_names(package);
        for forbidden in [
            "vrcx-0-persistence",
            "vrcx-0-vrchat-client",
            "vrcx-0-integrations",
            "vrcx-0-media",
            "tauri",
            "vrcx-0-host-desktop",
        ] {
            assert!(
                !dependencies.contains(forbidden),
                "shared application contract depends on infrastructure {forbidden}: {package}"
            );
        }
    }

    let dependencies = normal_dependency_names("vrcx-0-vrchat-protocol");
    for forbidden in ["reqwest", "tokio", "tokio-tungstenite", "hyper-util"] {
        assert!(
            !dependencies.contains(forbidden),
            "vrcx-0-vrchat-protocol gained transport dependency {forbidden}"
        );
    }
    for source in rust_sources_below("crates/vrchat-protocol/src") {
        let text = std::fs::read_to_string(&source).expect("read vrchat protocol source");
        for forbidden in ["async fn", ".await", "tokio::", "reqwest::"] {
            assert!(
                !text.contains(forbidden),
                "vrchat protocol source uses {forbidden}; request construction stays synchronous \
                 and transport belongs to vrcx-0-vrchat-client: {}",
                source.display()
            );
        }
    }
}

#[test]
fn runtime_event_contract_stays_narrow_for_integration_api() {
    let dependencies = normal_dependency_names("vrcx-0-runtime-event");
    let allowed = BTreeSet::from([
        "serde".to_string(),
        "specta".to_string(),
        "vrcx-0-core".to_string(),
    ]);
    assert!(
        dependencies.is_subset(&allowed),
        "runtime event contract gained dependencies outside {allowed:?}: {dependencies:?}"
    );

    let integration_api = normal_dependency_names("vrcx-0-integration-api");
    assert!(
        integration_api.contains("vrcx-0-runtime-event"),
        "integration-api must reach runtime event payloads through the narrow contract crate"
    );
    for forbidden in ["vrcx-0-contracts", "vrcx-0-application-core", "vrcx-0-core"] {
        assert!(
            !integration_api.contains(forbidden),
            "integration-api depends on {forbidden}; keep its contract surface narrow"
        );
    }
}

#[test]
fn feed_logger_stays_free_of_the_desktop_stack() {
    let logger = normal_dependency_names("vrcx-0-logger");
    for forbidden in [
        "vrcx-0-host-desktop",
        "vrcx-0-runtime-host-desktop",
        "vrcx-0-overlay-runtime",
        "vrcx-0-vr-overlay",
        "vrcx-0-vr-overlay-backend",
    ] {
        assert!(
            !logger.contains(forbidden),
            "feed logger depends on {forbidden}; it must build as a headless Linux binary"
        );
    }

    let protocol = normal_dependency_names("vrcx-0-logger-protocol");
    assert!(
        protocol
            .iter()
            .all(|dependency| !dependency.starts_with("vrcx-0-")),
        "logger protocol is shared with the desktop app and must not depend on workspace crates"
    );
}

#[test]
fn mcp_and_assistant_depend_only_on_application_capabilities() {
    for package in ["vrcx-0-mcp", "vrcx-0-assistant"] {
        let dependencies = normal_dependency_names(package);
        for forbidden in [
            "vrcx-0-persistence",
            "vrcx-0-vrchat-client",
            "vrcx-0-integrations",
            "vrcx-0-media",
            "vrcx-0-host-desktop",
            "rusqlite",
            "tauri",
        ] {
            assert!(
                !dependencies.contains(forbidden),
                "inbound use-case consumer depends on outbound implementation {forbidden}: {package}"
            );
        }
    }
}
