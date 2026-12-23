//! What the two dialogs remember while they are open.

use rune::TextEdit;
use rune_kit::{ComboboxState, Hsv};
use serde_json::Value;

use super::model::{Preset, clean_links, clip, pronouns, text};
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// Bumped when the account or a dialog changes, so late answers are dropped.
    pub(super) generation: u64,
    /// Whose profile is held.
    pub(super) account: String,
    /// The profile endpoint's answer.
    pub(super) appearance: Value,
    pub(super) load: Load,
    /// One change to the account at a time.
    pub(super) busy: bool,
    pub(super) status: StatusDraft,
    pub(super) presets: Vec<Preset>,
    pub(super) editor: Editor,
    /// The tab to show when the editor next appears.
    pub(super) wanted: Option<Tab>,
}

#[derive(Debug, Clone, Default)]
pub struct StatusDraft {
    pub status: String,
    pub text: TextEdit,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Details,
    Pictures,
    Decorations,
    Background,
    Badges,
    Settings,
    Account,
}

#[derive(Debug, Clone, Default)]
pub struct Editor {
    pub tab: Tab,
    /// `None` until the profile has arrived.
    pub details: Option<Details>,
    /// What `details` started as.
    pub saved: Values,
    /// `(key, name)` of every language VRChat offers.
    pub languages: Vec<(String, String)>,
    pub languages_offline: bool,
    pub combo: ComboboxState,
    pub icons: Listing,
    pub banners: Listing,
    pub items: Listing,
    pub banner_color: Color,
    pub gradient_top: Color,
    pub gradient_bottom: Color,
    pub banner_editor: bool,
    pub gradient_editor: bool,
    pub represented: Value,
    pub groups: Listing,
    pub standing: Value,
    pub standing_load: Load,
    pub standing_raw: bool,
    /// The picture shown large over the editor: its title and address.
    pub preview: Option<(String, String)>,
    /// Where the game says you are, for the home world button.
    pub here: String,
}

/// A list fetched when its tab is first shown.
#[derive(Debug, Clone, Default)]
pub struct Listing {
    pub load: Load,
    pub rows: Vec<Value>,
}

/// A colour being chosen, with its hex field.
#[derive(Debug, Clone, Default)]
pub struct Color {
    pub hsv: Option<Hsv>,
    pub hex: TextEdit,
}

impl Color {
    pub fn set(&mut self, hex: &str) {
        self.hsv = Hsv::from_hex(hex);
        self.hex = TextEdit::new(hex.to_owned());
    }

    #[must_use]
    pub fn value(&self) -> Hsv {
        self.hsv.unwrap_or_else(|| Hsv::new(0.0, 0.0, 0.5))
    }
}

/// The text part of the profile being edited.
#[derive(Debug, Clone, Default)]
pub struct Details {
    pub bio: TextEdit,
    pub pronouns: TextEdit,
    pub links: Vec<TextEdit>,
    pub languages: Vec<String>,
}

/// The same as plain values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Values {
    pub bio: String,
    pub pronouns: String,
    pub links: Vec<String>,
    pub languages: Vec<String>,
}

impl Values {
    #[must_use]
    pub fn of(user: &Value) -> Self {
        let links = super::model::strings(user, "bioLinks");
        let mut languages: Vec<String> = crate::trust::profile_language_rows(Some(user))
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        languages.truncate(crate::profilelimits::PROFILE_LIST_LIMIT);
        Self {
            bio: text(user, "bio").to_owned(),
            pronouns: pronouns(user),
            links: clean_links(links),
            languages,
        }
    }
}

impl Details {
    #[must_use]
    pub fn of(values: &Values) -> Self {
        let mut links: Vec<TextEdit> =
            values.links.iter().map(|link| TextEdit::new(link.clone())).collect();
        if links.is_empty() {
            links.push(TextEdit::default());
        }
        Self {
            bio: TextEdit::new(values.bio.clone()),
            pronouns: TextEdit::new(values.pronouns.clone()),
            links,
            languages: values.languages.clone(),
        }
    }

    /// What saving would send.
    #[must_use]
    pub fn values(&self) -> Values {
        Values {
            bio: clip(&self.bio.text, super::model::BIO_LIMIT).trim_end().to_owned(),
            pronouns: clip(self.pronouns.text.trim(), super::model::PRONOUN_LIMIT),
            links: clean_links(self.links.iter().map(|link| link.text.as_str())),
            languages: self.languages.clone(),
        }
    }
}

impl Slice {
    #[must_use]
    pub(super) fn dirty(&self) -> bool {
        self.editor.details.as_ref().is_some_and(|draft| draft.values() != self.editor.saved)
    }

    /// Starts the status draft from what the account shows now.
    pub(super) fn draft_status(&mut self, user: &Value) {
        let status = super::model::normalize_status(text(user, "status"));
        self.status = StatusDraft {
            status: if status.is_empty() { "active" } else { status }.to_owned(),
            text: TextEdit::new(clip(text(user, "statusDescription"), 32)),
        };
    }
}
