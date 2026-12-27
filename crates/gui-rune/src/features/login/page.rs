//! The sign-in page (`LoginPage.tsx` and its header, alerts and footer).

use rune::{col, row, text, El, ScrollSpec, Tx};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem,
    Spinner,
};

use super::{accounts, auto, cards, foot, qr_card, settings, transfer, QrView, Step};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const STATUS_PAGE: &str = "https://status.vrchat.com/";

/// Opens a web page, saying so when the system cannot.
pub(super) fn open_link(s: &mut State, url: &str, tx: &mut Tx) {
    if tx.open_url(url).is_err() {
        s.ui.toasts.error(format!(
            "{} {url}",
            i18n::t(
                "ui.login.open_link_failed",
                "Open this address in your browser:"
            )
        ));
    }
}

/// A small button.
pub(super) fn link(
    k: &Kit,
    key: &str,
    label: String,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}

/// A notice box with an icon, a title, a line of detail and what to do.
fn notice(
    k: &Kit,
    key: &str,
    color: rune::Color,
    title: String,
    detail: String,
    action: Option<El>,
) -> El {
    row()
        .key(key.to_owned())
        .role("alert")
        .label(title.clone())
        .w_full()
        .gap(8.0)
        .padding(12.0)
        .items_start()
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .child(rune::icon(&icons::TRIANGLE_ALERT, 16.0).color(color))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(2.0)
                .child(text(title).font(k.ty.ui_medium).color(k.c.text_base).wrap())
                .children(
                    (!detail.is_empty())
                        .then(|| text(detail).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap()),
                ),
        )
        .children(action)
}

pub(super) fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let login = &s.features.login;
    if login.starting {
        return col().key("login").w_full().h_full().center().child(Spinner::new().build(k));
    }
    let mut body = col()
        .key("login-column")
        .w_full()
        .max_w(440.0)
        .gap(12.0)
        .child(header(s, k, layer));

    let indicator = s.store.connection.indicator.as_str();
    if !indicator.is_empty() && indicator != "none" {
        let color = if matches!(indicator, "major" | "critical") {
            k.c.danger.icon
        } else {
            k.c.icon_base
        };
        let view = link(
            k,
            "login-status-page",
            i18n::display("status_bar.view_status"),
            |s, tx| {
                open_link(s, STATUS_PAGE, tx);
            },
        );
        body = body.child(notice(
            k,
            "login-server-status",
            color,
            i18n::display("status_bar.servers_issue"),
            s.store.connection.summary.clone(),
            Some(view),
        ));
    }
    if let Some(prepared) = login.prepared.as_ref().filter(|prepared| prepared.expired) {
        if let Some(entry) = accounts::find(s, &prepared.user_id) {
            body = body.child(notice(
                k,
                "login-expired",
                k.c.icon_base,
                i18n::display_with(
                    "view.login.expired_account.title",
                    &[("name", &accounts::display_name(&entry.user))],
                ),
                i18n::display("view.login.expired_account.description"),
                None,
            ));
        }
    }
    if let Some(error) = &login.error {
        let dismiss = IconButton::new(&icons::X)
            .variant(IconButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .label(i18n::display("common.actions.close"))
            .help(i18n::display("common.actions.close"))
            .on_press(|s: &mut State| s.features.login.error = None)
            .build(k)
            .key("login-error-close");
        body = body.child(notice(
            k,
            "login-error",
            k.c.danger.icon,
            error.clone(),
            String::new(),
            Some(dismiss),
        ));
    }
    if let Step::Countdown { left } = login.step {
        body = body.child(countdown(k, left));
    }

    let has_accounts = !login.loading && !accounts::saved_accounts(s).is_empty();
    let show_qr = login.qr != QrView::Closed;
    let show_saved = has_accounts && !login.use_form;
    body = body.child(if show_qr {
        qr_card::qr(s, k)
    } else if login.loading && login.snapshot.is_none() {
        row()
            .w_full()
            .key("login-loading")
            .h(120.0)
            .center()
            .child(Spinner::new().build(k))
    } else if show_saved {
        cards::saved(s, k)
    } else {
        cards::form(s, k, has_accounts)
    });
    if !show_qr && !show_saved {
        body = body.child(foot::explainer(s, k));
    }
    body = body.child(foot::footer(s, k));

    col()
        .key("login")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        // In the middle of a tall window, from the top of a low one.
        .child(
            col().w_full().grow(1.0).padding(24.0).items_center().justify_center().child(body),
        )
}

fn header(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let language = crate::ui::LanguageSelect {
        key: "login-language",
        label: i18n::display("view.settings.appearance.appearance.language"),
        width: 160.0,
        current: i18n::language(),
        list: &s.ui.app_language,
        // Whatever is done on the page stops the automatic sign-in.
        reach: |s| {
            auto::cancel_countdown(s);
            &mut s.ui.app_language
        },
    }
    .build(k, layer, |s, code, _tx| settings::set_language(s, code));

    let busy = s.features.login.busy();
    let validating = matches!(
        s.features.login.settings.restore,
        settings::Restore::Validating { .. }
    );
    let more = IconButton::new(&icons::SETTINGS)
        .variant(IconButtonVariant::Ghost)
        .label(i18n::display("view.login.more_options"))
        .help(i18n::display("view.login.more_options"))
        .expanded(s.ui.is_open("login-more"))
        .on_press(|s: &mut State| {
            auto::cancel_countdown(s);
            s.ui.toggle("login-more");
        })
        .build(k)
        .key("login-more");
    let menu = Menu::new("login-more-menu")
        .trigger(more)
        .item(
            MenuItem::new(i18n::display("view.login.proxy_settings"))
                .icon(&icons::SERVER_COG)
                .on_select(|s: &mut State| {
                    s.ui.open = None;
                    settings::open_proxy_settings(s);
                }),
        )
        .item(
            MenuItem::new(i18n::display("profile_backup.restore_from_backup"))
                .icon(&icons::DATABASE_BACKUP)
                .disabled(busy || validating)
                .on_select_tx(|s: &mut State, tx| {
                    s.ui.open = None;
                    transfer::choose_backup(s, tx);
                }),
        )
        .open(s.ui.is_open("login-more"))
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer);

    let title = text(crate::TITLE)
        .font(rune::TextStyle::new(20.0, 650.0))
        .color(k.c.text_base)
        .truncate()
        .grow(1.0)
        .w(0.0);
    let bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(title)
        .children(validating.then(|| Spinner::new().build(k)))
        .child(language)
        .child(menu);
    let tagline =
        text(i18n::display("view.login.tagline")).font(k.ty.ui).color(k.c.text_muted).wrap().w_full();
    col().key("login-header").w_full().gap(4.0).child(bar).child(tagline)
}

fn countdown(k: &Kit, left: u64) -> El {
    let message = i18n::display_with(
        "message.auto_login_delay_countdown",
        &[("seconds", &left.to_string())],
    );
    row()
        .key("login-countdown")
        .role("status")
        .label(message.clone())
        .w_full()
        .gap(8.0)
        .padding(12.0)
        .items_center()
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .child(Spinner::new().build(k))
        .child(
            text(message)
                .font(k.ty.ui)
                .color(k.c.text_base)
                .wrap()
                .grow(1.0)
                .w(0.0),
        )
        .child(link(
            k,
            "login-countdown-cancel",
            i18n::display("common.actions.cancel"),
            |s, _tx| {
                auto::cancel_countdown(s);
            },
        ))
}
