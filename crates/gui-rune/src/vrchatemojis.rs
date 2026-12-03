//! VRChat's default emoji set, ported 1:1 from
//! `src/shared/constants/vrchatDefaultEmojis.ts`.
//!
//! Each entry is the emoji's display name and the preview file VRChat serves
//! from its own CDN, which is what the picker shows before a user emoji loads.

/// `defaultEmojiCatalog`: name and preview file, in the source's order.
pub const DEFAULT_EMOJI_CATALOG: &[(&str, &str)] = &[
    ("Angry", "Angry.webp"),
    ("Blushing", "Blush.webp"),
    ("Crying", "Crying.webp"),
    ("Frown", "Frown.webp"),
    ("Hand Wave", "Handwave.webp"),
    ("Hang Ten", "Summer_Hangten.webp"),
    ("In Love", "Inlove.webp"),
    ("Jack O Lantern", "Fall_Jackolantern.webp"),
    ("Kiss", "Kiss.webp"),
    ("Laugh", "Laugh.webp"),
    ("Skull", "Fall_Skull.webp"),
    ("Smile", "Smile.webp"),
    ("Spooky Ghost", "Fall_Ghost.webp"),
    ("Stoic", "Stoic.webp"),
    ("Sunglasses", "Sunglasses.webp"),
    ("Thinking", "Thinking.webp"),
    ("Thumbs Down", "Dislike.webp"),
    ("Thumbs Up", "Like.webp"),
    ("Tongue Out", "Tongue.webp"),
    ("Wow", "Wow.webp"),
    ("Arrow Point", "Accessibility_Arrow.webp"),
    ("Hourglass", "Accessibility_Hourglass.webp"),
    ("Keyboard", "Accessibility_Keyboard.webp"),
    ("No Mic", "Accessibility_Muted.webp"),
    ("Portal", "Accessibility_Portal.webp"),
    ("Shush", "Accessibility_Shush.webp"),
    ("Bats", "Fall_Bat.webp"),
    ("Cloud", "Cloud.webp"),
    ("Fire", "Fire.webp"),
    ("Snow Fall", "Winter_Snowflake.webp"),
    ("Splash", "Summer_Splash.webp"),
    ("Web", "Fall_Web.webp"),
    ("Beer", "Beer.webp"),
    ("Candy", "Fall_Candy.webp"),
    ("Candy Cane", "Winter_Candycane.webp"),
    ("Candy Corn", "Fall_CandyCorn.webp"),
    ("Champagne", "Winter_Champagneclink.webp"),
    ("Drink", "Summer_Coconut_Drink.webp"),
    ("Gingerbread", "Winter_Gingerbreadman.webp"),
    ("Ice Cream", "Summer_Icecream.webp"),
    ("Pineapple", "Summer_Pineapple.webp"),
    ("Pizza", "Pizza.webp"),
    ("Tomato", "Tomato.webp"),
    ("Beachball", "Summer_Beachball.webp"),
    ("Coal", "Winter_Coal.webp"),
    ("Confetti", "Winter_ConfettiPopper.webp"),
    ("Gift", "Gift.webp"),
    ("Gifts", "Winter_Gifts.webp"),
    ("Life Ring", "Lifering.webp"),
    ("Mistletoe", "Winter_Mistletoe.webp"),
    ("Money", "Money.webp"),
    ("Neon Shades", "Summer_Neonshades.webp"),
    ("Sun Lotion", "Summer_Sunlotion.webp"),
    ("Boo", "Fall_BOO.webp"),
    ("Broken Heart", "Brokenheart.webp"),
    ("Exclamation", "Exclaim.webp"),
    ("Go", "Go.webp"),
    ("Heart", "Love.webp"),
    ("Music Note", "Music.webp"),
    ("Question", "Question.webp"),
    ("Stop", "Stop.webp"),
    ("Zzz", "ZZZZ.webp"),
];

/// The catalog as `{name, file}` pairs, for a caller that wants ownership.
#[must_use]
pub fn catalog() -> Vec<(&'static str, &'static str)> {
    DEFAULT_EMOJI_CATALOG.to_vec()
}

/// The preview file an emoji name maps to, if the set has it.
#[must_use]
pub fn preview_file(name: &str) -> Option<&'static str> {
    DEFAULT_EMOJI_CATALOG
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, file)| *file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_is_non_empty_and_looked_up_by_name() {
        assert!(DEFAULT_EMOJI_CATALOG.len() > 40);
        assert_eq!(preview_file("Angry"), Some("Angry.webp"));
        assert_eq!(preview_file("Blushing"), Some("Blush.webp"));
        assert_eq!(preview_file("NoSuchEmoji"), None);
        assert_eq!(catalog().len(), DEFAULT_EMOJI_CATALOG.len());
    }
}

