use std::collections::BTreeMap;

use fontdb::{Database, Language};

pub fn normalize_font_family_names<I, S>(names: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut seen = BTreeMap::<String, String>::new();
    for name in names {
        let trimmed = name.as_ref().trim();
        if trimmed.is_empty() || trimmed.starts_with('@') {
            continue;
        }
        seen.entry(trimmed.to_lowercase())
            .or_insert_with(|| trimmed.to_string());
    }
    seen.into_values().collect()
}

#[cfg(target_os = "linux")]
fn list_installed_font_families_fc_list() -> Option<Vec<String>> {
    let output = std::process::Command::new("fc-list")
        .args(["--format=%{family}\n"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let families = normalize_font_family_names(
        stdout
            .lines()
            .flat_map(|line| line.split(',')),
    );
    (!families.is_empty()).then_some(families)
}

pub fn list_installed_font_families() -> Vec<String> {
    #[cfg(target_os = "linux")]
    if let Some(families) = list_installed_font_families_fc_list() {
        return families;
    }

    let mut db = Database::new();
    db.load_system_fonts();

    normalize_font_family_names(db.faces().filter_map(|face| {
        face.families
            .iter()
            .find(|(_, language)| *language == Language::English_UnitedStates)
            .or_else(|| face.families.first())
            .map(|(name, _)| name.clone())
    }))
}
