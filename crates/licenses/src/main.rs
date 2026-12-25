//! Writes the third-party notices shipped with the app: the list its About page
//! shows, and the same as plain text.
//!
//! `cargo run -p mirrordweller-licenses -- --app <folder>/licenses [--target <triple>]`

#![forbid(unsafe_code)]

mod cargo;
mod notices;

use std::error::Error;
use std::path::{Path, PathBuf};

use notices::Entry;

/// The fonts and icons the app carries inside the program.
const ASSETS: [(&str, &str, &str, &str); 3] = [
    (
        "Geist",
        include_str!("../../../LICENSES/geist-OFL.txt"),
        "OFL-1.1",
        "https://github.com/vercel/geist-font",
    ),
    (
        "Inter",
        include_str!("../../../LICENSES/inter-OFL.txt"),
        "OFL-1.1",
        "https://github.com/rsms/inter",
    ),
    (
        "Lucide",
        include_str!("../../../LICENSES/lucide-ISC.txt"),
        "ISC",
        "https://github.com/lucide-icons/lucide",
    ),
];

fn asset_entries() -> impl Iterator<Item = Entry> {
    ASSETS.into_iter().map(|(name, text, license, url)| Entry {
        id: format!("asset-{}", notices::sanitize_id(name)),
        name: name.into(),
        license: license.into(),
        source_type: "asset",
        source_label: "Bundled font or icons",
        project_url: url.into(),
        notice_texts: vec![notices::normalize(text)],
        ..Entry::default()
    })
}

fn write(directory: &Path, target: Option<&str>) -> Result<(), Box<dyn Error>> {
    let mut entries: Vec<Entry> = asset_entries().collect();
    entries.extend(cargo::entries("mirrordweller", target)?);
    entries.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.version.clone()));

    let generated = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    std::fs::create_dir_all(directory)?;
    std::fs::write(
        directory.join("third-party-licenses.json"),
        notices::manifest(&entries, &generated).to_string(),
    )?;
    std::fs::write(
        directory.join("THIRD_PARTY_NOTICES.txt"),
        notices::text(&entries, &generated),
    )?;

    let review = entries.iter().filter(|entry| entry.needs_review()).count();
    let textless = entries
        .iter()
        .filter(|entry| entry.notice_texts.is_empty())
        .count();
    println!(
        "Generated app third-party licenses with {} entries ({review} requiring review, {textless} without a text).",
        entries.len()
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let (mut directory, mut target) = (None, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--app" => directory = args.next().map(PathBuf::from),
            "--target" => target = args.next(),
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }
    let directory = directory.ok_or("Pass --app <directory>")?;
    write(&directory, target.as_deref())
}
