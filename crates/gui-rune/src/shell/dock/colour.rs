//! The colour of a friend's name: their trust rank, or a colour of their own.

use rune::Color;
use rune_kit::Kit;

use crate::shell::slice::Shell;
use crate::store::Friend;
use crate::ui::kit::rgb;

/// The rank `computeTrustLevel` gives these tags, and whether they moderate.
fn trust_user(friend: &Friend) -> serde_json::Value {
    let tags: Vec<&str> = friend
        .extra
        .get("tags")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect();
    let has = |tag: &str| tags.contains(&tag);
    let class = [
        ("system_trust_veteran", "veteran"),
        ("system_trust_trusted", "trusted"),
        ("system_trust_known", "known"),
        ("system_trust_basic", "basic"),
    ]
    .into_iter()
    .find(|(tag, _)| has(tag))
    .map_or("untrusted", |(_, class)| class);
    let developer = friend.extra.get("developerType").and_then(serde_json::Value::as_str);
    serde_json::json!({
        "trustClass": class,
        "$isModerator": has("admin_moderator") || developer.is_some_and(|d| !d.is_empty() && d != "none"),
        "$isTroll": has("system_troll"),
        "$isProbableTroll": has("system_probable_troll"),
    })
}

/// A hue of the user's own, stable for their id.
fn own(id: &str, dark: bool) -> Color {
    let hue = crate::colour::colour_from_user_id(id) as f32 / 65_536.0 * 360.0;
    let (saturation, light) = if dark { (0.8, 0.7) } else { (0.75, 0.38) };
    let chroma = (1.0 - (2.0_f32 * light - 1.0).abs()) * saturation;
    let side = chroma * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (hue / 60.0) as u32 {
        0 => (chroma, side, 0.0),
        1 => (side, chroma, 0.0),
        2 => (0.0, chroma, side),
        3 => (0.0, side, chroma),
        4 => (side, 0.0, chroma),
        _ => (chroma, 0.0, side),
    };
    let lift = light - chroma / 2.0;
    let byte = |v: f32| ((v + lift).clamp(0.0, 1.0) * 255.0) as u32;
    rgb((byte(r) << 16) | (byte(g) << 8) | byte(b))
}

#[must_use]
pub fn name(sh: &Shell, friend: &Friend, k: &Kit) -> Color {
    if sh.prefs.random_colours {
        return crate::ui::contrast::on_page(own(&friend.id, k.dark), k);
    }
    let colors = (!sh.prefs.trust_colors.is_null()).then_some(&sh.prefs.trust_colors);
    let chosen = crate::trust::trust_color_for(Some(&trust_user(friend)), colors);
    crate::ui::contrast::hex_on_page(&chosen, k).unwrap_or(k.c.text_base)
}

/// The text key of the friend's trust rank.
#[must_use]
pub(super) fn rank_key(friend: &Friend) -> Option<&'static str> {
    let key = crate::trust::resolve_trust_color_key(Some(&trust_user(friend)));
    crate::trust::trust_color(key).map(|rank| rank.label_key)
}
