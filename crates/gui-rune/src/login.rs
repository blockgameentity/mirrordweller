//! The login page, ported from `src/features/auth/`.
//!
//! Covers the pieces the React page composes: the saved-account list and its
//! password / passwordless partition (`accountSwitchService.ts`), the display
//! name and avatar fallback (`loginDisplay.ts`), the manual form and its
//! validation (`useLoginPageState.ts`), the server status alert
//! (`LoginServerStatusAlert.tsx`), the language picker
//! (`localization/languageCodes.json`) and the strings the page shows
//! (`localization/en.json`).

use rune::tok::{radius, space, type_};
use rune::{El, TextEdit, col, el, row, text, text_input};
use rune::TextStyle;

use crate::theme::Palette;

/// `getLoginUserDisplayName`: display name, then username, then id.
#[must_use]
pub fn display_name(entry: &SavedAccount) -> String {
    let pick = |value: &str| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_owned())
        }
    };
    pick(&entry.display_name)
        .or_else(|| pick(&entry.username))
        .or_else(|| pick(&entry.user_id))
        .unwrap_or_else(|| "account".to_owned())
}

/// The saved-account avatar fallback: the first two characters, uppercased.
#[must_use]
pub fn fallback_initials(entry: &SavedAccount) -> String {
    let name = display_name(entry);
    let trimmed = name.trim();
    let initials: String = trimmed.chars().take(2).collect::<String>().to_uppercase();
    if initials.is_empty() {
        "?".to_owned()
    } else {
        initials
    }
}

/// One saved credential, as `SavedCredentialRecord` carries it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedAccount {
    pub user_id: String,
    pub display_name: String,
    pub username: String,
    pub has_login_credentials: bool,
}

/// `partitionSavedAccounts`: the accounts that can switch, and the ones that
/// still need a sign-in. The current account always switches, even without a
/// saved password.
#[must_use]
pub fn partition<'a>(accounts: &'a [SavedAccount], current: Option<&str>) -> (Vec<&'a SavedAccount>, Vec<&'a SavedAccount>) {
    let mut switchable = Vec::new();
    let mut requires_login = Vec::new();
    for entry in accounts {
        let current_match = current.is_some_and(|id| !entry.user_id.is_empty() && entry.user_id == id);
        if entry.has_login_credentials || current_match {
            switchable.push(entry);
        } else {
            requires_login.push(entry);
        }
    }
    (switchable, requires_login)
}

/// The VRChat server status the login alert reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerStatus {
    pub indicator: String,
    pub status: String,
    pub summary: String,
}

impl ServerStatus {
    /// `hasIssue`: a target other than `none`, as the status page reports it.
    #[must_use]
    pub fn has_issue(&self) -> bool {
        let indicator = self.indicator.trim();
        !indicator.is_empty() && indicator != "none"
    }

    /// `isMajor`: a `major` or `critical` indicator paints the destructive alert.
    #[must_use]
    pub fn is_major(&self) -> bool {
        matches!(self.indicator.trim(), "major" | "critical")
    }

    /// The summary, falling back to the status line.
    #[must_use]
    pub fn message(&self) -> &str {
        let summary = self.summary.trim();
        if summary.is_empty() {
            self.status.trim()
        } else {
            summary
        }
    }
}

/// The manual sign-in form's two fields and its save box.
#[derive(Clone)]
pub struct LoginForm {
    pub username: TextEdit,
    pub password: TextEdit,
    pub save_credentials: bool,
}

impl Default for LoginForm {
    fn default() -> Self {
        Self {
            username: TextEdit::default(),
            password: TextEdit::default(),
            save_credentials: true,
        }
    }
}

impl std::fmt::Debug for LoginForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginForm")
            .field("username", &self.username.text)
            .field("save_credentials", &self.save_credentials)
            .finish_non_exhaustive()
    }
}

/// The two field errors `validateLoginForm` reports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoginErrors {
    pub username: String,
    pub password: String,
}

impl LoginErrors {
    /// Whether the form may be submitted.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.username.is_empty() && self.password.is_empty()
    }
}

/// `validateLoginForm`: a trimmed username and a non-empty password.
#[must_use]
pub fn validate(form: &LoginForm) -> LoginErrors {
    LoginErrors {
        username: if form.username.text.trim().is_empty() {
            string("view.login.validation.username_required").to_owned()
        } else {
            String::new()
        },
        password: if form.password.text.is_empty() {
            string("view.login.validation.password_required").to_owned()
        } else {
            String::new()
        },
    }
}

/// `languageCodes` from `localization/languageCodes.json`.
pub static LANGUAGE_CODES: [&str; 11] = ["cs", "de", "en", "es", "fr", "ja", "ko", "pt", "ru", "zh-CN", "zh-TW"];

/// `getLanguageName`: the display name, or the code itself.
#[must_use]
pub fn language_name(code: &str) -> &'static str {
    match code {
        "cs" => "Čeština",
        "de" => "Deutsch",
        "en" => "English",
        "es" => "Español",
        "fr" => "Français",
        "ja" => "日本語",
        "ko" => "한국어",
        "pt" => "Português",
        "ru" => "Русский",
        "zh-CN" => "中文（简体）",
        "zh-TW" => "中文（繁體）",
        _ => "English",
    }
}

/// `resolveLocale`: an unsupported code falls back to `en`.
#[must_use]
pub fn resolve_locale(candidate: Option<&str>) -> &'static str {
    let Some(candidate) = candidate else {
        return "en";
    };
    if LANGUAGE_CODES.contains(&candidate) {
        return LANGUAGE_CODES
            .iter()
            .find(|code| **code == candidate)
            .copied()
            .unwrap_or("en");
    }
    let base = candidate.split('-').next().unwrap_or("");
    LANGUAGE_CODES
        .iter()
        .find(|code| **code == base)
        .copied()
        .unwrap_or("en")
}

/// The page's strings, by the key `en.json` gives them.
#[must_use]
pub fn string(key: &str) -> &str {
    crate::i18n::label(key)
}

/// A sentence with its `{name}`-style placeholders filled in, which is how the
/// dictionary writes the few strings that name the account.
#[must_use]
pub fn fill(template: &str, name: &str) -> String {
    template.replace("{name}", name).replace("{count}", name)
}


#[path = "login_split.rs"]
mod split;
pub use split::*;
