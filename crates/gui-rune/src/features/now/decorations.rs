//! VRC+ cosmetics on friends by place: the frame round a picture and the theme
//! behind a name, with the moments that light the theme up.

use std::collections::HashMap;
use std::time::Duration;

use rune::{Color, El, SurfaceFit, el};
use rune_kit::Kit;
use serde_json::Value;

use crate::state::State;
use crate::store::Friend;
use crate::ui;

/// How long somebody who just came online stands out.
const RECENT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Default)]
pub struct Decorations {
    /// Template id to the inventory item; `Null` while asked for or unavailable.
    pub templates: HashMap<String, Value>,
    /// Friends who just came online, with the count of that arrival.
    pub recent: HashMap<String, u64>,
    /// Pictures made in memory, by URL: the offline demo has nothing to fetch.
    pub local: HashMap<String, rune::Pixels>,
    arrivals: u64,
}

impl Decorations {
    /// Marks somebody as just arrived; the answer names this arrival.
    fn arrive(&mut self, id: String) -> u64 {
        self.arrivals += 1;
        self.recent.insert(id, self.arrivals);
        self.arrivals
    }

    /// The timer of an older arrival must not cut a newer one short.
    fn expire(&mut self, id: &str, arrival: u64) -> bool {
        if self.recent.get(id) == Some(&arrival) {
            self.recent.remove(id);
            return true;
        }
        false
    }
}

/// What the current view is set to show.
fn shown(s: &State) -> (bool, bool) {
    let prefs = &s.features.now.prefs;
    let [frame, plate] = if prefs.worlds_view { prefs.worlds_cosmetics } else { prefs.people_cosmetics };
    (frame, plate)
}

fn worn<'a>(friend: &'a Friend, slot: &str) -> Option<&'a str> {
    friend.extra.get(slot).and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty())
}

/// Asks for the templates the friends on screen wear.
pub fn want(s: &mut State) {
    let (frame, plate) = shown(s);
    want_for(s, frame, plate);
}

/// The same, for a page with its own switches for frames and nameplates.
pub fn want_for(s: &mut State, frame: bool, plate: bool) {
    let cache = &s.features.now.decorations.templates;
    let mut wanted: Vec<String> = s
        .store
        .roster
        .friends
        .values()
        .flat_map(|friend| {
            [("iconFrame", frame), ("nameplateEffect", plate)]
                .into_iter()
                .filter(|(_, shown)| *shown)
                .filter_map(|(slot, _)| worn(friend, slot))
        })
        .filter(|id| !cache.contains_key(*id))
        .map(str::to_owned)
        .collect();
    wanted.sort();
    wanted.dedup();
    for id in wanted {
        s.features.now.decorations.templates.insert(id.clone(), Value::Null);
        let template = id.clone();
        s.backend.call(
            "app__vrchat_media_inventory_template_get",
            move |host| async move {
                let response = host.vrchat_remote().inventory_template(template).await;
                let response = response.map_err(|error| error.to_string())?;
                if response.status >= 400 {
                    return Err(format!("VRChat answered {}", response.status));
                }
                serde_json::from_str::<Value>(&response.data).map_err(|error| error.to_string())
            },
            move |s, result, _| match result {
                Ok(item) => {
                    s.features.now.decorations.templates.insert(id, item);
                }
                // Cosmetic only: the friend is drawn without it.
                Err(error) => tracing::warn!(%error, "no profile decoration"),
            },
        );
    }
}

/// Friends who came online in this batch of feed entries.
pub fn feed(s: &mut State, payload: &Value) {
    let entries = payload.get("upserts").and_then(Value::as_array).into_iter().flatten();
    let online: Vec<String> = entries
        .filter_map(|upsert| upsert.get("entry"))
        .filter(|entry| entry.get("type").and_then(Value::as_str) == Some("Online"))
        .filter_map(|entry| entry.get("userId").and_then(Value::as_str).map(str::to_owned))
        .collect();
    for id in online {
        let arrival = s.features.now.decorations.arrive(id.clone());
        s.backend.call_if(
            "now_recently_online",
            move |_host| async move {
                tokio::time::sleep(RECENT).await;
                Ok::<_, String>(())
            },
            move |s, _, _| s.features.now.decorations.expire(&id, arrival),
        );
    }
}

fn item<'a>(s: &'a State, friend: &Friend, slot: &str) -> Option<&'a Value> {
    let item = s.features.now.decorations.templates.get(worn(friend, slot)?)?;
    (!item.is_null()).then_some(item)
}

/// A picture by URL, from memory if it was made there.
pub fn picture(s: &State, url: &str, size: f32) -> Option<rune::Pixels> {
    let local = s.features.now.decorations.local.get(url).cloned();
    local.or_else(|| s.ui.images.get(&s.backend, url, size))
}

/// The still picture of a decoration.
fn art(s: &State, item: &Value, size: f32) -> Option<rune::Pixels> {
    let assets = item.pointer("/metadata/assets")?.as_array()?;
    let url = ["base", "mainAnimation"].iter().find_map(|kind| {
        let asset = assets.iter().find(|a| a.get("type").and_then(Value::as_str) == Some(kind))?;
        asset.get("url").and_then(Value::as_str).filter(|url| !url.is_empty())
    })?;
    picture(s, url, size)
}

/// The friend's picture and status dot, inside their frame if they wear one.
pub fn avatar(s: &State, k: &Kit, friend: &Friend, size: f32) -> El {
    let base = ui::avatar(s, k, friend, size);
    let Some(frame) = shown(s).0.then(|| frame(s, friend, size)).flatten() else { return base };
    let dot = (size * 0.3).clamp(8.0, 14.0);
    // The dot again, so the frame does not cover it.
    let fill = ui::status_color(&friend.status);
    el().size(size, size).child(base).child(frame).child(
        el().pin(None, None, Some(-1.0), Some(-1.0))
            .size(dot, dot)
            .radius(dot / 2.0)
            .fill(fill)
            .border(2.0, k.c.page),
    )
}

/// The frame they wear, laid over a picture `size` points across.
pub fn frame(s: &State, friend: &Friend, size: f32) -> Option<El> {
    let grown = size * 1.375;
    let pixels = art(s, item(s, friend, "iconFrame")?, grown)?;
    let inset = -(size * 0.1875);
    Some(el().pin(Some(inset), Some(inset), None, None).size(grown, grown).pixels_fit(&pixels, SurfaceFit::Fit))
}

fn colour(item: &Value, key: &str) -> Option<Color> {
    let value = item.get("metadata")?.get(key)?.as_str()?;
    let digits = crate::trust::normalize_custom_theme_color(value)?;
    let number = u32::from_str_radix(digits.trim_start_matches('#'), 16).ok()?;
    let part = |shift: u32| ((number >> shift) & 0xff) as f32 / 255.0;
    Some(Color { r: part(16), g: part(8), b: part(0), a: 1.0 })
}

/// The theme behind the right of a row. It goes first among the row's children.
pub fn nameplate(s: &State, friend: &Friend, active: bool, radius: f32) -> Option<El> {
    shown(s).1.then(|| plate(s, friend, active, radius)).flatten()
}

/// [`nameplate`] whatever this page's switch says.
pub fn plate(s: &State, friend: &Friend, active: bool, radius: f32) -> Option<El> {
    plate_tinted(s, friend, active, radius, None)
}

/// [`plate`] feathered into `surface` on its left seam so long status and
/// location text stays readable across bright nameplate artwork.
pub fn plate_on(s: &State, friend: &Friend, active: bool, radius: f32, surface: Color) -> Option<El> {
    plate_tinted(s, friend, active, radius, Some(surface))
}

fn plate_tinted(
    s: &State,
    friend: &Friend,
    active: bool,
    radius: f32,
    surface: Option<Color>,
) -> Option<El> {
    let item = item(s, friend, "nameplateEffect")?;
    let active = active || s.features.now.decorations.recent.contains_key(&friend.id);
    let strength = if active { 0.9 } else { 0.42 };
    let mut visual = el().w_full().h_full().radius(radius).opacity(strength);
    if let (Some(start), Some(end)) = (colour(item, "gradientStart"), colour(item, "gradientEnd")) {
        // Fades out to the left, under the name.
        let stops = [(0.0, start.alpha(0.0)), (0.55, start.alpha(0.20)), (1.0, end.alpha(0.32))];
        visual = visual.linear_gradient(90.0, stops);
    }
    let pixels = art(s, item, 200.0);
    if let Some(ref pixels) = pixels {
        visual = visual.child(
            el().w_full().h_full().radius(radius).opacity(0.55).pixels_fit(pixels, SurfaceFit::Fill),
        );
    }
    let mut layer = el()
        .pin(None, Some(0.0), Some(0.0), Some(0.0))
        .w_frac(0.66)
        .radius(radius)
        .clip_rounded(radius)
        .child(visual);
    if let Some(bg) = surface.filter(|_| pixels.is_some()) {
        // Feather the left edge of bitmap nameplates into the dock background so
        // there is no abrupt vertical box behind status/world text, and lightly
        // calm the right edge where stay timers and privacy tags sit.
        let fade = [
            (0.0, bg.alpha(0.96)),
            (0.26, bg.alpha(0.45)),
            (0.62, bg.alpha(0.10)),
            (1.0, bg.alpha(0.22)),
        ];
        layer = layer.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).linear_gradient(90.0, fade),
        );
    }
    Some(layer)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn coming_online_marks_for_three_seconds_and_a_return_starts_over() {
        let mut s = State::default();
        let came = |kind: &str| json!({ "upserts": [{ "entry": { "type": kind, "userId": "usr_a" } }] });
        feed(&mut s, &came("Offline"));
        assert!(s.features.now.decorations.recent.is_empty());
        feed(&mut s, &came("Online"));
        let first = s.features.now.decorations.recent["usr_a"];
        feed(&mut s, &came("Online"));
        let second = s.features.now.decorations.recent["usr_a"];
        assert_eq!(s.backend.calls(), ["now_recently_online", "now_recently_online"]);
        s.features.now.decorations.expire("usr_a", first);
        assert!(s.features.now.decorations.recent.contains_key("usr_a"));
        s.features.now.decorations.expire("usr_a", second);
        assert!(s.features.now.decorations.recent.is_empty());
        assert_eq!(RECENT, Duration::from_secs(3));
    }
}
