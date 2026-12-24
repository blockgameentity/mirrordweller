//! The sign-in page (`LoginPage.tsx` and its header, alerts and footer).

use rune::{col, row, spacer, text, El, ScrollSpec, Tx};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem, Select,
    Spinner,
};

use super::{accounts, auto, cards, qr_card, settings, transfer, QrView, Step};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const GITHUB: &str = "https://github.com/blockgameentity/mirrordweller";
const DISCORD: &str = "https://discord.gg/fehKP3SVPN";
const STATUS_PAGE: &str = "https://status.vrchat.com/";

const MIGRATION_KEY: &str = "view.settings.advanced.advanced.database_cleanup.legacy_migration";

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

/// A text-only button for the quiet links.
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
                        .then(|| text(detail).font(k.ty.small).color(k.c.text_muted).wrap()),
                ),
        )
        .children(action)
}

pub(super) fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let login = &s.features.login;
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
            .h(120.0)
            .center()
            .child(Spinner::new().build(k))
    } else if show_saved {
        cards::saved(s, k)
    } else {
        cards::form(s, k, has_accounts)
    });
    if !show_qr && !show_saved {
        body = body.child(explainer(s, k));
    }
    body = body
        .child(
            row().w_full().justify_center().child(
                Button::new(i18n::display(MIGRATION_KEY))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .icon(&icons::DATABASE)
                    .disabled(login.busy())
                    .on_press(transfer::check_migration)
                    .build(k)
                    .key("login-migrate"),
            ),
        )
        .child(footer(k));

    col()
        .key("login")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(col().w_full().padding(24.0).items_center().child(body))
}

fn header(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let names: Vec<&str> = i18n::LANGUAGES.iter().map(|(_, name)| *name).collect();
    let current = i18n::LANGUAGES
        .iter()
        .find(|(code, _)| *code == i18n::language())
        .map(|(_, name)| *name);
    let language = Select::new("login-language", &names)
        .current(current)
        .label(i18n::display("view.settings.appearance.appearance.language"))
        .width(160.0)
        .open(s.ui.is_open("login-language"))
        .on_toggle(|s: &mut State| {
            auto::cancel_countdown(s);
            s.ui.toggle("login-language");
        })
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(|s: &mut State, name: &str, _tx| {
            s.ui.open = None;
            if let Some((code, _)) = i18n::LANGUAGES.iter().find(|(_, known)| *known == name) {
                settings::set_language(s, code);
            }
        })
        .build(k, layer);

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

    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(2.0)
                .child(
                    text(crate::TITLE)
                        .font(rune::TextStyle::new(20.0, 650.0))
                        .color(k.c.text_base),
                )
                .child(
                    text(i18n::display("view.login.tagline"))
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .wrap(),
                ),
        )
        .children(validating.then(|| Spinner::new().build(k)))
        .child(language)
        .child(menu)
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

fn explainer(s: &State, k: &Kit) -> El {
    let open = s.features.login.explainer;
    let toggle = Button::new(i18n::display("view.login.account_explainer.title"))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .icon(if open {
            &icons::CHEVRON_DOWN
        } else {
            &icons::CHEVRON_RIGHT
        })
        .expanded(open)
        .on_press(|s: &mut State| s.features.login.explainer = !s.features.login.explainer)
        .build(k)
        .key("login-explainer");
    let lines = [
        "account_data",
        "password_destination",
        "local_storage",
        "open_source",
    ]
    .iter()
    .map(|key| {
        let line = i18n::display(&format!("view.login.account_explainer.{key}"));
        row()
            .w_full()
            .gap(6.0)
            .child(text("•").font(k.ty.small).color(k.c.text_muted))
            .child(
                text(line)
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .wrap()
                    .grow(1.0)
                    .w(0.0),
            )
    });
    col()
        .w_full()
        .items_center()
        .gap(4.0)
        .child(toggle)
        .children(open.then(|| {
            col()
                .w_full()
                .gap(4.0)
                .padding(12.0)
                .radius(8.0)
                .border(1.0, k.c.border_muted)
                .children(lines)
        }))
}

fn footer(k: &Kit) -> El {
    col()
        .w_full()
        .items_center()
        .gap(2.0)
        .pt(8.0)
        .child(
            row()
                .gap(4.0)
                .child(spacer())
                .child(link(k, "login-github", "GitHub".to_owned(), |s, tx| {
                    open_link(s, GITHUB, tx)
                }))
                .child(link(k, "login-discord", "Discord".to_owned(), |s, tx| {
                    open_link(s, DISCORD, tx)
                }))
                .child(spacer()),
        )
        .child(
            text(i18n::display("view.login.unofficial"))
                .font(k.ty.small)
                .color(k.c.text_faint)
                .wrap(),
        )
}
