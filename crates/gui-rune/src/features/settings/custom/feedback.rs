//! Sending a note to the developers.

use std::time::{Duration, Instant};

use rune::{El, TextEdit, Tx, row, text};
use rune_kit::{Kit, Spinner, TextArea};

use crate::features::settings::rows;
use crate::i18n;
use crate::state::State;
use crate::ui;

const MAX: usize = 2000;
const COOLDOWN: Duration = Duration::from_secs(60);
const ISSUES: &str = "https://github.com/Map1en/VRCX-0/issues";
const DISCORD: &str = "https://discord.gg/fehKP3SVPN";

#[derive(Debug, Clone, Default)]
pub struct Data {
    draft: TextEdit,
    sending: bool,
    sent: Option<Instant>,
    thanks: bool,
}

fn data(s: &mut State) -> &mut Data {
    &mut s.features.settings.custom.feedback
}

fn words(key: &str) -> String {
    i18n::display(&format!("view.settings.feedback.{key}"))
}

fn waiting(data: &Data) -> u64 {
    data.sent
        .map_or(Duration::ZERO, |sent| COOLDOWN.saturating_sub(sent.elapsed()))
        .as_millis()
        .div_ceil(1000) as u64
}

/// Redraws once a second while the next message has to wait.
fn tick(s: &mut State) {
    if waiting(data(s)) == 0 {
        return;
    }
    s.backend.call(
        "feedback_cooldown",
        |_host| async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            Ok::<_, String>(())
        },
        |s, _result, _tx| tick(s),
    );
}

fn submit(s: &mut State, _tx: &mut Tx) {
    let data = data(s);
    let content = data.draft.text.clone();
    if data.sending || waiting(data) > 0 || content.trim().is_empty() {
        return;
    }
    if content.chars().count() > MAX {
        s.ui.toasts.error(format!("{}/{MAX}", content.chars().count()));
        return;
    }
    data.sending = true;
    s.backend.call(
        "app__telemetry_submit_feedback",
        move |host| async move {
            let sent = host.submit_telemetry_feedback(&content).await;
            sent.map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            let data = self::data(s);
            data.sending = false;
            match result {
                Ok(_) => {
                    data.draft = TextEdit::default();
                    data.sent = Some(Instant::now());
                    data.thanks = true;
                    tick(s);
                }
                Err(_) => s.ui.toasts.error(words("error_generic")),
            }
        },
    );
}

fn link(k: &Kit, label: &str, url: &'static str) -> El {
    rows::button(k, label, label, move |s, tx| {
        if let Err(error) = tx.open_url(url) {
            s.ui.toasts.error(error.to_string());
        }
    })
}

#[must_use]
pub fn view(s: &State, k: &Kit) -> El {
    let data = &s.features.settings.custom.feedback;
    let wait = waiting(data);
    let typed = data.draft.text.chars().count();
    let status = if data.thanks && data.draft.text.is_empty() {
        words("thanks")
    } else if wait > 0 {
        i18n::display_with("view.settings.feedback.cooldown", &[("seconds", &wait.to_string())])
    } else if typed >= MAX * 4 / 5 {
        format!("{typed}/{MAX}")
    } else {
        String::new()
    };
    let field = TextArea::new(&data.draft)
        .label(words("title"))
        .placeholder(words("placeholder"))
        .rows(6)
        .width(None)
        .on_edit(|s: &mut State| &mut self::data(s).draft)
        .build(k)
        .key("feedback-text");
    let send = if data.sending {
        Spinner::new().build(k)
    } else {
        rows::button(k, "feedback-send", &words("submit"), submit)
    };
    let footer = row()
        .w_full()
        .gap(12.0)
        .items_center()
        .child(text(status).font(k.ty.small).color(k.c.text_muted).grow(1.0))
        .child(send);
    let help = row()
        .w_full()
        .px(12.0)
        .gap(8.0)
        .items_center()
        .child(rows::note(k, &words("more_help")))
        .child(link(k, "GitHub Issues", ISSUES))
        .child(link(k, "Discord", DISCORD));
    let message = ui::section(
        k,
        &words("title"),
        vec![
            rows::note(k, &words("description")).px(12.0),
            rows::note(k, &words("privacy_note")).px(12.0),
            row().w_full().px(12.0).child(field),
            footer.px(12.0),
        ],
    );
    rune::col()
        .key("feedback")
        .w_full()
        .gap(6.0)
        .child(message)
        .child(rows::note(k, &words("reply_note")).px(12.0))
        .child(help)
}
