use super::*;

/// `sanitizeGalleryGridDensity`.
#[must_use]
pub fn sanitize_density(value: Option<&str>) -> Density {
    match value.map(str::trim) {
        Some("standard") => Density::Standard,
        Some("compact") => Density::Compact,
        Some("dense") => Density::Dense,
        _ => DEFAULT_DENSITY,
    }
}

/// `EmojiAnimationStyleName` values, in the order the registry declares them.
pub static EMOJI_STYLES: &[&str] = &["Stop", "Loop", "PingPong", "Reverse"];

/// `resolveEmojiStyleName`: case-insensitive, falling back to `Stop`.
#[must_use]
pub fn resolve_emoji_style(raw: &str) -> &'static str {
    let normalized = raw.trim().to_lowercase();
    EMOJI_STYLES
        .iter()
        .find(|style| style.to_lowercase() == normalized)
        .copied()
        .unwrap_or("Stop")
}

/// `emojiAnimationStyleValues`: the id each style sends.
#[must_use]
pub fn emoji_style_value(style: &str) -> &'static str {
    match style {
        "Loop" => "loop",
        "PingPong" => "pingpong",
        "Reverse" => "reverse",
        _ => "stop",
    }
}

/// `EmojiUploadSettings`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiSettings {
    pub is_animated: bool,
    pub animation_style: String,
    pub fps: u32,
    pub frames: u32,
    pub loop_ping_pong: bool,
}

impl Default for EmojiSettings {
    fn default() -> Self {
        Self {
            is_animated: false,
            animation_style: "Stop".to_owned(),
            fps: 15,
            frames: 4,
            loop_ping_pong: false,
        }
    }
}

/// `buildEmojiUploadParams`: a JSON object the upload command accepts.
#[must_use]
pub fn build_emoji_upload_params(settings: &EmojiSettings) -> Value {
    let style = resolve_emoji_style(&settings.animation_style);
    let mut object = Map::new();
    object.insert(
        "tag".into(),
        json!(if settings.is_animated { "emojianimated" } else { "emoji" }),
    );
    object.insert("animationStyle".into(), json!(emoji_style_value(style)));
    object.insert("maskTag".into(), json!("square"));
    if settings.is_animated {
        // `frames || 4` and `fps || 15`: a zero counts as unset.
        let frames = if settings.frames == 0 { 4 } else { settings.frames };
        let fps = if settings.fps == 0 { 15 } else { settings.fps };
        object.insert("frames".into(), json!(frames.clamp(2, 64)));
        object.insert("framesOverTime".into(), json!(fps.clamp(1, 64)));
        if settings.loop_ping_pong {
            object.insert("loopStyle".into(), json!("pingpong"));
        }
    }
    Value::Object(object)
}

/// `parseEmojiUploadSettings`: reads the style/frames/fps/loopStyle out of the
/// file name.
#[must_use]
pub fn parse_emoji_settings(file_name: &str, current: Option<&EmojiSettings>) -> EmojiSettings {
    let mut next = current.cloned().unwrap_or_default();
    let stem = match file_name.rfind('.') {
        Some(index) if index > 0 => &file_name[..index],
        _ => file_name,
    };
    for value in stem.split('_') {
        if let Some(rest) = value.strip_suffix("animationStyle") {
            // `value.replace('animationStyle', '')` strips the token, leaving the
            // style name in front of it.
            next.is_animated = false;
            next.animation_style = resolve_emoji_style(rest).to_owned();
        } else if let Some(rest) = value.strip_suffix("frames") {
            if let Ok(frames) = rest.parse::<i64>() {
                next.is_animated = true;
                // `frames || 4`: a parsed zero falls back to the default.
                let frames = if frames == 0 { 4 } else { frames };
                next.frames = frames.clamp(2, 64) as u32;
            }
        } else if let Some(rest) = value.strip_suffix("fps") {
            if let Ok(fps) = rest.parse::<i64>() {
                // `fps || 15`: a parsed zero falls back to the default.
                let fps = if fps == 0 { 15 } else { fps };
                next.fps = fps.clamp(1, 64) as u32;
            }
        } else if let Some(rest) = value.strip_suffix("loopStyle") {
            next.loop_ping_pong = rest.to_lowercase() == "pingpong";
        }
    }
    next
}

/// `padDatePart`.
pub(super) fn pad_date_part(value: u32) -> String {
    format!("{value:02}")
}

/// `screenshotDayKey`: `YYYY-MM-DD` in UTC, or empty for a zero/absurd time.
#[must_use]
pub fn screenshot_day_key(time_ms: i64) -> String {
    if time_ms == 0 {
        return String::new();
    }
    let Some(date) = chrono::DateTime::from_timestamp_millis(time_ms) else {
        return String::new();
    };
    use chrono::Datelike as _;
    format!(
        "{}-{}-{}",
        date.year(),
        pad_date_part(date.month()),
        pad_date_part(date.day())
    )
}

/// `ScreenshotTimelineMark`.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub month_key: String,
    pub year: String,
    pub month_start_ms: i64,
    pub top: f32,
}

/// A timeline row: its offset and its section key.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineRow {
    pub top: f32,
    pub section_key: Option<String>,
}

/// `buildScreenshotTimelineMarks`.
#[must_use]
pub fn timeline_marks(rows: &[TimelineRow]) -> Vec<Mark> {
    let mut marks: Vec<Mark> = Vec::new();
    for row in rows {
        let Some(key) = row.section_key.as_deref() else {
            continue;
        };
        let month_key: String = key.chars().take(7).collect();
        if month_key.is_empty() || marks.last().is_some_and(|mark| mark.month_key == month_key) {
            continue;
        }
        let mut parts = month_key.split('-');
        let year: i64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let month: u32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(1);
        let month_start_ms = chrono::DateTime::from_timestamp(
            // Days from the civil date, so February and leap years are right.
            days_from_civil(year, i64::from(month.clamp(1, 12)), 1) * 86_400,
            0,
        )
        .map_or(0, |date| date.timestamp_millis());
        marks.push(Mark {
            month_key,
            year: year.to_string(),
            month_start_ms,
            top: row.top,
        });
    }
    marks
}

pub(super) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `findTimelineMarkAt`: the last mark at or above the scroll offset.
#[must_use]
pub fn mark_at(marks: &[Mark], scroll_top: f32) -> Option<&Mark> {
    let mut current = marks.first();
    for mark in marks {
        if mark.top > scroll_top + 1.0 {
            break;
        }
        current = Some(mark);
    }
    current
}

/// `findCurrentSection`: the last row with a section at or above the offset.
#[must_use]
pub fn current_section(rows: &[TimelineRow], scroll_top: f32) -> Option<&TimelineRow> {
    let mut current = None;
    for row in rows {
        if row.top > scroll_top + 1.0 {
            break;
        }
        if row.section_key.is_some() {
            current = Some(row);
        }
    }
    current
}

#[cfg(test)]
#[path = "inventory_tests.rs"]
mod tests;
