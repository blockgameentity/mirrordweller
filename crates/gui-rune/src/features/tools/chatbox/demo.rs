//! A made-up configuration for looking at the page offline.

use vrcx_0_application_game::chatbox::{ChatboxConfig, ChatboxPage, ChatboxPageLine};

use super::model::{Heart, Status, PRESETS};
use crate::state::State;

pub fn demo(s: &mut State) {
    let chatbox = &mut s.features.tools.chatbox;
    let mut config = ChatboxConfig { enabled: true, status_enabled: true, ..ChatboxConfig::default() };
    config.messages.quick_phrases =
        vec!["brb, getting water".into(), "Mic is muted, typing here".into()];
    config.pages.push(ChatboxPage {
        id: "demo-system".into(),
        enabled: false,
        seconds: 6,
        lines: vec![ChatboxPageLine {
            id: "demo-stats".into(),
            template: "CPU {cpu} · RAM {memory}".into(),
            formats: PRESETS[9].formats(Default::default()),
        }],
    });
    chatbox.drafts.sync(&config);
    chatbox.config = Some(config);
    chatbox.set_status(Status {
        activity: "status".into(),
        preview: "21:42\n♪ Night Drive - Kaisei\n━━━━●───── 1:24 / 3:58".into(),
        page_id: Some("default".into()),
        page_number: Some(1),
        page_count: 2,
        page_duration_seconds: Some(8),
        page_elapsed_seconds: Some(3),
        ..Status::default()
    });
    chatbox.heart = Some(Heart {
        enabled: true,
        phase: "connected".into(),
        device_name: Some("Polar H10".into()),
        bpm: Some(72),
        problem: None,
        send_parameters: true,
    });
    chatbox.composer.translation_enabled = true;
    chatbox.composer.target = "ja".into();
}
