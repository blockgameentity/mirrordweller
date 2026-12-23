//! The Rune interface is an inbound adapter: it drives the host, it does not
//! reach past it.

use std::collections::BTreeSet;

use crate::gui_sources::{occurrences, production_sources, Source};
use crate::support::{braced_body, normal_dependency_names, workspace_file};

const FORBIDDEN_CRATES: &[&str] = &[
    "vrcx-0-persistence",
    "vrcx-0-vrchat-client",
    "vrcx-0-integrations",
    "vrcx-0-media",
    "vrcx-0-outbound-adapters",
];

/// Offenders that predate this rule. Remove an entry once gui-rune drops it.
const DEPENDENCY_EXCEPTIONS: &[&str] = &[
    // Used by the file below.
    "vrcx-0-media",
];

/// (file, crate): production code naming an infrastructure crate today.
const SOURCE_EXCEPTIONS: &[(&str, &str)] = &[
    // Decodes dropped pictures with `media_files::decode_file_base64`.
    ("features/gallery/intake.rs", "vrcx_0_media"),
];

/// `Host` hands out the whole `DesktopRuntimeHostState` through `Deref`, so every
/// feature can reach all of it. Predates this rule.
const DEREF_EXCEPTIONS: &[(&str, &str)] = &[("backend/mod.rs", "impl Deref for Host {")];

/// Both directions, so an allowlist can only shrink.
fn compare(found: &BTreeSet<String>, allowed: &BTreeSet<String>) -> Vec<String> {
    found
        .difference(allowed)
        .map(|item| format!("not allowed: {item}"))
        .chain(
            allowed
                .difference(found)
                .map(|item| format!("stale exception: {item}")),
        )
        .collect()
}

fn dependency_violations(dependencies: &BTreeSet<String>) -> Vec<String> {
    let found = FORBIDDEN_CRATES
        .iter()
        .filter(|name| dependencies.contains(**name))
        .map(|name| name.to_string())
        .collect();
    compare(
        &found,
        &DEPENDENCY_EXCEPTIONS
            .iter()
            .map(|name| name.to_string())
            .collect(),
    )
}

fn infrastructure_uses(sources: &[Source]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for source in sources {
        for name in FORBIDDEN_CRATES {
            let name = name.replace('-', "_");
            if !occurrences(&source.code, &name).is_empty() {
                found.insert(format!("{}: {name}", source.file));
            }
        }
        if !occurrences(&source.code, "VrchatRequest").is_empty() {
            found.insert(format!("{}: VrchatRequest", source.file));
        }
    }
    found
}

fn deref_impls(sources: &[Source]) -> BTreeSet<String> {
    sources
        .iter()
        .flat_map(|source| {
            ["Deref for", "DerefMut for"]
                .iter()
                .flat_map(|needle| occurrences(&source.code, needle))
                .map(|index| (source.file.as_str(), source.line(index)))
                .filter(|(file, line)| {
                    file.starts_with("backend/")
                        || ["for Host", "for Backend", "for State "]
                            .iter()
                            .any(|owner| line.contains(owner))
                })
                .map(|(file, line)| format!("{file}: {line}"))
        })
        .collect()
}

fn public_fields(source: &str, declaration: &str) -> bool {
    braced_body(source, declaration)
        .lines()
        .any(|line| line.trim().starts_with("pub ") || line.trim().starts_with("pub("))
}

#[test]
fn gui_does_not_depend_on_concrete_infrastructure_crates() {
    let violations = dependency_violations(&normal_dependency_names("vrcx-0-gui-rune"));
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

#[test]
fn gui_code_does_not_name_infrastructure_or_transport_types() {
    let allowed = SOURCE_EXCEPTIONS
        .iter()
        .map(|(file, name)| format!("{file}: {name}"))
        .collect();
    let violations = compare(&infrastructure_uses(&production_sources()), &allowed);
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

#[test]
fn gui_backend_keeps_the_feature_graph_private() {
    let backend = std::fs::read_to_string(workspace_file("crates/gui-rune/src/backend/mod.rs"))
        .expect("read gui backend");
    for declaration in [
        "pub struct Host {",
        "struct Online {",
        "pub struct Backend {",
    ] {
        assert!(
            !public_fields(&backend, declaration),
            "gui backend publicly exposes fields: {declaration}"
        );
    }
    let allowed = DEREF_EXCEPTIONS
        .iter()
        .map(|(file, line)| format!("{file}: {line}"))
        .collect();
    let violations = compare(&deref_impls(&production_sources()), &allowed);
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

#[test]
fn gui_boundary_checks_reject_bad_samples() {
    let dependencies = FORBIDDEN_CRATES
        .iter()
        .map(|name| name.to_string())
        .collect();
    assert_eq!(
        dependency_violations(&dependencies),
        [
            "not allowed: vrcx-0-integrations",
            "not allowed: vrcx-0-outbound-adapters",
            "not allowed: vrcx-0-persistence",
            "not allowed: vrcx-0-vrchat-client"
        ]
    );
    assert!(dependency_violations(&BTreeSet::new())
        .iter()
        .all(|violation| violation.starts_with("stale exception")));

    let bad = [Source::new(
        "features/x.rs",
        "use vrcx_0_vrchat_client::VrchatRequest;\nimpl std::ops::DerefMut for Backend {}",
    )];
    assert_eq!(
        Vec::from_iter(infrastructure_uses(&bad)),
        [
            "features/x.rs: VrchatRequest",
            "features/x.rs: vrcx_0_vrchat_client"
        ]
    );
    assert_eq!(deref_impls(&bad).len(), 1);
    assert!(public_fields(
        "struct A {\n    pub(crate) graph: u8,\n}",
        "struct A {"
    ));
}
