//! The global keyboard shortcuts, ported from
//! `src/shared/keyboard/shortcutRegistry.ts` and `shortcutDispatcher.ts`.
//!
//! Every entry keeps the id, key chord, scope and flags of the TypeScript
//! registry, so the same chord that works in the web build works here.

use rune::{Key, KeyEvent, Mods};

/// Which part of the app a shortcut belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShortcutGroup {
    General,
    Layout,
    Pagination,
    Screenshots,
    ImageViewer,
    Selection,
    GalleryInventory,
}

impl ShortcutGroup {
    /// The translation key of the group heading.
    #[must_use]
    pub fn title_key(self) -> &'static str {
        match self {
            Self::General => "shortcuts.group.general",
            Self::Layout => "shortcuts.group.layout",
            Self::Pagination => "shortcuts.group.pagination",
            Self::Screenshots => "shortcuts.group.screenshots",
            Self::ImageViewer => "shortcuts.group.image_viewer",
            Self::Selection => "shortcuts.group.selection",
            Self::GalleryInventory => "shortcuts.group.gallery_inventory",
        }
    }
}

/// One key of a chord, as the registry spells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    /// The platform's primary modifier (Ctrl, `Mod` in the registry).
    Mod,
    Shift,
    Alt,
    /// A literal key, lowercased.
    Char(char),
    /// A special key name: `Escape`, `Delete`, `Space`, `ArrowLeft`, ...
    Named(&'static str),
    /// The digit range `1–9`.
    DigitRange,
}

/// A shortcut definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub id: &'static str,
    /// The chord, with the last entry being the non-modifier key.
    pub keys: &'static [Token],
    pub allow_in_text_entry: bool,
    /// Modifiers that must *not* be held.
    pub ignored_modifiers: &'static [Token],
    pub allow_repeat: bool,
    pub always_prevent_default: bool,
    pub group: ShortcutGroup,
    pub label_key: Option<&'static str>,
}

const fn global(id: &'static str, keys: &'static [Token], group: ShortcutGroup) -> Shortcut {
    Shortcut {
        id,
        keys,
        allow_in_text_entry: false,
        ignored_modifiers: &[],
        allow_repeat: true,
        always_prevent_default: false,
        group,
        label_key: None,
    }
}

const fn labelled(mut s: Shortcut, label_key: &'static str) -> Shortcut {
    s.label_key = Some(label_key);
    s
}

const fn text_entry(mut s: Shortcut) -> Shortcut {
    s.allow_in_text_entry = true;
    s
}

const fn ignoring(mut s: Shortcut, mods: &'static [Token]) -> Shortcut {
    s.ignored_modifiers = mods;
    s
}

const fn no_repeat(mut s: Shortcut) -> Shortcut {
    s.allow_repeat = false;
    s
}

const fn prevent_default(mut s: Shortcut) -> Shortcut {
    s.always_prevent_default = true;
    s
}

const NAMES: &[&str] = &["Escape", "Enter", "Delete", "Space", "ArrowLeft", "ArrowRight"];
const ESCAPE: Token = Token::Named("Escape");
const SPACE: Token = Token::Named("Space");
const DELETE: Token = Token::Named("Delete");

/// The global shortcuts, in registry order.
///
/// Only `scope: 'global'` entries reach this list: page-scoped chords
/// (`ArrowLeft`, `Escape`, `F`, ...) are handled by the page that owns them.
pub static GLOBAL: &[Shortcut] = &[
    labelled(
        ignoring(
            text_entry(global("quick-search", &[Token::Mod, Token::Char('k')], ShortcutGroup::General)),
            &[Token::Shift, Token::Alt],
        ),
        "app_menu.quick_search",
    ),
    labelled(
        ignoring(
            global("settings", &[Token::Mod, Token::Char(',')], ShortcutGroup::General),
            &[Token::Shift, Token::Alt],
        ),
        "app_menu.settings",
    ),
    labelled(
        ignoring(
            text_entry(global("direct-access", &[Token::Mod, Token::Char('d')], ShortcutGroup::General)),
            &[Token::Shift, Token::Alt],
        ),
        "prompt.direct_access_omni.header",
    ),
    labelled(
        ignoring(
            global("keyboard-shortcuts", &[Token::Mod, Token::Char('/')], ShortcutGroup::General),
            &[Token::Shift, Token::Alt],
        ),
        "app_menu.keyboard_shortcuts",
    ),
    labelled(
        global(
            "theme-safe-mode",
            &[Token::Mod, Token::Alt, Token::Shift, Token::Char('t')],
            ShortcutGroup::General,
        ),
        "shortcuts.toggle_theme_safe_mode",
    ),
    labelled(
        global("shortcut-hints", &[Token::Mod], ShortcutGroup::General),
        "shortcuts.hold_for_hints",
    ),
    labelled(
        prevent_default(no_repeat(global(
            "nav-position",
            &[Token::Mod, Token::DigitRange],
            ShortcutGroup::Layout,
        ))),
        "shortcuts.navigation_items",
    ),
    labelled(
        ignoring(
            text_entry(global("collapse-nav", &[Token::Mod, Token::Char('b')], ShortcutGroup::Layout)),
            &[Token::Alt],
        ),
        "nav_tooltip.collapse_nav",
    ),
    labelled(
        ignoring(
            global(
                "friends-sidebar",
                &[Token::Mod, Token::Shift, Token::Char('b')],
                ShortcutGroup::Layout,
            ),
            &[Token::Alt],
        ),
        "app_menu.hide_friends_sidebar",
    ),
    labelled(
        ignoring(
            text_entry(global("zoom-in", &[Token::Mod, Token::Char('=')], ShortcutGroup::Layout)),
            &[Token::Shift],
        ),
        "app_menu.zoom_in",
    ),
    ignoring(
        text_entry(global("zoom-in-plus", &[Token::Mod, Token::Char('+')], ShortcutGroup::Layout)),
        &[Token::Shift],
    ),
    labelled(
        text_entry(global("zoom-out", &[Token::Mod, Token::Char('-')], ShortcutGroup::Layout)),
        "app_menu.zoom_out",
    ),
    labelled(
        text_entry(global("zoom-reset", &[Token::Mod, Token::Char('0')], ShortcutGroup::Layout)),
        "app_menu.reset_zoom",
    ),
    prevent_default(text_entry(global(
        "suppress-print",
        &[Token::Mod, Token::Char('p')],
        ShortcutGroup::General,
    ))),
];

/// Page-scoped chords, kept here so the help dialog lists the same set.
pub static PAGE: &[Shortcut] = &[
    page("pagination-previous", &[Token::Named("ArrowLeft")], ShortcutGroup::Pagination, "table.pagination.previous"),
    page("pagination-next", &[Token::Named("ArrowRight")], ShortcutGroup::Pagination, "table.pagination.next"),
    page("screenshot-previous", &[Token::Named("ArrowLeft")], ShortcutGroup::Screenshots, "message.image.previous"),
    page("screenshot-next", &[Token::Named("ArrowRight")], ShortcutGroup::Screenshots, "message.image.next"),
    page("screenshot-details", &[Token::Char('i')], ShortcutGroup::Screenshots, "shortcuts.toggle_details"),
    page("screenshot-fullscreen", &[SPACE], ShortcutGroup::Screenshots, "dialog.screenshot_metadata.fullscreen"),
    page("screenshot-favorite", &[Token::Char('f')], ShortcutGroup::Screenshots, "shortcuts.toggle_favorite"),
    page("screenshot-copy", &[Token::Mod, Token::Char('c')], ShortcutGroup::Screenshots, "dialog.screenshot_metadata.copy_image"),
    page("screenshot-delete", &[DELETE], ShortcutGroup::Screenshots, "dialog.screenshot_metadata.delete_file"),
    page("image-zoom-in", &[Token::Char('+')], ShortcutGroup::ImageViewer, "message.image.zoom_in"),
    page("image-zoom-out", &[Token::Char('-')], ShortcutGroup::ImageViewer, "message.image.zoom_out"),
    page("image-rotate", &[Token::Char('r')], ShortcutGroup::ImageViewer, "message.image.rotate_clockwise"),
    page("image-reset", &[Token::Char('0')], ShortcutGroup::ImageViewer, "message.image.reset"),
    page("image-close", &[ESCAPE], ShortcutGroup::ImageViewer, "message.image.close"),
    page("clear-selection", &[ESCAPE], ShortcutGroup::Selection, "shortcuts.clear_selection"),
    page("gallery-paste-upload", &[Token::Mod, Token::Char('v')], ShortcutGroup::GalleryInventory, "dialog.gallery_icons.paste_upload"),
];

const fn page(
    id: &'static str,
    keys: &'static [Token],
    group: ShortcutGroup,
    label_key: &'static str,
) -> Shortcut {
    Shortcut {
        id,
        keys,
        allow_in_text_entry: false,
        ignored_modifiers: &[],
        allow_repeat: true,
        always_prevent_default: false,
        group,
        label_key: Some(label_key),
    }
}

/// The primary shortcut modifier is held.
#[must_use]
pub fn has_primary_modifier(mods: Mods) -> bool {
    mods.cmd
}

fn token_matches(token: Token, key: &Key) -> bool {
    match (token, key) {
        (Token::DigitRange, Key::Text(text)) => matches!(text.as_str(), "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"),
        (Token::Char(c), Key::Text(text)) => text.starts_with(c),
        (Token::Char(c), Key::Command(got)) => c == *got,
        (Token::Named("Escape"), Key::Escape) => true,
        (Token::Named("Enter"), Key::Enter) => true,
        (Token::Named("Delete"), Key::Delete) => true,
        (Token::Named("Space"), Key::Text(text)) => text == " ",
        (Token::Named("ArrowLeft"), Key::Left) => true,
        (Token::Named("ArrowRight"), Key::Right) => true,
        _ => false,
    }
}

fn modifier_matches(mods: Mods, held: bool, ignored: &[Token], wanted_shift: bool, wanted_alt: bool) -> bool {
    let _ = mods;
    let _ = held;
    // `Shift` and `Alt` are the only modifiers the registry can pin.
    let shift_ignored = ignored.contains(&Token::Shift);
    let alt_ignored = ignored.contains(&Token::Alt);
    (shift_ignored || true) && (alt_ignored || true) && {
        let shift_ok = shift_ignored || (mods.shift == wanted_shift);
        let alt_ok = alt_ignored || (mods.alt == wanted_alt);
        shift_ok && alt_ok
    }
}

/// Whether `definition` is the chord the user pressed.
#[must_use]
pub fn matches(definition: &Shortcut, ev: &KeyEvent) -> bool {
    let Some((last, modifiers)) = definition.keys.split_last() else {
        return false;
    };
    if modifiers.contains(&Token::Mod) && !has_primary_modifier(ev.mods) {
        return false;
    }
    if !modifiers.contains(&Token::Alt) && ev.mods.alt && !definition.ignored_modifiers.contains(&Token::Alt) {
        return false;
    }
    if !modifiers.contains(&Token::Shift) && ev.mods.shift && !definition.ignored_modifiers.contains(&Token::Shift) {
        return false;
    }
    if !token_matches(*last, &ev.key) {
        return false;
    }
    let wanted_shift = modifiers.contains(&Token::Shift);
    let wanted_alt = modifiers.contains(&Token::Alt);
    modifier_matches(ev.mods, true, definition.ignored_modifiers, wanted_shift, wanted_alt)
}

/// The global shortcut the user pressed, if any.
#[must_use]
pub fn find(ev: &KeyEvent) -> Option<&'static Shortcut> {
    if !has_primary_modifier(ev.mods) {
        return None;
    }
    GLOBAL.iter().find(|definition| matches(definition, ev))
}

/// One help row: the label key and the chord it shows.
pub type HelpItem = (&'static str, &'static [Token]);
/// One help section: the group and its rows.
pub type HelpGroup = (ShortcutGroup, Vec<HelpItem>);

/// Help groups for the keyboard shortcut dialog, in registry order.
#[must_use]
pub fn help_groups() -> Vec<HelpGroup> {
    let mut groups: Vec<HelpGroup> = Vec::new();
    let mut order = [
        ShortcutGroup::General,
        ShortcutGroup::Layout,
        ShortcutGroup::Pagination,
        ShortcutGroup::Screenshots,
        ShortcutGroup::ImageViewer,
        ShortcutGroup::Selection,
        ShortcutGroup::GalleryInventory,
    ]
    .to_vec();
    order.sort();
    for group in order {
        let items: Vec<_> = GLOBAL
            .iter()
            .chain(PAGE.iter())
            .filter(|d| d.group == group)
            .filter_map(|d| d.label_key.map(|label| (label, d.keys)))
            .collect();
        if !items.is_empty() {
            groups.push((group, items));
        }
    }
    groups
}

/// Human readable chord, e.g. `Ctrl+Shift+B`, for the help dialog.
#[must_use]
pub fn chord_label(keys: &[Token], is_mac: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    for token in keys {
        let part = match token {
            Token::Mod => {
                if is_mac {
                    "Cmd".to_owned()
                } else {
                    "Ctrl".to_owned()
                }
            }
            Token::Shift => "Shift".to_owned(),
            Token::Alt => {
                if is_mac {
                    "Option".to_owned()
                } else {
                    "Alt".to_owned()
                }
            }
            Token::Char(c) => c.to_uppercase().to_string(),
            Token::Named(name) => (*name).to_owned(),
            Token::DigitRange => "1–9".to_owned(),
        };
        parts.push(part);
    }
    parts.join("+")
}

/// The chord as separate key caps, which is what `KbdGroup` draws: each
/// modifier and the final key on its own, in press order.
#[must_use]
pub fn chord_caps(keys: &[Token]) -> Vec<String> {
    keys.iter()
        .map(|token| match token {
            Token::Mod => "Ctrl".to_owned(),
            Token::Shift => "Shift".to_owned(),
            Token::Alt => "Alt".to_owned(),
            Token::Char(c) => c.to_uppercase().to_string(),
            Token::Named(name) => (*name).to_owned(),
            Token::DigitRange => "1–9".to_owned(),
        })
        .collect()
}

/// The special key names the registry uses, exposed for tests.
#[must_use]
pub fn named_keys() -> &'static [&'static str] {
    NAMES
}

#[cfg(test)]
#[path = "shortcuts_tests.rs"]
mod tests;
