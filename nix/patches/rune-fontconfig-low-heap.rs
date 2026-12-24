//! Low-heap Linux/BSD fontconfig backend for `rune-text`.
//!
//! Resolves system font paths out-of-process through `fc-list` / `fc-match` so `libfontconfig`
//! and `fontique::Collection` (which retain ~20-25 MB of heap on NixOS fontconfig setups) are
//! never loaded into the GUI process heap. Falls back to an ephemeral `fontique::Collection`
//! (dropped immediately after the query) if `fc-list`/`fc-match` are unavailable.

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use parley::fontique::{
    Collection, CollectionOptions, FallbackKey, FamilyId, GenericFamily, Language, Script,
    SourceKind,
};

const MAX_FAMILY_CACHE_ENTRIES: usize = 256;
const MAX_SCRIPT_CACHE_ENTRIES: usize = 128;
const MAX_PATH_CACHE_BYTES: usize = 256 * 1024;
const MAX_FACES_PER_FAMILY: usize = 6;

struct PathCache<K> {
    map: HashMap<K, Vec<PathBuf>>,
    order: VecDeque<K>,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl<K: Eq + Hash + Clone> PathCache<K> {
    fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            max_entries,
            max_bytes,
        }
    }

    fn paths_bytes(paths: &[PathBuf]) -> usize {
        paths.iter().map(|p| p.as_os_str().len()).sum()
    }

    fn get(&self, key: &K) -> Option<Vec<PathBuf>> {
        self.map.get(key).cloned()
    }

    fn insert(&mut self, key: K, paths: Vec<PathBuf>) {
        if self.map.contains_key(&key) {
            return;
        }
        let cost = Self::paths_bytes(&paths);
        if self.max_entries == 0 || cost > self.max_bytes {
            return;
        }
        while self.order.len() >= self.max_entries
            || self.bytes.saturating_add(cost) > self.max_bytes
        {
            let Some(old_key) = self.order.pop_front() else {
                break;
            };
            if let Some(old_paths) = self.map.remove(&old_key) {
                self.bytes = self.bytes.saturating_sub(Self::paths_bytes(&old_paths));
            }
        }
        self.bytes = self.bytes.saturating_add(cost);
        self.order.push_back(key.clone());
        self.map.insert(key, paths);
    }
}

fn family_cache() -> &'static Mutex<PathCache<String>> {
    static CACHE: OnceLock<Mutex<PathCache<String>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(PathCache::new(MAX_FAMILY_CACHE_ENTRIES, MAX_PATH_CACHE_BYTES)))
}

fn script_cache() -> &'static Mutex<PathCache<([u8; 4], Option<Language>)>> {
    static CACHE: OnceLock<Mutex<PathCache<([u8; 4], Option<Language>)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(PathCache::new(MAX_SCRIPT_CACHE_ENTRIES, MAX_PATH_CACHE_BYTES)))
}

static EMOJI_CACHE: OnceLock<Option<(String, Vec<PathBuf>)>> = OnceLock::new();
static MONO_CACHE: OnceLock<Option<(String, Vec<PathBuf>)>> = OnceLock::new();

fn with_ephemeral_system<R>(f: impl FnOnce(&mut Collection) -> R) -> R {
    let mut system = Collection::new(CollectionOptions { shared: false, system_fonts: true });
    f(&mut system)
}

fn fc_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        if matches!(ch, '\\' | ':' | '-' | ',') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn face_rank(weight: i32, slant: i32, width: i32) -> (u8, u8, i32) {
    let width_penalty = u8::from(width != 100);
    let style_rank = match (weight, slant) {
        (80, 0) => 0,       // Regular
        (200, 0) => 1,      // Bold
        (100, 0) => 2,      // Medium
        (180, 0) => 3,      // SemiBold
        (80, s) if s > 0 => 4,  // Italic / Oblique
        (200, s) if s > 0 => 5, // Bold Italic
        (_, 0) => 6,
        _ => 7,
    };
    (width_penalty, style_rank, (weight - 80).abs())
}

fn fc_list_family_files(name: &str) -> Option<Vec<PathBuf>> {
    let pattern = format!(":family={}", fc_escape(name));
    let output = Command::new("fc-list")
        .args(["--format=%{weight}\t%{slant}\t%{width}\t%{file}\n", &pattern])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut candidates: Vec<((u8, u8, i32), (i32, i32, i32), PathBuf)> = Vec::new();
    for line in stdout.lines() {
        let mut parts = line.splitn(4, '\t');
        let weight = parts.next().and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(80);
        let slant = parts.next().and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(0);
        let width = parts.next().and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(100);
        let Some(file) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        candidates.push((face_rank(weight, slant, width), (weight, slant, width), PathBuf::from(file)));
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.2.cmp(&b.2)));
    let mut seen_styles: HashSet<(i32, i32, i32)> = HashSet::new();
    let mut out = Vec::new();
    for (_, style, path) in candidates {
        if out.contains(&path) {
            continue;
        }
        if !seen_styles.insert(style) {
            continue;
        }
        out.push(path);
        if out.len() >= MAX_FACES_PER_FAMILY {
            break;
        }
    }
    Some(out)
}

fn fc_match_one(pattern: &str) -> Option<(String, PathBuf)> {
    let output = Command::new("fc-match")
        .args(["--format=%{family[0]}\t%{file}\n", pattern])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().next()?;
    let (family, file) = line.split_once('\t')?;
    let family = family.trim();
    let file = file.trim();
    if family.is_empty() || file.is_empty() {
        return None;
    }
    Some((family.to_owned(), PathBuf::from(file)))
}

/// No-op on low-heap Linux: fallbacks resolve on demand out-of-process without pinning fontconfig.
pub(super) fn prewarm() {}

/// Every file of family `id` in an ephemeral system collection (fallback when `fc-list` is absent).
fn files_of(system: &mut Collection, id: FamilyId, out: &mut Vec<PathBuf>) {
    let Some(family) = system.family(id) else { return };
    for font in family.fonts() {
        if let SourceKind::Path(path) = &font.source().kind
            && !out.iter().any(|f| f.as_path() == path.as_ref())
        {
            out.push(path.to_path_buf());
            if out.len() >= MAX_FACES_PER_FAMILY {
                break;
            }
        }
    }
}

fn push_unique(out: &mut Vec<PathBuf>, paths: Vec<PathBuf>) {
    for path in paths {
        if !out.contains(&path) {
            out.push(path);
        }
    }
}

/// Non-blocking cache-only lookup for `family_files(names)`.
pub(super) fn try_cached_family_files(names: &[&str]) -> Option<Vec<PathBuf>> {
    if names.is_empty() {
        return Some(Vec::new());
    }
    let cache = family_cache().lock().unwrap_or_else(|e| e.into_inner());
    let mut out = Vec::new();
    for name in names {
        let paths = cache.get(&name.to_lowercase())?;
        push_unique(&mut out, paths);
    }
    Some(out)
}

/// The files of the installed families `names` (any of their names, case aside), in order.
pub(super) fn family_files(names: &[&str]) -> Vec<PathBuf> {
    if names.is_empty() {
        return Vec::new();
    }
    if let Some(hit) = try_cached_family_files(names) {
        return hit;
    }
    let mut out = Vec::new();
    for name in names {
        let key = name.to_lowercase();
        let cached = family_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key);
        let paths = match cached {
            Some(paths) => paths,
            None => {
                let resolved = fc_list_family_files(name).unwrap_or_else(|| {
                    with_ephemeral_system(|system| {
                        let mut paths = Vec::new();
                        if let Some(id) = system.family_id(name) {
                            files_of(system, id, &mut paths);
                        }
                        paths
                    })
                });
                family_cache()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(key, resolved.clone());
                resolved
            }
        };
        push_unique(&mut out, paths);
    }
    out
}

/// Every installed font family from fontconfig's system collection, without walking font folders.
pub(super) fn installed_families() -> Vec<super::installed::RawFamily> {
    with_ephemeral_system(installed_families_from_collection)
}

pub(super) fn installed_families_from_collection(
    system: &mut Collection,
) -> Vec<super::installed::RawFamily> {
    let ids: Vec<FamilyId> = system.family_ids().collect();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let Some(family) = system.family(id) else { continue };
        let name = family.name().to_owned();
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        let mut weights = Vec::new();
        for font in family.fonts() {
            weights.push(super::installed::clamp_weight(font.weight().value()));
            if let Some(axis) = font.axes().iter().find(|a| a.tag.to_be_bytes() == *b"wght") {
                super::installed::push_weight_range(&mut weights, axis.min, axis.max);
            }
        }
        let monospace = family
            .default_font()
            .or_else(|| family.fonts().first())
            .is_some_and(font_is_monospace);
        out.push(super::installed::RawFamily { name, monospace, weights });
    }
    out
}

fn font_is_monospace(font: &parley::fontique::FontInfo) -> bool {
    match &font.source().kind {
        SourceKind::Memory(blob) => super::installed::reader_is_monospace(
            &mut std::io::Cursor::new(blob.as_ref()),
            font.index(),
        ),
        SourceKind::Path(path) => std::fs::File::open(path)
            .ok()
            .is_some_and(|mut f| super::installed::reader_is_monospace(&mut f, font.index())),
    }
}

/// Non-blocking cache-only lookup for `monospace()`.
pub(super) fn try_cached_monospace() -> Option<Option<(String, Vec<PathBuf>)>> {
    MONO_CACHE.get().cloned()
}

/// The family fontconfig resolves `monospace` to, and its files.
pub(super) fn monospace() -> Option<(String, Vec<PathBuf>)> {
    MONO_CACHE
        .get_or_init(|| {
            if let Some((family, file)) = fc_match_one("monospace") {
                let mut files = fc_list_family_files(&family).unwrap_or_default();
                if !files.contains(&file) {
                    files.insert(0, file);
                }
                return Some((family, files));
            }
            with_ephemeral_system(|system| {
                let id = system.generic_families(GenericFamily::Monospace).next()?;
                let name = system.family_name(id)?.to_owned();
                let mut files = Vec::new();
                files_of(system, id, &mut files);
                Some((name, files))
            })
        })
        .clone()
}

/// Non-blocking cache-only lookup for `emoji()`.
pub(super) fn try_cached_emoji() -> Option<Option<(String, Vec<PathBuf>)>> {
    EMOJI_CACHE.get().cloned()
}

/// The first colour emoji family fontconfig resolves `emoji` to, and its files.
pub(super) fn emoji() -> Option<(String, Vec<PathBuf>)> {
    EMOJI_CACHE
        .get_or_init(|| {
            if let Some((family, file)) = fc_match_one("emoji:color=true") {
                return Some((family, vec![file]));
            }
            with_ephemeral_system(|system| {
                let (id, name) = super::first_color_emoji_family(system)?;
                let mut files = Vec::new();
                files_of(system, id, &mut files);
                Some((name, files))
            })
        })
        .clone()
}

/// Extracts the distinct non-Common/Inherited/Unknown ISO 15924 script tags and first sample char.
fn script_samples(chars: &[char]) -> Vec<([u8; 4], char)> {
    use icu_properties::{CodePointMapData, PropertyNamesShort, props::Script as UScript};
    let names = PropertyNamesShort::<UScript>::new();
    let mut scripts: Vec<([u8; 4], char)> = Vec::new();
    for &ch in chars {
        let script = CodePointMapData::<UScript>::new().get(ch);
        if matches!(script, UScript::Common | UScript::Inherited | UScript::Unknown) {
            continue;
        }
        let Some(tag) = names.get_locale_script(script) else {
            continue;
        };
        let Ok(bytes) = <[u8; 4]>::try_from(tag.as_str().as_bytes()) else {
            continue;
        };
        if !scripts.iter().any(|(existing, _)| *existing == bytes) {
            scripts.push((bytes, ch));
        }
    }
    scripts
}

/// Non-blocking cache-only lookup for `fallback_family_files(chars, locale)`.
pub(super) fn try_cached_fallback_family_files(
    chars: &[char],
    locale: Option<&str>,
) -> Option<Vec<PathBuf>> {
    let scripts = script_samples(chars);
    if scripts.is_empty() {
        return Some(Vec::new());
    }
    let language = locale.and_then(|tag| Language::parse(tag).ok());
    let cache = script_cache().lock().unwrap_or_else(|e| e.into_inner());
    let mut out = Vec::new();
    for (script, _) in scripts {
        let paths = cache.get(&(script, language))?;
        push_unique(&mut out, paths);
    }
    Some(out)
}

/// The files of the fonts fontconfig matches for the scripts of `chars` in `locale`.
pub(super) fn fallback_family_files(chars: &[char], locale: Option<&str>) -> Vec<PathBuf> {
    let scripts = script_samples(chars);
    if scripts.is_empty() {
        return Vec::new();
    }
    if let Some(hit) = try_cached_fallback_family_files(chars, locale) {
        return hit;
    }
    let language = locale.and_then(|tag| Language::parse(tag).ok());
    let mut out = Vec::new();
    for (script, sample) in scripts {
        let key = (script, language);
        let cached = script_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key);
        let paths = match cached {
            Some(paths) => paths,
            None => {
                let pattern = match locale {
                    Some(lang) if !lang.trim().is_empty() => {
                        format!(":charset={:x}:lang={}", sample as u32, fc_escape(lang.trim()))
                    }
                    _ => format!(":charset={:x}", sample as u32),
                };
                let resolved = if let Some((family, file)) = fc_match_one(&pattern) {
                    let mut files = fc_list_family_files(&family).unwrap_or_default();
                    if !files.contains(&file) {
                        files.insert(0, file);
                    }
                    files
                } else {
                    with_ephemeral_system(|system| {
                        let mut paths = Vec::new();
                        let ids: Vec<FamilyId> = system
                            .fallback_families(FallbackKey::new(
                                Script::from_bytes(script),
                                language.as_ref(),
                            ))
                            .take(2)
                            .collect();
                        for id in ids {
                            files_of(system, id, &mut paths);
                        }
                        paths
                    })
                };
                script_cache()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(key, resolved.clone());
                resolved
            }
        };
        push_unique(&mut out, paths);
    }
    out
}
