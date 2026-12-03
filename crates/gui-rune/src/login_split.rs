use super::*;

pub(super) fn label(p: &Palette, key: &str, value: &str) -> El {
    text(value.to_owned())
        .key(key)
        .font(type_::LABEL)
        .color(p.theme.text_secondary)
}

/// A link-styled button, the `Button variant="link"` the page uses.
pub(super) fn link(p: &Palette, key: &str, value: &str) -> El {
    text(value.to_owned())
        .key(key)
        .role("button")
        .label(value.to_owned())
        .focusable(true)
        .font(type_::LABEL)
        .color(p.theme.text_secondary)
}

/// The page: header, server alert, saved accounts or the form, explainer and
/// footer, in the order `LoginPage.tsx` renders them.
#[must_use]
pub fn page(s: &crate::State, p: &Palette) -> Vec<El> {
    let mut rows = vec![header(s, p)];
    if s.server_status.has_issue() {
        rows.push(server_alert(s, p));
    }
    if s.login_manual {
        rows.push(form(s, p));
        rows.push(explainer(p));
    } else {
        rows.push(saved_accounts(s, p));
    }
    rows.push(footer(p));
    rows
}

pub(super) fn header(s: &crate::State, p: &Palette) -> El {
    let mut languages = row().key("login-languages").gap(space::S1).items_center();
    for code in LANGUAGE_CODES {
        let active = resolve_locale(Some(&s.login_language)) == code;
        languages = languages.child(
            text((*code).to_owned())
                .key(format!("login-language-{code}"))
                .role("button")
                .label(language_name(code).to_owned())
                .checked(active)
                .focusable(true)
                .font(type_::MONO_CAPTION)
                .color(if active { p.accent } else { p.theme.text_secondary })
                .on_press(move |s: &mut crate::State| s.login_language = (*code).to_owned()),
        );
    }
    col()
        .key("login-card")
        .w_full()
        .padding(space::S3)
        .gap(space::S1)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(text("VRCX-0".to_owned()).font(type_::TITLE).color(p.theme.text))
                .child(languages),
        )
        .child(label(p, "login-tagline", string("view.login.tagline")))
}

pub(super) fn server_alert(s: &crate::State, p: &Palette) -> El {
    let mut body = col()
        .key("login-server-alert")
        .w_full()
        .padding(space::S2)
        .gap(2.0)
        .radius(radius::SM)
        .fill(p.theme.card)
        .border(1.0, if s.server_status.is_major() { p.accent } else { p.theme.card_border })
        .child(
            text(string("status_bar.servers_issue").to_owned())
                .font(type_::BODY)
                .color(p.theme.text),
        );
    if !s.server_status.message().is_empty() {
        body = body.child(label(p, "login-server-alert-message", s.server_status.message()));
    }
    body.child(link(p, "login-server-alert-link", string("status_bar.view_status")))
}
pub(super) fn saved_accounts(s: &crate::State, p: &Palette) -> El {
    if s.saved_accounts.is_empty() {
        // Without a saved account the manual form is what the page shows.
        let page = crate::login::page_without_accounts(s, p);
        return page;
    }
    let (switchable, requires_login) =
        partition(&s.saved_accounts, Some(&s.active_saved_user_id));
    let mut body = col()
        .key("login-saved-accounts")
        .w_full()
        .padding(space::S3)
        .gap(space::S2)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            text(string("view.login.savedAccounts").to_owned())
                .font(type_::BODY)
                .color(p.theme.text),
        );
    if !switchable.is_empty() && !requires_login.is_empty() {
        body = body.child(group_label(
            p,
            "login-saved-group-with-password",
            string("view.login.saved_group.with_password"),
            string("view.login.saved_group.with_password_hint"),
        ));
    }
    for entry in &switchable {
        body = body.child(account_row(s, p, entry, true));
    }
    if !requires_login.is_empty() {
        body = body.child(group_label(
            p,
            "login-saved-group-without-password",
            string("view.login.saved_group.without_password"),
            string("view.login.saved_group.without_password_hint"),
        ));
        for entry in &requires_login {
            body = body.child(account_row(s, p, entry, false));
        }
    }
    body.child(
        text(string("view.login.useOtherAccount").to_owned())
            .key("login-use-other")
            .role("button")
            .label(string("view.login.useOtherAccount").to_owned())
            .focusable(true)
            .font(type_::LABEL)
            .color(p.accent)
            .on_press(|s: &mut crate::State| s.login_manual = true),
    )
}

/// The manual form, for the page when no account is saved.
#[doc(hidden)]
pub fn page_without_accounts(s: &crate::State, p: &Palette) -> El {
    form(s, p)
}

pub(super) fn group_label(p: &Palette, key: &str, title: &str, hint: &str) -> El {
    row()
        .key(key)
        .w_full()
        .justify_between()
        .child(label(p, &format!("{key}-title"), title))
        .child(label(p, &format!("{key}-hint"), hint))
}

#[path = "login_part.rs"]
mod part;
pub(crate) use part::*;
