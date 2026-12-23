//! Made-up data for looking at the dialogs offline.

use vrcx_0_assistant::LlmEndpointDto;
use vrcx_0_host_desktop::auto_launch::{
    AppLauncherEntry, AppLauncherEntryKind, AppLauncherPickedTarget,
};

use super::{export, launcher, launcher_model, notes};
use crate::state::State;
use crate::store::Load;

fn endpoint(id: &str, name: &str, url: &str, models: &[&str]) -> LlmEndpointDto {
    LlmEndpointDto {
        id: id.into(),
        name: name.into(),
        base_url: url.into(),
        api_key: String::new(),
        has_key: !models.is_empty(),
        models: models.iter().map(|model| (*model).to_owned()).collect(),
        model_reasoning: Vec::new(),
        last_detected_at: None,
    }
}

fn app(id: &str, name: &str, target: &str, kind: AppLauncherEntryKind) -> AppLauncherEntry {
    launcher_model::fresh(
        id.into(),
        AppLauncherPickedTarget {
            kind,
            name: name.into(),
            target: target.into(),
            process_name: None,
            working_directory: None,
        },
    )
}

/// Fills every dialog, so whichever is opened has something to show.
pub fn fill(s: &mut State) {
    let memos = s
        .store
        .roster
        .by_name()
        .iter()
        .take(6)
        .map(|friend| (friend.id.clone(), format!("Met at the karaoke night. {}", friend.name)))
        .collect();
    let rows = notes::differences(s, &memos);
    let local = AppLauncherEntryKind::LocalApp;
    let entries = vec![
        app("a", "VRCFaceTracking", "/opt/vrcft/VRCFaceTracking", local.clone()),
        app("b", "OSC Leash", "/home/sam/tools/oscleash/run.sh", local),
        app("c", "wlx-overlay-s", "1172470", AppLauncherEntryKind::SteamApp),
    ];
    let data = &mut s.features.tooldialogs;
    data.export = export::Export {
        load: Load::Ready,
        text: rune::TextEdit::new("UserID,DisplayName,LocalNote\nusr_1,Ami,\nusr_2,Bea,\"plays bass, Fridays\""),
        ..export::Export::default()
    };
    data.notes.rows = rows;
    data.notes.load = Load::Ready;
    data.launcher = launcher::Launcher {
        load: Load::Ready,
        draft: entries.first().cloned().map(launcher::Draft::new),
        snapshot: launcher::Snapshot { enabled: true, entries, active_session: None },
        ..launcher::Launcher::default()
    };
    data.llm.load = Load::Ready;
    data.llm.endpoints = vec![
        endpoint(
            "1",
            "OpenAI",
            "https://api.openai.com/v1",
            &["gpt-5", "gpt-5-mini", "o4", "gpt-4.1"],
        ),
        endpoint("2", "Local llama", "http://127.0.0.1:8080/v1", &[]),
    ];
    super::demo_more::fill(s, "", "");
}

/// Draws the dialog of `tool` over the made-up data, without loading anything.
/// `tool` may end in `.<state>`: `loading`, `error`, `empty`, `confirm`, `menu`
/// and the few states of one dialog that `demo_states` knows.
pub fn show(s: &mut State, tool: &str) {
    let (tool, mode) = tool.split_once('.').unwrap_or((tool, ""));
    super::demo_more::fill(s, tool, mode);
    s.ui.open = Some(format!("tool:{tool}"));
    s.features.tooldialogs.loaded = super::own(tool);
    super::demo_states::apply(s, tool, mode);
}
