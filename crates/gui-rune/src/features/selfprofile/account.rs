//! VRChat account: its standing and the content filters.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde_json::{Value, json};

use super::{editor, host, model, widgets};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

const FILTERS: [(&str, &str); 5] = [
    ("content_gore", "gore"),
    ("content_horror", "horror"),
    ("content_violence", "violence"),
    ("content_sex", "sex"),
    ("content_adult", "adult"),
];

pub(super) fn fetch(s: &mut State) {
    let editor = &mut s.features.selfprofile.editor;
    if matches!(editor.standing_load, Load::Loading | Load::Ready) {
        return;
    }
    editor.standing_load = Load::Loading;
    host::load(
        s,
        "app__vrchat_current_user_account_standing_get",
        |host| async move { host::body(host.vrchat_remote().account_standing().await) },
        |s, result: Result<Value, String>, _tx| {
            let editor = &mut s.features.selfprofile.editor;
            match result {
                Ok(standing) => {
                    editor.standing = standing;
                    editor.standing_load = Load::Ready;
                }
                Err(error) => editor.standing_load = Load::Failed(error),
            }
        },
    );
}

fn fact(k: &Kit, label: String, value: String, color: rune::Color) -> El {
    row()
        .w_full()
        .gap(12.0)
        .child(text(label).font(k.ty.ui).color(k.c.text_muted).w(160.0))
        .child(text(value).font(k.ty.ui).color(color))
}

fn standing(s: &State, k: &Kit) -> El {
    let editor = &s.features.selfprofile.editor;
    let title = i18n::display("dialog.user.vrchat_account.tabs.account_standing");
    if editor.standing_load != Load::Ready {
        let wait = editor::waiting(k, &editor.standing_load, |s, _| fetch(s));
        return widgets::block(k, &title, None, wait);
    }
    let answer = &editor.standing;
    let word = model::text(answer, "standing");
    let color = if word == "good" { k.c.text_base } else { k.c.danger.fg };
    let mut body = col().w_full().gap(4.0).child(fact(
        k,
        i18n::display("dialog.user.account_standing.status"),
        match word {
            "" => "—".to_owned(),
            "good" => i18n::t("ui.selfprofile.standing_good", "Good"),
            other => model::texture_label(other),
        },
        color,
    ));
    let days = answer.get("issueClearDays").and_then(Value::as_i64).unwrap_or(0);
    // VRChat sends the days for a good standing too, when nothing is left to clear.
    if days > 0 && word != "good" {
        let label = i18n::display("dialog.user.account_standing.issue_clear_days");
        body = body.child(fact(k, label, days.to_string(), k.c.text_base));
    }
    let sanctions = model::array(answer, "sanctions").len();
    if sanctions > 0 {
        let label = i18n::display("dialog.user.account_standing.sanctions");
        body = body.child(fact(k, label, sanctions.to_string(), k.c.danger.fg));
    }
    let open = editor.standing_raw;
    let toggle = Button::new(i18n::display("dialog.user.account_standing.raw_data"))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .icon(if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT })
        .on_press(|s: &mut State| {
            let editor = &mut s.features.selfprofile.editor;
            editor.standing_raw = !editor.standing_raw;
        })
        .build(k)
        .key("standing-raw");
    body = body.child(row().pt(6.0).child(toggle));
    if open {
        let raw = serde_json::to_string_pretty(answer).unwrap_or_default();
        body = body.child(
            col()
                .w_full()
                .padding(8.0)
                .radius(k.radius.sm)
                .fill(k.c.surface_raised)
                .child(text(raw).font(k.ty.mono).color(k.c.text_base).wrap().w_full()),
        );
    }
    widgets::block(k, &title, None, body)
}

fn chosen(user: &Value) -> Vec<String> {
    model::strings(user, "contentFilters")
        .into_iter()
        .filter(|filter| FILTERS.iter().any(|(known, _)| known == filter))
        .map(str::to_owned)
        .collect()
}

fn filters(s: &State, k: &Kit) -> El {
    let user = host::me(s);
    let title = i18n::display("dialog.user.vrchat_account.tabs.content_filters");
    let note = |key: &str| widgets::note(k, &i18n::display(key));
    if model::flag(&user, "hideContentFilterSettings") {
        let body = note("dialog.user.vrchat_account.content_filters.unavailable");
        return widgets::block(k, &title, None, body);
    }
    let on = chosen(&user);
    let busy = s.features.selfprofile.busy;
    let switches = FILTERS.map(|(filter, name)| {
        let label =
            i18n::display(&format!("dialog.user.vrchat_account.content_filters.items.{name}"));
        let enabled = on.iter().any(|value| value == filter);
        let mut next: Vec<String> =
            on.iter().filter(|value| *value != filter).cloned().collect();
        if !enabled {
            next.push(filter.to_owned());
        }
        widgets::toggle(k, filter, &label, enabled, busy, move |s, _tx| {
            let done = i18n::t("ui.selfprofile.filters_updated", "Content filters updated");
            host::patch(
                s,
                json!({ "contentFilters": next }),
                done,
                "dialog.user.vrchat_account.content_filters.update_failed",
            );
        })
    });
    let body = col()
        .w_full()
        .child(note("dialog.user.vrchat_account.content_filters.description").pb(4.0))
        .children(switches);
    widgets::block(k, &title, None, body)
}

pub(super) fn view(s: &State, k: &Kit) -> El {
    col().w_full().gap(16.0).child(filters(s, k)).child(standing(s, k))
}
