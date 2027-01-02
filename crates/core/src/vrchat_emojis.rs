//! VRChat's built-in emoji. VRChat names one by id only ("default_hand_wave"), so its picture
//! comes from the files of VRChat's wiki.

use crate::vrchat_endpoints::VRCHAT_WIKI_FILES_HOST;

/// Each emoji's name and picture file.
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
    ("Can't see", "Accessibility_Blind.webp"),
    ("Hourglass", "Accessibility_Hourglass.webp"),
    ("Keyboard", "Accessibility_Keyboard.webp"),
    ("No Headphones", "Accessibility_Deafened.webp"),
    ("No Mic", "Accessibility_Muted.webp"),
    ("Portal", "Accessibility_Portal.webp"),
    ("Shush", "Accessibility_Shush.webp"),
    ("Bats", "Fall_Bat.webp"),
    ("Cloud", "Cloud.webp"),
    ("Fire", "Fire.webp"),
    ("Snow Fall", "Winter_Snowflake.webp"),
    ("Snowball", "Snowball_-_emoji_animation_type.gif"),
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

/// `default_` plus the lowercased, underscored name.
#[must_use]
pub fn default_emoji_id(name: &str) -> String {
    format!("default_{}", name.replace(' ', "_").to_lowercase())
}

#[must_use]
pub fn is_default_emoji_id(value: &str) -> bool {
    value.trim().starts_with("default_")
}

#[must_use]
pub fn emoji_file_url(file: &str) -> String {
    format!("https://{VRCHAT_WIKI_FILES_HOST}/{file}")
}

/// The picture of a built-in emoji, or nothing for an id that is not known yet.
#[must_use]
pub fn default_emoji_image_url(emoji_id: &str) -> String {
    let key = emoji_id.trim();
    DEFAULT_EMOJI_CATALOG
        .iter()
        .find(|(name, _)| default_emoji_id(name) == key)
        .map_or_else(String::new, |(_, file)| emoji_file_url(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_built_in_emoji_has_a_picture_and_an_unknown_one_has_none() {
        assert_eq!(default_emoji_id("Hand Wave"), "default_hand_wave");
        assert_eq!(default_emoji_id("Can't see"), "default_can't_see");
        assert_eq!(
            default_emoji_image_url(" default_in_love "),
            "https://wiki-files.vrchat.com/Inlove.webp"
        );
        assert_eq!(
            default_emoji_image_url("default_confetti"),
            "https://wiki-files.vrchat.com/Winter_ConfettiPopper.webp"
        );
        assert_eq!(default_emoji_image_url("default_some_new_one"), "");
    }

    #[test]
    fn every_emoji_is_listed_once() {
        let ids: std::collections::BTreeSet<_> = DEFAULT_EMOJI_CATALOG
            .iter()
            .map(|(name, _)| default_emoji_id(name))
            .collect();
        assert_eq!(ids.len(), DEFAULT_EMOJI_CATALOG.len());
    }
}
