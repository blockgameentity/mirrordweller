//! What cargo says is linked into the app, and the license files of each crate.

use std::collections::HashSet;
use std::error::Error;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::notices::{normalize, sanitize_id, Entry};

/// Texts for crates that publish none.
const VENDORED: [(&str, &str); 4] = [
    ("alloc-stdlib", include_str!("../texts/alloc-stdlib.txt")),
    ("Inflector", include_str!("../texts/Inflector.txt")),
    ("specta", include_str!("../texts/specta.txt")),
    ("specta-macros", include_str!("../texts/specta-macros.txt")),
];
const MANIFEST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml");

fn cargo(args: &[&str]) -> Result<String, Box<dyn Error>> {
    let program = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(program)
        .args(args)
        .args(["--locked", "--manifest-path", MANIFEST])
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// Every third-party crate linked into `package`.
pub fn entries(package: &str, target: Option<&str>) -> Result<Vec<Entry>, Box<dyn Error>> {
    let mut tree = vec![
        "tree", "-p", package, "-e", "normal", "--prefix", "none", "--format", "{p}",
    ];
    let mut metadata = vec!["metadata", "--format-version", "1"];
    if let Some(target) = target {
        tree.extend(["--target", target]);
        metadata.extend(["--filter-platform", target]);
    }
    let shipped = tree_packages(&cargo(&tree)?);
    let metadata: Value = serde_json::from_str(&cargo(&metadata)?)?;
    Ok(metadata_entries(&metadata, &shipped))
}

/// `name version` of each line, whatever `cargo tree` marks it with.
fn tree_packages(output: &str) -> HashSet<String> {
    output
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (name, version) = (words.next()?, words.next()?.strip_prefix('v')?);
            Some(format!("{name} {version}"))
        })
        .collect()
}

fn metadata_entries(metadata: &Value, shipped: &HashSet<String>) -> Vec<Entry> {
    let list = |key: &str| {
        metadata[key]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
    };
    let members = list("workspace_members");
    list("packages")
        .iter()
        .filter(|package| !members.contains(&package["id"]))
        .filter_map(|package| {
            let field = |key: &str| normalize(package[key].as_str().unwrap_or_default());
            let (name, version) = (field("name"), field("version"));
            if !shipped.contains(&format!("{name} {version}")) {
                return None;
            }
            let first = |a: String, b: String| if a.is_empty() { b } else { a };
            let license_file = field("license_file");
            let see = if license_file.is_empty() {
                license_file
            } else {
                format!("See {license_file}")
            };
            let mut notice_texts = crate_texts(Path::new(&field("manifest_path")));
            if notice_texts.is_empty() {
                notice_texts.extend(
                    VENDORED
                        .iter()
                        .filter(|(known, _)| *known == name)
                        .map(|(_, text)| normalize(text)),
                );
            }
            Some(Entry {
                id: format!("rust-{}", sanitize_id(&format!("{name}-{version}"))),
                license: first(field("license"), see),
                source_type: "rust",
                source_label: "Rust dependency",
                project_url: first(field("repository"), field("homepage")),
                notice_texts,
                name,
                version,
            })
        })
        .collect()
}

fn crate_texts(manifest: &Path) -> Vec<String> {
    // Vendored crates can be links into their repository.
    let Some(folder) = manifest
        .parent()
        .and_then(|folder| folder.canonicalize().ok())
    else {
        return Vec::new();
    };
    let own = folder_texts(&folder);
    if !own.is_empty() {
        return own;
    }
    // A crate from a git repository: its license is kept at the top.
    match (folder.parent(), folder.parent().and_then(Path::parent)) {
        (Some(crates), Some(repository))
            if crates.ends_with("crates") && repository.join("Cargo.toml").exists() =>
        {
            folder_texts(repository)
        }
        _ => Vec::new(),
    }
}

fn folder_texts(folder: &Path) -> Vec<String> {
    const PREFIXES: [&str; 5] = ["license", "licence", "copying", "notice", "unlicense"];
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|file| file.path())
        .filter(|path| {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            path.is_file() && PREFIXES.iter().any(|prefix| name.starts_with(prefix))
        })
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|path| std::fs::read(path).ok())
        .map(|bytes| normalize(&String::from_utf8_lossy(&bytes)))
        .filter(|text| !text.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_crate_is_listed_once_whatever_cargo_tree_marks_it_with() {
        let packages = tree_packages(
            "mirrordweller-headless v2.32.0 (/code/crates/headless)\nrustls v0.23.1\n\
             ring v0.17.8\nrustls v0.23.1 (*)\nspecta-macros v2.0.0-rc.18 (proc-macro)\n",
        );
        let mut packages: Vec<_> = packages.into_iter().collect();
        packages.sort();
        assert_eq!(
            packages,
            [
                "mirrordweller-headless 2.32.0",
                "ring 0.17.8",
                "rustls 0.23.1",
                "specta-macros 2.0.0-rc.18"
            ]
        );
    }

    #[test]
    fn every_license_and_notice_file_of_a_crate_is_read() {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("Cargo.toml", "[package]\n"),
            ("LICENSE-MIT", "MIT text\r\n"),
            ("LICENSE-APACHE", "Apache text"),
            ("NOTICE", "Notice text"),
            ("README.md", "Readme"),
        ] {
            std::fs::write(folder.path().join(name), text).unwrap();
        }
        assert_eq!(
            crate_texts(&folder.path().join("Cargo.toml")),
            ["Apache text", "MIT text", "Notice text"]
        );
    }

    #[test]
    fn a_git_crate_uses_the_license_at_the_top_of_its_repository() {
        let folder = tempfile::tempdir().unwrap();
        let krate = folder.path().join("crates/one");
        std::fs::create_dir_all(&krate).unwrap();
        std::fs::write(krate.join("Cargo.toml"), "").unwrap();
        std::fs::write(folder.path().join("LICENSE"), "Top").unwrap();
        assert!(crate_texts(&krate.join("Cargo.toml")).is_empty());
        std::fs::write(folder.path().join("Cargo.toml"), "").unwrap();
        assert_eq!(crate_texts(&krate.join("Cargo.toml")), ["Top"]);
    }

    #[test]
    fn metadata_lists_shipped_crates_outside_the_workspace() {
        let metadata = json!({
            "workspace_members": ["app 1"],
            "packages": [
                { "id": "app 1", "name": "app", "version": "1.0.0" },
                { "id": "dep 1", "name": "dep", "version": "1.0.0", "license": null,
                  "license_file": "COPYING", "homepage": "https://example.test", "manifest_path": "/none/Cargo.toml" },
                { "id": "dev 1", "name": "dev", "version": "1.0.0", "license": "MIT" },
            ]
        });
        let shipped = ["app 1.0.0".to_owned(), "dep 1.0.0".to_owned()].into();
        let entries = metadata_entries(&metadata, &shipped);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, "rust-dep-1-0-0");
        assert_eq!(entries[0].license, "See COPYING");
        assert_eq!(entries[0].project_url, "https://example.test");
        assert!(!entries[0].needs_review());
    }
}
