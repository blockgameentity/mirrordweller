//! The links in a bio, each as a button named after its service.

use rune::{El, row};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// Domains and the names people know them by.
const SERVICES: &[(&str, &str)] = &[
    ("instagram.com", "Instagram"),
    ("discord.gg", "Discord"),
    ("discord.com", "Discord"),
    ("twitter.com", "X (Twitter)"),
    ("x.com", "X (Twitter)"),
    ("youtube.com", "YouTube"),
    ("youtu.be", "YouTube"),
    ("twitch.tv", "Twitch"),
    ("tiktok.com", "TikTok"),
    ("bsky.app", "Bluesky"),
    ("github.com", "GitHub"),
    ("patreon.com", "Patreon"),
    ("ko-fi.com", "Ko-fi"),
    ("booth.pm", "BOOTH"),
    ("pixiv.net", "pixiv"),
    ("soundcloud.com", "SoundCloud"),
    ("spotify.com", "Spotify"),
    ("steamcommunity.com", "Steam"),
    ("reddit.com", "Reddit"),
    ("facebook.com", "Facebook"),
    ("t.me", "Telegram"),
    ("vrchat.com", "VRChat"),
    ("linktr.ee", "Linktree"),
    ("carrd.co", "Carrd"),
];

/// The service of an address, or its host when it is none we know.
pub(super) fn service(url: &str) -> String {
    let rest = url.trim().split_once("://").map_or(url.trim(), |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default().to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let known = SERVICES.iter().find(|(domain, _)| {
        host == *domain || host.strip_suffix(domain).is_some_and(|sub| sub.ends_with('.'))
    });
    known.map_or_else(|| host.to_owned(), |(_, name)| (*name).to_owned())
}

/// A press opens the link; a right press copies it.
pub(super) fn buttons(k: &Kit, links: &[&str]) -> El {
    row().key("bio-links").w_full().px(12.0).gap(6.0).flex_wrap().children(
        links.iter().enumerate().map(|(index, link)| {
            let (open, copied) = ((*link).to_owned(), (*link).to_owned());
            Button::new(service(link))
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .icon(&icons::EXTERNAL_LINK)
                .on_press_tx(move |s: &mut State, tx| super::actions::open_link(s, tx, &open))
                .build(k)
                .key(format!("bio-link-{index}"))
                .help(format!("{link}\n{}", i18n::t("ui.profile.copy_hint", "Right-click to copy")))
                .on_secondary_press(move |s: &mut State, _press, tx| {
                    super::actions::copy(s, tx, &copied);
                })
        }),
    )
}
