//! Tests moved out of `login.rs` so both files stay inside the
//! 400-line cap.

use super::*;



fn account(id: &str, name: &str, username: &str, save: bool) -> SavedAccount {
    SavedAccount {
        user_id: id.to_owned(),
        display_name: name.to_owned(),
        username: username.to_owned(),
        has_login_credentials: save,
    }
}

#[test]
fn display_names_fall_through_the_record() {
    assert_eq!(display_name(&account("u1", "Ada", "ada", true)), "Ada");
    assert_eq!(display_name(&account("u1", "  ", "ada", true)), "ada");
    assert_eq!(display_name(&account("u1", "", "", true)), "u1");
    assert_eq!(display_name(&SavedAccount::default()), "account");
}

#[test]
fn initials_are_two_uppercase_characters() {
    assert_eq!(fallback_initials(&account("u1", "ada", "", false)), "AD");
    assert_eq!(fallback_initials(&account("u1", "j", "", false)), "J");
    assert_eq!(fallback_initials(&SavedAccount::default()), "AC");
}

#[test]
fn accounts_partition_on_saved_credentials() {
    let accounts = vec![
        account("a", "A", "a", true),
        account("b", "B", "b", false),
    ];
    let (switchable, requires) = partition(&accounts, None);
    assert_eq!(switchable.len(), 1);
    assert_eq!(requires.len(), 1);
    // The current account switches even without a saved password.
    let (switchable, requires) = partition(&accounts, Some("b"));
    assert_eq!(switchable.len(), 2);
    assert!(requires.is_empty());
    // An empty id never matches.
    let (switchable, _) = partition(&accounts, Some(""));
    assert_eq!(switchable.len(), 1);
}

#[test]
fn the_server_alert_needs_a_real_indicator() {
    let mut status = ServerStatus::default();
    assert!(!status.has_issue());
    status.indicator = "none".into();
    assert!(!status.has_issue());
    status.indicator = "minor".into();
    assert!(status.has_issue());
    assert!(!status.is_major());
    status.indicator = "critical".into();
    assert!(status.is_major());
    // The summary falls back to the status line, and both may be empty.
    assert_eq!(status.message(), "");
    status.status = "Degraded".into();
    assert_eq!(status.message(), "Degraded");
    status.summary = "Investigating".into();
    assert_eq!(status.message(), "Investigating");
}

#[test]
fn the_form_requires_a_username_and_a_password() {
    let mut form = LoginForm::default();
    let errors = validate(&form);
    assert_eq!(errors.username, "Username or email is required");
    assert_eq!(errors.password, "Password is required");
    assert!(!errors.is_clean());
    // A whitespace-only username is empty as far as the form is concerned.
    form.username.text = "   ".into();
    form.password.text = "secret".into();
    assert_eq!(validate(&form).username, "Username or email is required");
    form.username.text = "ada".into();
    assert!(validate(&form).is_clean());
}

#[test]
fn locales_resolve_to_a_supported_code() {
    assert_eq!(resolve_locale(Some("de")), "de");
    assert_eq!(resolve_locale(Some("pt-BR")), "pt");
    assert_eq!(resolve_locale(Some("zh-CN")), "zh-CN");
    assert_eq!(resolve_locale(Some("en-GB")), "en");
    assert_eq!(resolve_locale(Some("nonsense")), "en");
    assert_eq!(resolve_locale(None), "en");
    assert_eq!(LANGUAGE_CODES.len(), 11);
    assert_eq!(language_name("ja"), "日本語");
}

#[test]
fn every_string_the_page_asks_for_exists() {
    for key in [
        "view.login.tagline",
        "view.login.unofficial",
        "view.login.qr.title",
        "status_bar.servers_issue",
    ] {
        assert_ne!(string(key), key, "{key}");
    }
    // An unknown key comes back unchanged rather than panicking.
    assert_eq!(string("no.such.key"), "no.such.key");
}

#[test]
fn the_page_draws_the_form_and_the_saved_accounts() {
    use crate::theme;
    let p = theme::palette(true);
    let mut state = crate::State::default();
    let rows = page(&state, &p);
    // Nothing saved: the form is what the page shows.
    assert_eq!(rows.len(), 3);
    state.saved_accounts = vec![account("a", "Ada", "ada", true), account("b", "Bo", "bo", false)];
    let rows = page(&state, &p);
    // Header, saved accounts, footer.
    assert_eq!(rows.len(), 3);
    state.login_manual = true;
    let rows = page(&state, &p);
    // Header, form, explainer, footer.
    assert_eq!(rows.len(), 4);
    state.server_status.indicator = "major".into();
    let rows = page(&state, &p);
    assert_eq!(rows.len(), 5);
}
