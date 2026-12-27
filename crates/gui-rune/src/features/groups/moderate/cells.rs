//! What the cells of the user tables hold.

use rune::{El, row, text};
use rune_kit::{ButtonVariant, Checkbox, Kit, Spinner};
use serde_json::Value;

use super::actions::{self, RowAction};
use super::{Moderate, Tab, record};
use crate::entitydialog::Kind as Entity;
use crate::features::groups::widgets::{button, picture};
use crate::i18n::{self, moment};
use crate::state::State;
use crate::ui::icons;

pub(super) fn toggle(s: &mut State, user: &str) {
    let selected = &mut s.features.groups.moderate.table_mut().selected;
    if !selected.remove(user) {
        selected.insert(user.to_owned());
    }
}

pub fn open_user(s: &mut State, id: &str, name: &str, tx: &mut rune::Tx) {
    if !id.is_empty() {
        crate::shell::inspect(s, Entity::User, id, name, tx);
    }
}

fn status_cell(k: &Kit, status: &str) -> El {
    let lower = status.to_ascii_lowercase();
    let tone = if lower.contains("banned") {
        k.c.danger.icon
    } else if ["invited", "request", "pending"].iter().any(|word| lower.contains(word)) {
        k.c.warning.icon
    } else {
        // Being a member is the rule, so it stays quiet.
        k.c.text_muted
    };
    let label = if status.is_empty() { "\u{2014}".to_owned() } else { record::status_label(status) };
    text(label).font(k.ty.small).color(tone).truncate()
}

pub(super) fn actions_cell(s: &State, k: &Kit, entry: &Value) -> El {
    let moderate = &s.features.groups.moderate;
    let user = record::user_id(entry);
    let mut out = row().gap(4.0).justify_end().items_center();
    if !user.is_empty() && moderate.busy_row == user {
        return out.child(Spinner::new().build(k));
    }
    for &action in RowAction::of(moderate.tab) {
        if !super::can(&moderate.profile, action.permission()) {
            continue;
        }
        let target = entry.clone();
        let (key, label) = (format!("{action:?}-{user}"), i18n::display(action.label_key()));
        out = out.child(match action.icon() {
            Some(icon) => crate::ui::icon_button(k, key, icon, &label, false, move |s, _| {
                actions::ask(s, action, &target);
            }),
            None => button(k, &key, &label, ButtonVariant::Neutral, move |s, _| {
                actions::ask(s, action, &target);
            }),
        });
    }
    out
}

pub fn cell(s: &State, k: &Kit, entry: &Value, column: &str) -> El {
    let moderate = &s.features.groups.moderate;
    let user = record::user_id(entry).to_owned();
    let name = record::label(entry);
    match column {
        "select" => {
            let on = moderate.table().selected.contains(&user);
            Checkbox::new(on)
                .label(format!("{} {name}", i18n::display("common.actions.select")))
                .hide_label()
                .on_toggle(move |s: &mut State| toggle(s, &user))
                .build(k)
                .key(format!("select-{}", record::user_id(entry)))
        }
        "user" => {
            let shown = name.clone();
            row()
                .key(format!("open-{user}"))
                .role("button")
                .label(name.clone())
                .w_full()
                .gap(8.0)
                .items_center()
                .on_press_tx(move |s: &mut State, tx| open_user(s, &user, &shown, tx))
                .children((!tight(moderate)).then(|| picture(s, k, record::picture(entry), 26.0, 13.0, &icons::USERS_ROUND)))
                .child(text(name).font(k.ty.ui_medium).color(k.c.text_base).truncate().shrink().min_w(0.0))
        }
        "detail" => {
            let detail = record::detail(&moderate.profile, entry);
            let shown = if detail.is_empty() { "\u{2014}".to_owned() } else { detail.replace('\n', " ") };
            let out = text(shown).font(k.ty.small).color(k.c.text_muted).truncate().w_full();
            if detail.is_empty() { out } else { out.help(detail) }
        }
        "status" => status_cell(k, record::status(entry)),
        "date" => {
            let date = record::date(entry);
            let shown = if date.is_empty() { "\u{2014}".to_owned() } else { day_over_time(moderate, date) };
            text(shown).font(crate::ui::small_print(k)).color(k.c.text_faint).wrap().max_lines(2).w_full()
        }
        _ => actions_cell(s, k, entry).w_full(),
    }
}

/// The time goes under the day where both do not fit, so neither is broken in half.
pub(super) fn day_over_time(moderate: &Moderate, date: &str) -> String {
    // The buttons of a join request take more of the row.
    let room = if moderate.tab == Tab::Requests { 1150.0 } else { 1000.0 };
    moment::written(date, if moderate.size.0 >= room { moment::recent } else { moment::stacked })
}

/// Too narrow for pictures beside the names.
fn tight(moderate: &Moderate) -> bool {
    moderate.size.0 > 0.0 && moderate.size.0 < 700.0
}

