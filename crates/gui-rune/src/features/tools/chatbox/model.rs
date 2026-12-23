//! What the chatbox page reads from the runtime, and the preset lines.

use serde::Deserialize;
use vrcx_0_application_game::chatbox::{ChatboxFormats, ChatboxMemoryFormat, ChatboxProgressStyle};

use crate::i18n;

/// `ChatboxStatus` as it crosses the event boundary (the crate type only
/// serialises).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Status {
    pub activity: String,
    pub pause_reason: Option<String>,
    pub preview: String,
    pub page_id: Option<String>,
    pub page_number: Option<u32>,
    pub page_count: u32,
    pub page_duration_seconds: Option<u32>,
    pub page_elapsed_seconds: Option<u32>,
    pub manual_afk: bool,
    pub vr_mode: bool,
}

impl Status {
    /// `chatboxStatusLabelKey`.
    pub fn label_key(&self) -> &'static str {
        match self.pause_reason.as_deref() {
            Some("disabled") => "view.tools.chatbox.status.off",
            Some("isolated") => "view.tools.chatbox.status.isolated",
            Some("gameNotRunning") => "view.tools.chatbox.status.game_not_running",
            _ => match self.activity.as_str() {
                "status" => "view.tools.chatbox.status.showing",
                "manual" => "view.tools.chatbox.status.manual",
                "afk" => "view.tools.chatbox.status.afk",
                _ => "view.tools.chatbox.status.off",
            },
        }
    }

    /// Seconds until the next page, `elapsed` seconds after this arrived.
    pub fn next_page_in(&self, elapsed: u64) -> Option<i64> {
        let facts = crate::chatbox::Status {
            activity_is_status: self.activity == "status",
            page_count: self.page_count,
            pause_reason_present: self.pause_reason.is_some(),
            page_duration_seconds: self.page_duration_seconds.map(i64::from),
            page_elapsed_seconds: self.page_elapsed_seconds.map(i64::from),
        };
        let millis = i64::try_from(elapsed).unwrap_or(0).saturating_mul(1000);
        crate::chatbox::seconds_until_next_page(&facts, 0, millis)
    }
}

/// Why sending is not possible right now, as a sentence.
pub fn pause_hint(reason: &str) -> String {
    let key = match reason {
        "gameNotRunning" => "game_not_running",
        "isolated" => "isolated",
        _ => "disabled",
    };
    i18n::display(&format!("view.tools.chatbox.composer.{key}"))
}

/// `HeartRateStatus` as it crosses the event boundary.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Heart {
    pub enabled: bool,
    pub phase: String,
    pub device_name: Option<String>,
    pub bpm: Option<u16>,
    pub problem: Option<String>,
    pub send_parameters: bool,
}

impl Heart {
    /// The reading to show large, only while connected.
    pub fn reading(&self) -> Option<u16> {
        self.bpm.filter(|bpm| self.phase == "connected" && *bpm > 0)
    }

    pub fn text(&self) -> String {
        let device = self
            .device_name
            .clone()
            .unwrap_or_else(|| i18n::display("view.tools.chatbox.heart_rate.device"));
        let key = match self.phase.as_str() {
            "unavailable" => "unavailable",
            "waiting" => "waiting",
            "connected" if self.reading().is_some() => "connected",
            "connected" => "no_reading",
            _ => match self.problem.as_deref() {
                Some("incompatible") => "incompatible",
                Some("permissionDenied") => "permission_denied",
                _ => "off",
            },
        };
        i18n::display_with(
            &format!("view.tools.chatbox.heart_rate.{key}"),
            &[("device", &device)],
        )
    }
}

#[derive(Clone, Copy)]
pub enum Template {
    Literal(&'static str),
    /// A translated sentence with one value in it.
    Localized(&'static str, &'static str, &'static str),
}

pub struct Preset {
    pub id: &'static str,
    pub group: &'static str,
    template: Template,
    formats: fn(&mut ChatboxFormats),
}

impl Preset {
    pub fn template(&self) -> String {
        match self.template {
            Template::Literal(text) => text.to_owned(),
            Template::Localized(key, name, value) => i18n::display_with(
                &format!("view.tools.chatbox.presets.{key}"),
                &[(name, value)],
            ),
        }
    }

    /// `base` with what this preset changes.
    pub fn formats(&self, mut base: ChatboxFormats) -> ChatboxFormats {
        (self.formats)(&mut base);
        base
    }
}

fn keep(_: &mut ChatboxFormats) {}

macro_rules! preset {
    ($id:literal, $group:literal, $template:literal) => {
        preset!($id, $group, Template::Literal($template), keep)
    };
    ($id:literal, $group:literal, $template:literal, $formats:expr) => {
        preset!($id, $group, Template::Literal($template), $formats)
    };
    ($id:literal, $group:literal, $template:expr, $formats:expr) => {
        Preset { id: $id, group: $group, template: $template, formats: $formats }
    };
}

pub static PRESETS: &[Preset] = &[
    preset!("time", "time", "{time}"),
    preset!("time-watch", "time", "⌚ {time}"),
    preset!("time-brackets", "time", "【{time}】"),
    preset!("time-12h", "time", "{time}", |f| f.hour12 = true),
    preset!("music-note", "music", "♪ {track}\n{progress} {position} / {duration}"),
    preset!("music-label", "music", Template::Localized("now_playing", "track", "{track}"), keep),
    preset!("music-compact", "music", "♪ {title} - {artist}"),
    preset!("music-album", "music", "♪ {track}\n「{album}」"),
    preset!("music-quotes", "music", "「{title}」\n{progress}", |f| {
        f.progress = ChatboxProgressStyle::Blocks;
    }),
    preset!("stats-dot", "system", "CPU {cpu} · RAM {memory}"),
    preset!("stats-bar", "system", "CPU {cpu} | RAM {memory}", |f| {
        f.memory = ChatboxMemoryFormat::UsedOfTotal;
        f.memory_decimals = 1;
    }),
    preset!("stats-brackets", "system", "[CPU {cpu}] [RAM {memory}]", |f| f.cpu_decimals = 1),
    preset!("stats-gpu", "system", "GPU {gpu} · {gputemp}"),
    preset!("stats-vram", "system", "GPU {gpu} | VRAM {vram}", |f| {
        f.vram = ChatboxMemoryFormat::UsedOfTotal;
        f.vram_decimals = 1;
    }),
    preset!("stats-all", "system", "CPU {cpu} · GPU {gpu} · RAM {memory}"),
    preset!(
        "session-label",
        "session",
        Template::Localized("game_session", "duration", "{session}"),
        keep
    ),
    preset!("session-timer", "session", "⏱ {session}"),
    preset!("heart-rate", "heart_rate", "❤ {heartrate}"),
    preset!("heart-rate-bpm", "heart_rate", "❤ {heartrate} bpm"),
];

pub const SYMBOLS: [&str; 18] = [
    "♪", "♫", "⌚", "⏱", "❤", "✦", "★", "☆", "✿", "·", "|", "…", "【】", "「」", "『』", "《》",
    "( )", "[ ]",
];
