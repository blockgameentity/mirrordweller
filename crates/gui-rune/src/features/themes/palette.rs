//! What a CSS theme can change here: the colours it gives the shadcn custom
//! properties. Layout, fonts, pictures and selectors of its own have no
//! counterpart in this interface.

use std::collections::HashMap;

use rune::Color;

use super::color;

/// The colours a theme sets. A `None` keeps the built-in colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// The scheme the colours are meant for.
    pub dark: bool,
    pub background: Option<Color>,
    pub foreground: Option<Color>,
    /// `--primary`: the accent.
    pub accent: Option<Color>,
    pub accent_foreground: Option<Color>,
    pub card: Option<Color>,
    pub popover: Option<Color>,
    pub sidebar: Option<Color>,
    pub border: Option<Color>,
    pub muted: Option<Color>,
    pub muted_foreground: Option<Color>,
    pub danger: Option<Color>,
    pub success: Option<Color>,
    pub warning: Option<Color>,
    pub info: Option<Color>,
}

impl Palette {
    #[must_use]
    pub fn empty(dark: bool) -> Self {
        Self {
            dark,
            background: None,
            foreground: None,
            accent: None,
            accent_foreground: None,
            card: None,
            popover: None,
            sidebar: None,
            border: None,
            muted: None,
            muted_foreground: None,
            danger: None,
            success: None,
            warning: None,
            info: None,
        }
    }

    /// The colours that are set, for showing what a theme changes.
    #[must_use]
    pub fn set(&self) -> Vec<(&'static str, Color)> {
        [
            ("Background", self.background),
            ("Text", self.foreground),
            ("Accent", self.accent),
            ("Card", self.card),
            ("Sidebar", self.sidebar),
            ("Border", self.border),
            ("Muted", self.muted),
            ("Muted text", self.muted_foreground),
            ("Danger", self.danger),
            ("Success", self.success),
            ("Warning", self.warning),
            ("Info", self.info),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.map(|value| (name, value)))
        .collect()
    }
}

struct Declaration {
    specificity: usize,
    order: usize,
    name: String,
    value: String,
}

/// Reads the palette from style sheets applied in order (later ones win), for
/// the dark or the light scheme.
#[must_use]
pub fn read(sheets: &[&str], dark: bool) -> Palette {
    let mut declarations = Vec::new();
    for sheet in sheets {
        collect(&strip_comments(sheet), dark, &mut declarations);
    }
    declarations.sort_by_key(|d| (d.specificity, d.order));
    let variables: HashMap<String, String> =
        declarations.into_iter().map(|d| (d.name, d.value)).collect();
    let color = |names: &[&str]| {
        names.iter().find_map(|name| {
            let raw = variables.get(*name)?;
            color::parse(&substitute(raw, &variables, 0)?)
        })
    };
    Palette {
        dark,
        background: color(&["--background", "--surface-canvas"]),
        foreground: color(&["--foreground", "--content-primary"]),
        accent: color(&["--primary"]),
        accent_foreground: color(&["--primary-foreground"]),
        card: color(&["--card", "--surface-raised"]),
        popover: color(&["--popover", "--surface-overlay"]),
        sidebar: color(&["--sidebar", "--surface-shell"]),
        border: color(&["--border", "--stroke-default"]),
        muted: color(&["--muted"]),
        muted_foreground: color(&["--muted-foreground", "--content-secondary"]),
        danger: color(&["--destructive"]),
        success: color(&["--success", "--status-online"]),
        warning: color(&["--warning", "--status-askme"]),
        info: color(&["--info", "--status-joinme"]),
    }
}

fn strip_comments(sheet: &str) -> String {
    let mut out = String::with_capacity(sheet.len());
    let mut rest = sheet;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start + 2..].split_once("*/").map_or("", |(_, after)| after);
    }
    out.push_str(rest);
    out
}

/// The matching `}` for a block whose `{` was just consumed.
fn block_end(text: &str) -> usize {
    let (mut depth, mut quote) = (0_u32, None);
    for (at, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '{') => depth += 1,
            (None, '}') if depth == 0 => return at,
            (None, '}') => depth -= 1,
            _ => {}
        }
    }
    text.len()
}

/// Walks the rules of `css`, entering `@layer`, `@supports` and the colour
/// scheme's `@media`.
fn collect(css: &str, dark: bool, out: &mut Vec<Declaration>) {
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        // Statements such as `@import …;` end before the next rule begins.
        let prelude = rest[..open].rsplit(';').next().unwrap_or("").trim();
        let body_start = open + 1;
        let end = block_end(&rest[body_start..]);
        let body = &rest[body_start..body_start + end];
        if let Some(at_rule) = prelude.strip_prefix('@') {
            if enters(at_rule, dark) {
                collect(body, dark, out);
            }
        } else if let Some(specificity) =
            color::split_top(prelude, ',').iter().filter_map(|s| matches(s.trim(), dark)).max()
        {
            declare(body, specificity, out);
        }
        rest = rest.get(body_start + end + 1..).unwrap_or("");
    }
}

fn enters(at_rule: &str, dark: bool) -> bool {
    let at_rule = at_rule.to_ascii_lowercase();
    if at_rule.starts_with("media") {
        let compact: String = at_rule.split_whitespace().collect();
        if compact.contains("prefers-color-scheme:dark") {
            return dark;
        }
        if compact.contains("prefers-color-scheme:light") {
            return !dark;
        }
        return false;
    }
    at_rule.starts_with("layer") || at_rule.starts_with("supports")
}

/// The specificity of `selector` when it names the document root in this
/// scheme; `None` for every other element.
fn matches(selector: &str, dark: bool) -> Option<usize> {
    let selector = selector.to_ascii_lowercase();
    if selector.contains("accent='override'") || selector.contains("accent=\"override\"") {
        return None;
    }
    let (mut rest, mut weight) = (selector.as_str(), 0);
    let mut root = false;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix(":root") {
            (rest, root, weight) = (after, true, weight + 1);
        } else if let Some(after) = rest.strip_prefix(":host") {
            (rest, root, weight) = (after, true, weight + 1);
        } else if let Some(after) = rest.strip_prefix("html").or_else(|| rest.strip_prefix("body")) {
            (rest, root) = (after, true);
        } else if let Some(after) = rest.strip_prefix(".dark") {
            if !dark {
                return None;
            }
            (rest, root, weight) = (after, true, weight + 1);
        } else if let Some(after) = rest.strip_prefix(".light") {
            if dark {
                return None;
            }
            (rest, root, weight) = (after, true, weight + 1);
        } else if let Some(after) = rest.strip_prefix(":not(.dark)") {
            if dark {
                return None;
            }
            (rest, weight) = (after, weight + 1);
        } else if rest.starts_with("[data-") {
            let close = rest.find(']')?;
            (rest, weight) = (&rest[close + 1..], weight + 1);
        } else {
            return None;
        }
    }
    root.then_some(weight)
}

fn declare(body: &str, specificity: usize, out: &mut Vec<Declaration>) {
    for piece in color::split_top(body, ';') {
        let Some((name, value)) = piece.split_once(':') else { continue };
        let name = name.trim();
        if !name.starts_with("--") {
            continue;
        }
        let value = value.trim().trim_end_matches("!important").trim();
        out.push(Declaration {
            specificity,
            order: out.len(),
            name: name.to_owned(),
            value: value.to_owned(),
        });
    }
}

/// Replaces each `var(--x, fallback)`; `None` for a missing or circular one.
fn substitute(value: &str, variables: &HashMap<String, String>, depth: u8) -> Option<String> {
    let Some(start) = value.find("var(") else { return Some(value.to_owned()) };
    if depth > 8 {
        return None;
    }
    let inner_start = start + 4;
    let mut level = 0_u32;
    let end = value[inner_start..].char_indices().find_map(|(at, c)| match c {
        '(' => {
            level += 1;
            None
        }
        ')' if level == 0 => Some(inner_start + at),
        ')' => {
            level -= 1;
            None
        }
        _ => None,
    })?;
    let inner = &value[inner_start..end];
    let (name, fallback) = match inner.split_once(',') {
        Some((name, fallback)) => (name.trim(), Some(fallback.trim())),
        None => (inner.trim(), None),
    };
    let found = variables.get(name).map(String::as_str).or(fallback)?;
    let replaced = format!("{}{}{}", &value[..start], found, &value[end + 1..]);
    substitute(&replaced, variables, depth + 1)
}

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
