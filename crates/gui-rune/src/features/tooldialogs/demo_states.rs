//! The states of each dialog that made-up rows alone do not reach: loading,
//! failed, empty, asking to confirm and with a dropdown open.

use super::{launcher, llm, presence_model as rules};
use crate::state::State;
use crate::store::Load;

const FAILURE: &str = "The server did not answer (demo).";

fn set_load(s: &mut State, tool: &str, load: Load) {
    let data = &mut s.features.tooldialogs;
    match tool {
        "app-launcher" => data.launcher.load = load,
        "llm-endpoints" => data.llm.load = load,
        "presence-schedule" | "presence-room-rules" => data.presence.load = load,
        "presence-invite-requests" => data.reply.load = load,
        "export-notes" => data.notes.load = load,
        "purchase-history" => {
            data.purchases.load = load.clone();
            data.purchases.transactions_load = load;
        }
        _ => data.export.load = load,
    }
}

fn empty(s: &mut State, tool: &str) {
    let data = &mut s.features.tooldialogs;
    match tool {
        "app-launcher" => {
            data.launcher.snapshot.entries.clear();
            data.launcher.draft = None;
        }
        "llm-endpoints" => data.llm.endpoints.clear(),
        "presence-schedule" | "presence-room-rules" => {
            data.presence.rules.clear();
            data.presence.select("");
        }
        "export-notes" => data.notes.rows.clear(),
        "purchase-history" => {
            data.purchases.purchases.clear();
            data.purchases.transactions.clear();
        }
        _ => data.export.text = rune::TextEdit::default(),
    }
}

fn open_menu(s: &mut State, key: &str) {
    s.features.tooldialogs.menu = Some(format!("tooldialogs-select:{key}"));
}

pub(super) fn apply(s: &mut State, tool: &str, mode: &str) {
    match (tool, mode) {
        (_, "loading") => set_load(s, tool, Load::Loading),
        (_, "error") => set_load(s, tool, Load::Failed(FAILURE.to_owned())),
        (_, "empty") => empty(s, tool),
        ("app-launcher", "confirm") => launcher::confirm_remove(s),
        ("llm-endpoints", "confirm") => llm::ask_delete(s, "1".to_owned(), "OpenAI".to_owned()),
        ("llm-endpoints", "edit" | "menu") => {
            let first = s.features.tooldialogs.llm.endpoints.first().map(llm::Draft::edit);
            s.features.tooldialogs.llm.draft = first;
            if mode == "menu" {
                open_menu(s, "llm-preset");
            }
        }
        ("presence-schedule", "menu") => open_menu(s, "presence-status"),
        ("presence-schedule", "menu2") => open_menu(s, "presence-priority"),
        ("presence-room-rules", "menu") => open_menu(s, "presence-preset"),
        ("presence-room-rules", "groups") => {
            s.features.tooldialogs.options.joined =
                vec![("grp_1".into(), "Cat Cafe".into()), ("grp_2".into(), "Night Club".into())];
            s.features.tooldialogs.options.joined_load = Load::Ready;
            if let Some(rule) = s.features.tooldialogs.presence.rules.first_mut() {
                rule["preset"] = "inSelectedGroupInstances".into();
                rules::toggle(rule, "selectedInstanceGroupIds", "grp_1");
                rules::toggle(rule, "selectedInstanceTypes", "groupPlus");
                rules::rebuild(rule);
            }
        }
        ("presence-invite-requests", "menu") => open_menu(s, "reply-message"),
        ("purchase-history", "menu") => open_menu(s, "purchase-type"),
        ("export-notes", "picture") => {
            let data = &mut s.features.tooldialogs.notes;
            data.picture = data.rows.first().map(|row| row.id.clone());
        }
        ("export-notes", "running") => {
            let data = &mut s.features.tooldialogs.notes;
            data.running = true;
            data.done = 2;
            data.total = 6;
            data.error = format!("Juno: {FAILURE}");
        }
        _ => {}
    }
}
