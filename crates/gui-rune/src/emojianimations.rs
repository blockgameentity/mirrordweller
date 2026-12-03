//! `src/shared/constants/emoji.ts`: the animation styles an emoji can play and
//! the preview GIF each one shows in the picker.

/// `emojiAnimationStyleList`: style name and preview file.
pub const EMOJI_ANIMATION_STYLES: &[(&str, &str)] = &[
    ("Aura", "Preview_B2-Aura.gif"),
    ("Bats", "Preview_B2-Fall_Bats.gif"),
    ("Bees", "Preview_B2-Bees.gif"),
    ("Bounce", "Preview_B2-Bounce.gif"),
    ("Cloud", "Preview_B2-Cloud.gif"),
    ("Confetti", "Preview_B2-Winter_Confetti.gif"),
    ("Crying", "Preview_B2-Crying.gif"),
    ("Dislike", "Preview_B2-Dislike.gif"),
    ("Fire", "Preview_B2-Fire.gif"),
    ("Idea", "Preview_B2-Idea.gif"),
    ("Lasers", "Preview_B2-Lasers.gif"),
    ("Like", "Preview_B2-Like.gif"),
    ("Magnet", "Preview_B2-Magnet.gif"),
    ("Mistletoe", "Preview_B2-Winter_Mistletoe.gif"),
    ("Money", "Preview_B2-Money.gif"),
    ("Noise", "Preview_B2-Noise.gif"),
    ("Orbit", "Preview_B2-Orbit.gif"),
    ("Pizza", "Preview_B2-Pizza.gif"),
    ("Rain", "Preview_B2-Rain.gif"),
    ("Rotate", "Preview_B2-Rotate.gif"),
    ("Shake", "Preview_B2-Shake.gif"),
    ("Snow", "Preview_B2-Spin.gif"),
    ("Snowball", "Preview_B2-Winter_Snowball.gif"),
    ("Spin", "Preview_B2-Spin.gif"),
    ("Splash", "Preview_B2-SummerSplash.gif"),
    ("Stop", "Preview_B2-Stop.gif"),
    ("ZZZ", "Preview_B2-ZZZ.gif"),
];

/// The preview file for a style, if the list has it.
#[must_use]
pub fn preview_file(style: &str) -> Option<&'static str> {
    EMOJI_ANIMATION_STYLES
        .iter()
        .find(|(candidate, _)| *candidate == style)
        .map(|(_, file)| *file)
}

/// Every style name, in the list's order.
#[must_use]
pub fn styles() -> Vec<&'static str> {
    EMOJI_ANIMATION_STYLES.iter().map(|(name, _)| *name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_styles_are_listed_and_each_maps_to_a_gif() {
        assert!(EMOJI_ANIMATION_STYLES.len() > 20);
        for (name, file) in EMOJI_ANIMATION_STYLES {
            assert_eq!(preview_file(name), Some(*file), "{name}");
            assert!(file.ends_with(".gif"), "{file}");
        }
        assert_eq!(preview_file("NoSuchStyle"), None);
        assert_eq!(styles().len(), EMOJI_ANIMATION_STYLES.len());
    }
}

