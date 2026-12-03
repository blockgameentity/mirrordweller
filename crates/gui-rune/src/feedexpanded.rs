//! `FeedExpandedRow`, ported from
//! `src/features/feed/components/FeedExpandedRow.tsx`.
//!
//! The row a feed entry expands into: the previous and current location, the
//! previous and current status, the previous and current avatar, or the bio
//! diff. `ExpandedRowShell` is the indent and the left rule every variant
//! shares.

use rune::tok::{space, type_};
use rune::{El, col, el, row, text};

use crate::state::State;
use crate::theme::Palette;

/// The four feed types that have an expanded row, and the data each one shows.
/// The web build reads these off the `FeedRow`; here they are the fields the
/// hosted records fill in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expanded {
    /// `row.type`, one of `GPS`, `Status`, `Avatar`, `Bio`.
    pub kind: String,
    /// The previous location, and the time spent there.
    pub previous_location: String,
    pub stayed_ms: i64,
    /// The location shown now, and its instance and group names.
    pub location: String,
    pub world_name: String,
    pub group_name: String,
    /// The previous status and its description, and the current pair.
    pub previous_status: String,
    pub previous_status_description: String,
    pub status: String,
    pub status_description: String,
    /// The avatar names, and whether an image is known for each.
    pub previous_avatar_name: String,
    pub current_avatar_name: String,
    pub previous_avatar_image: String,
    pub current_avatar_image: String,
    /// The bio before and after, for the `Bio` variant.
    pub previous_bio: String,
    pub bio: String,
}

impl Expanded {
    /// Whether this record has an expanded row at all; an unknown type draws
    /// nothing, as the component returns `null`.
    #[must_use]
    pub fn has_body(&self) -> bool {
        matches!(self.kind.as_str(), "GPS" | "Status" | "Avatar" | "Bio")
    }
}

/// The caption under a location or avatar: the label, plus whatever detail the
/// record carries after a middle dot, as the component builds `caption`.
#[must_use]
pub fn caption(label: &str, detail: &str) -> String {
    if detail.is_empty() {
        label.to_owned()
    } else {
        format!("{label} · {detail}")
    }
}

/// `resolveFeedLocationForDisplay`: the current location, or the previous one
/// when the current is empty.
#[must_use]
pub fn display_location(previous: &str, current: &str) -> String {
    if current.is_empty() {
        previous.to_owned()
    } else {
        current.to_owned()
    }
}

/// The shell: a two-pixel left rule, indented, with the row's body inside.
#[must_use]
pub fn shell(key: &str, p: &Palette, body: El) -> El {
    el()
        .key(key)
        .w_full()
        .padding(space::S3)
        .px(28.0)
        .border(2.0, p.theme.separator)
        .child(body)
}

/// One captioned block: the caption above the value, both stacked.
fn block(key: &str, p: &Palette, caption_text: &str, body: El) -> El {
    col()
        .key(key)
        .gap(space::S1)
        .child(
            text(caption_text.to_owned())
                .key(format!("{key}-caption"))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
        .child(body)
}

/// `GpsExpandedContent`: the previous place, an arrow, the current place.
fn gps(p: &Palette, value: &Expanded) -> El {
    let previous_caption = if value.stayed_ms > 0 {
        caption(
            "view.feed.label.previous_location",
            &format!(
                "view.feed.label.stayed={}",
                crate::statusbar::format_duration(value.stayed_ms)
            ),
        )
    } else {
        "view.feed.label.previous_location".to_owned()
    };
    let current = display_location(&value.previous_location, &value.location);
    let current_caption = caption(
        "view.feed.label.current_location",
        &[value.world_name.clone(), value.group_name.clone()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<String>>()
            .join(" "),
    );
    row()
        .key("feed-expanded-gps")
        .items_center()
        .gap(space::S3)
        .child(block(
            "feed-expanded-previous-location",
            p,
            &previous_caption,
            text(value.previous_location.clone())
                .font(type_::LABEL)
                .color(p.theme.text),
        ))
        .child(
            text(">".to_owned())
                .key("feed-expanded-arrow")
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
        .child(block(
            "feed-expanded-current-location",
            p,
            &current_caption,
            text(current).font(type_::LABEL).color(p.theme.text),
        ))
}

/// `StatusExpandedContent`: the previous description struck through, then the
/// current one.
fn status(p: &Palette, value: &Expanded) -> El {
    row()
        .key("feed-expanded-status")
        .items_center()
        .gap(space::S2)
        .child(
            row()
                .gap(space::S1)
                .items_center()
                .child(
                    text(value.previous_status.clone())
                        .key("feed-expanded-previous-status")
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(
                    text(value.previous_status_description.clone())
                        .key("feed-expanded-previous-status-description")
                        .font(type_::LABEL)
                        .color(p.theme.text_secondary),
                ),
        )
        .child(
            text(">".to_owned())
                .key("feed-expanded-arrow")
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
        .child(
            row()
                .gap(space::S1)
                .items_center()
                .child(
                    text(value.status.clone())
                        .key("feed-expanded-status-badge")
                        .font(type_::MONO_CAPTION)
                        .color(p.accent),
                )
                .child(
                    text(value.status_description.clone())
                        .key("feed-expanded-status-description")
                        .font(type_::LABEL)
                        .color(p.accent),
                ),
        )
}

/// One avatar column, drawn only when an image is known for it.
fn avatar_column(p: &Palette, key: &str, name: &str, has_image: bool, label: &str) -> Option<El> {
    if !has_image {
        return None;
    }
    Some(block(
        key,
        p,
        label,
        col()
            .gap(space::S1)
            .child(
                el()
                    .key(format!("{key}-image"))
                    .size(160.0, 120.0)
                    .fill(p.theme.control_off),
            )
            .child(
                text(name.to_owned())
                    .key(format!("{key}-name"))
                    .font(type_::LABEL)
                    .color(p.theme.text),
            ),
    ))
}

/// `AvatarExpandedContent`: the previous avatar, an arrow, the current one.
fn avatars(p: &Palette, value: &Expanded) -> El {
    let mut body = row().key("feed-expanded-avatar").items_center().gap(space::S3);
    if let Some(column) = avatar_column(
        p,
        "feed-expanded-previous-avatar",
        &value.previous_avatar_name,
        !value.previous_avatar_image.is_empty(),
        "view.feed.label.previous_avatar",
    ) {
        body = body.child(column);
    }
    body = body.child(
        text(">".to_owned())
            .key("feed-expanded-arrow")
            .font(type_::MONO_CAPTION)
            .color(p.theme.text_secondary),
    );
    if let Some(column) = avatar_column(
        p,
        "feed-expanded-current-avatar",
        &value.current_avatar_name,
        !value.current_avatar_image.is_empty(),
        "dialog.avatar.actions.current_avatar",
    ) {
        body = body.child(column);
    }
    body
}

/// `BioExpandedContent`: the bio diff, word by word.
pub fn bio_diff(value: &Expanded) -> String {
    crate::feeddifference::format_difference_html(&value.previous_bio, &value.bio)
}

/// `FeedExpandedRow`: the shell plus the variant the record's type picks.
#[must_use]
pub fn expanded_row(p: &Palette, value: &Expanded) -> Option<El> {
    if !value.has_body() {
        return None;
    }
    let body = match value.kind.as_str() {
        "GPS" => gps(p, value),
        "Status" => status(p, value),
        "Avatar" => avatars(p, value),
        // The bio is drawn as the diff HTML the web build puts in a `pre`.
        _ => col().key("feed-expanded-bio").gap(space::S1).child(
            text(bio_diff(value))
                .key("feed-expanded-bio-text")
                .font(type_::LABEL)
                .color(p.theme.text),
        ),
    };
    Some(shell("feed-expanded", p, body))
}

/// The expanded row for the entry the user opened, from the feed's state.
#[must_use]
pub fn for_state(s: &State, p: &Palette) -> Option<El> {
    s.feed_expanded.as_ref().and_then(|value| expanded_row(p, value))
}

#[cfg(test)]
#[path = "feedexpanded_tests.rs"]
mod tests;
