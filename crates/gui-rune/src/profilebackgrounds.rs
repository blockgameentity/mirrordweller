//! `src/shared/constants/profileBackgrounds.ts`: VRChat's own profile
//! background decorations and the asset each one names.

/// `profileBackgroundAssetUrl`: the CDN directory every file lives in.
pub const PROFILE_BACKGROUND_ASSET_URL: &str =
    "https://assets.vrchat.com/www/profile_decorations/profile_backgrounds/";

/// `profileBackgroundFileList`: the decoration key and its file, in the
/// source's order.
pub const PROFILE_BACKGROUND_FILES: &[(&str, &str)] = &[
    ("grid", "BG_Grid.png"),
    ("filigree", "BG_Cascade.png"),
    ("bit-mountain", "BG_GRID_BITS.png"),
    ("approach", "BG_Approach.png"),
    ("planet-fall", "BG_PlanetFall.png"),
    ("jungle", "BG_Jungle.png"),
    ("light-streams", "BG_LightStream.png"),
    ("koi", "Koi_Layer.png"),
    ("moonlight", "BG_Cloud.png"),
    ("machine", "TechWallLayer.png"),
    ("topology", "TOPOLOGY.png"),
    ("circuit", "BG_Circuit.png"),
    ("kawaii-cupcakes", "BG_Kawaii_cupcakes.png"),
    ("bokeh", "BG_Bokeh.png"),
    ("hologram", "BG_Shatter.png"),
    ("flow", "BG_Flow_Horizontal.png"),
    ("jelly", "BG_Jelly.png"),
    ("cheese", "BG_Cheese.png"),
    ("alchemy", "BG_Alchemy.png"),
    ("sunset-mountain", "BG_MountainSun.png"),
    ("magic-rocks", "BG_MagicRocks.png"),
    ("city-stillness", "BG_FutureCityStillness.png"),
    ("music", "BG_Music.png"),
    ("wolf-running", "BG_WolfRunning.png"),
    ("dragon-smoke", "BG_DragonSmoke.png"),
    ("night-rain", "BG_NightRain.png"),
    ("butterfly-zero", "BG_ButterFlyZERO.png"),
    ("i-am-speed", "void.png"),
    ("ronin", "BG_Ronin.png"),
    ("abduction", "BG_Abduction.png"),
    ("cat-dream", "BG_CatDream.png"),
    ("virtual-waves", "BG_VirtualWaves.png"),
    ("bolt-and-snail", "BG_BoltNSnail.png"),
    ("escape", "BG_Escape.png"),
];

/// The full asset URL for a decoration, if the list has it.
#[must_use]
pub fn background_url(key: &str) -> Option<String> {
    PROFILE_BACKGROUND_FILES
        .iter()
        .find(|(candidate, _)| *candidate == key)
        .map(|(_, file)| format!("{PROFILE_BACKGROUND_ASSET_URL}{file}"))
}

/// Every decoration key, in the list's order.
#[must_use]
pub fn background_keys() -> Vec<&'static str> {
    PROFILE_BACKGROUND_FILES.iter().map(|(key, _)| *key).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_decoration_resolves_to_its_cdn_url() {
        assert_eq!(
            background_url("grid").as_deref(),
            Some(
                "https://assets.vrchat.com/www/profile_decorations/profile_backgrounds/BG_Grid.png"
            )
        );
        assert_eq!(
            background_url("bit-mountain").as_deref(),
            Some(
                "https://assets.vrchat.com/www/profile_decorations/profile_backgrounds/BG_GRID_BITS.png"
            )
        );
        assert_eq!(background_url("no-such-decoration"), None);
        assert_eq!(background_keys().len(), PROFILE_BACKGROUND_FILES.len());
        assert!(PROFILE_BACKGROUND_FILES
            .iter()
            .all(|(_, file)| file.ends_with(".png")));
    }
}

