//! The cover over a locked window (`PrivacyLockOverlay.tsx`). While it is up
//! nothing else is in the window.

use rune::{col, el, row, text, Color, El, ScrollSpec, SurfaceFit};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Spinner};

use super::{actions, code, dialog, recovery, Method};
use crate::i18n;
use crate::privacylock::Phase;
use crate::state::State;
use crate::ui::icons;

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(phase) = actions::covering(s) else {
        dialog::build(s, k, layer);
        return;
    };
    let body = if phase == Phase::Locked {
        panel(s, k)
    } else {
        Spinner::new().build(k)
    };
    layer.push(
        col()
            .key("privacy-lock")
            .role("dialog")
            .label(i18n::display("privacy_lock.locked_title"))
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(k.c.page)
            .modal_trap()
            .scroll(ScrollSpec::default())
            .child(col().w_full().grow(1.0).padding(24.0).center().child(body)),
    );
}

fn avatar(s: &State, k: &Kit) -> El {
    let url = s.store.session.as_ref().and_then(|session| {
        [
            "userIcon",
            "profilePicOverrideThumbnail",
            "currentAvatarThumbnailImageUrl",
        ]
        .iter()
        .filter_map(|field| session.user[*field].as_str())
        .find(|url| !url.is_empty())
    });
    match url.and_then(|url| s.ui.images.get(&s.backend, url, 64.0)) {
        Some(pixels) => el()
            .size(64.0, 64.0)
            .radius(32.0)
            .pixels_fit(&pixels, SurfaceFit::Fill),
        None => el()
            .size(64.0, 64.0)
            .radius(32.0)
            .fill(k.c.surface_raised)
            .center()
            .child(rune::icon(&icons::LOCK, 24.0).color(k.c.icon_muted)),
    }
}

fn state_dot(k: &Kit, label: &str, ok: bool) -> El {
    let color: Color = if ok {
        k.c.success.icon
    } else {
        k.c.danger.icon
    };
    row()
        .gap(6.0)
        .items_center()
        .child(el().size(8.0, 8.0).radius(4.0).fill(color))
        .child(
            text(i18n::display(label))
                .font(k.ty.small)
                .color(k.c.text_muted),
        )
}

fn quiet(k: &Kit, key: &str, label: &str, press: fn(&mut State)) -> El {
    Button::new(i18n::display(label))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press(press)
        .build(k)
        .key(key.to_owned())
}

fn panel(s: &State, k: &Kit) -> El {
    let lock = &s.features.lock;
    let indicator = s.store.connection.indicator.as_str();
    let healthy = indicator.is_empty() || indicator == "none";
    let signing_out = actions::is_signing_out(s);
    col()
        .key("privacy-lock-panel")
        .w_full()
        .max_w(340.0)
        .padding(24.0)
        .gap(16.0)
        .items_center()
        .radius(16.0)
        .border(1.0, k.c.border_muted)
        .child(avatar(s, k))
        .child(
            text(i18n::display("privacy_lock.locked_title"))
                .font(k.ty.body_medium)
                .color(k.c.text_base),
        )
        .child(if lock.recovering {
            recover(s, k)
        } else {
            unlock(s, k)
        })
        .child(
            row()
                .gap(12.0)
                .child(state_dot(k, "status_bar.servers", healthy))
                .child(state_dot(
                    k,
                    "status_bar.realtime_connection",
                    s.store.connection.realtime,
                )),
        )
        .child(
            row().gap(8.0).child(
                Button::new(i18n::display("privacy_lock.action.logout"))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .disabled(signing_out)
                    .on_press_tx(actions::sign_out)
                    .build(k)
                    .key("lock-sign-out"),
            ),
        )
}

fn unlock(s: &State, k: &Kit) -> El {
    let lock = &s.features.lock;
    col()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            code::digits(
                k,
                ("lock-code", i18n::display("privacy_lock.field.password")),
                &lock.unlock,
                lock.submitting,
                lock.unlock_error.as_ref(),
                |s| &mut s.features.lock.unlock,
                actions::unlock,
            )
            .w(140.0),
        )
        .child(quiet(k, "lock-forgot", "privacy_lock.action.forgot", |s| {
            s.features.lock.recovering = true;
            s.features.lock.unlock.clear();
            s.features.lock.unlock_error = None;
            if !actions::has_saved_password(s) {
                actions::pick_method(s, Method::Qr);
            }
        }))
}

fn recover(s: &State, k: &Kit) -> El {
    let lock = &s.features.lock;
    let saved = actions::has_saved_password(s);
    let method = actions::method(s, if saved { Method::Password } else { Method::Qr });
    let body = match method {
        Method::Qr => code::qr(s, k),
        Method::Password if !saved => {
            text(i18n::display("privacy_lock.recover.password_unavailable"))
                .font(crate::ui::small_print(k))
                .color(k.c.text_muted)
                .wrap()
                .w_full()
        }
        Method::Password => col()
            .w_full()
            .gap(8.0)
            .child(
                text(i18n::display("privacy_lock.recover.description"))
                    .font(crate::ui::small_print(k))
                    .color(k.c.text_muted)
                    .wrap()
                    .w_full(),
            )
            .child(code::account_password(s, k, actions::clear_with_password))
            .child(
                Button::new(i18n::display("privacy_lock.action.clear_and_unlock"))
                    .variant(ButtonVariant::Contrast)
                    .disabled(lock.submitting || lock.account.text.is_empty())
                    .on_press(actions::clear_with_password)
                    .build(k)
                    .key("lock-clear")
                    .w_full(),
            ),
    };
    col()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(code::methods(k, method, lock.submitting))
        .child(body)
        .child(quiet(k, "lock-back", "privacy_lock.action.back", |s| {
            s.features.lock.recovering = false;
            s.features.lock.method = None;
            s.features.lock.account.clear();
            s.features.lock.errors = Default::default();
            recovery::cancel_qr(s);
        }))
}
