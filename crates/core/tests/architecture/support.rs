//! Reading the workspace: sources, cargo metadata and small scanners.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use cargo_metadata::{DependencyKind, MetadataCommand};

pub(crate) fn workspace_file(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("crates/core must be inside the workspace")
        .join(path)
}

pub(crate) fn rust_sources_below(path: &str) -> Vec<PathBuf> {
    let mut pending = vec![workspace_file(path)];
    let mut sources = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("read architecture source directory") {
            let path = entry.expect("read architecture source entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                sources.push(path);
            }
        }
    }
    sources
}

pub(crate) fn dependency_names(package_name: &str, kind: DependencyKind) -> BTreeSet<String> {
    static METADATA: OnceLock<cargo_metadata::Metadata> = OnceLock::new();
    let metadata = METADATA.get_or_init(|| {
        MetadataCommand::new()
            .manifest_path(workspace_file("Cargo.toml"))
            .no_deps()
            .exec()
            .expect("read Cargo workspace metadata")
    });
    let package = metadata
        .packages
        .iter()
        .find(|package| package.name.as_str() == package_name)
        .unwrap_or_else(|| panic!("find Cargo package {package_name}"));
    package
        .dependencies
        .iter()
        .filter(|dependency| dependency.kind == kind)
        .map(|dependency| dependency.name.clone())
        .collect()
}

pub(crate) fn normal_dependency_names(package_name: &str) -> BTreeSet<String> {
    dependency_names(package_name, DependencyKind::Normal)
}

pub(crate) fn development_dependency_names(package_name: &str) -> BTreeSet<String> {
    dependency_names(package_name, DependencyKind::Development)
}

pub(crate) fn braced_body<'a>(source: &'a str, declaration: &str) -> &'a str {
    let tail = source
        .split_once(declaration)
        .map(|(_, tail)| tail)
        .unwrap_or_else(|| panic!("find declaration: {declaration}"));
    let mut depth = 1_u32;
    for (index, character) in tail.char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &tail[..index];
                }
            }
            _ => {}
        }
    }
    panic!("find closing brace for declaration: {declaration}");
}

pub(crate) fn identifier_end(text: &str) -> usize {
    text.find(|character: char| character != '_' && !character.is_alphanumeric())
        .unwrap_or(text.len())
}

pub(crate) fn production_source(path: &Path) -> Option<String> {
    let normalized = path.to_string_lossy().replace('\\', "/");
    let file_name = path.file_name()?.to_string_lossy();
    if normalized.contains("/tests/")
        || normalized.contains("test_support")
        || file_name == "tests.rs"
        || file_name.ends_with("_tests.rs")
    {
        return None;
    }
    let source = std::fs::read_to_string(path).expect("read production source");
    Some(match source.find("#[cfg(test)]\nmod ") {
        Some(index) => source[..index].to_string(),
        None => source,
    })
}

pub(crate) fn function_body<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let start = source
        .match_indices(&format!("fn {name}"))
        .map(|(index, _)| index)
        .find(|index| source[index + 3 + name.len()..].starts_with(['(', '<']))?;
    let open = start + source[start..].find('{')?;
    Some(braced_body(&source[open + 1..], ""))
}
