//! `FeedDetailCell` and `FeedTypeIndicator`, ported from
//! `src/components/feed/FeedDetailCell.tsx` and `FeedTypeIndicator.tsx`.
//!
//! The detail cell picks its shape from the record's type: a location link, the
//! status change, the avatar line or the bio; the type indicator shows the
//! type's glyph in its own colour beside the label.

use crate::state::EntryRow;

/// `TYPE_ICONS`: the glyph and colour key each type draws with. The colour is a
/// theme token name, so the palette owns the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeIcon {
    pub glyph: &'static str,
    /// `text-sky-500`, `var(--status-online)`, `slate-400` or `muted`.
    pub color: TypeColor,
    /// `opacity-70`, which the three "edited" types carry.
    pub dimmed: bool,
}

/// The colour a type's glyph is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeColor {
    /// `text-sky-500`.
    Sky,
    /// `text-[var(--status-online)]`.
    Online,
    /// `text-slate-400`.
    Slate,
    /// `text-muted-foreground`.
    Muted,
}

/// `TYPE_ICONS`, keyed by the normalised type. An unknown type draws no glyph at
/// all, as the component renders `null` for the icon.
#[must_use]
pub fn type_icon(kind: &str) -> Option<TypeIcon> {
    Some(match kind.trim() {
        "GPS" => TypeIcon { glyph: "pin", color: TypeColor::Sky, dimmed: false },
        "Online" => TypeIcon { glyph: "in", color: TypeColor::Online, dimmed: false },
        "Offline" => TypeIcon { glyph: "out", color: TypeColor::Slate, dimmed: false },
        "Status" => TypeIcon { glyph: "pen", color: TypeColor::Muted, dimmed: true },
        "Avatar" => TypeIcon { glyph: "figure", color: TypeColor::Muted, dimmed: true },
        "Bio" => TypeIcon { glyph: "doc", color: TypeColor::Muted, dimmed: true },
        _ => return None,
    })
}

/// The shape `FeedDetailCell` renders for the record's type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    /// A location link — `GPS`, `Online` and `Offline`.
    Location(String),
    /// The `Status` pair, when the descriptions differ: the badge and the text.
    StatusChange { status: String, description: String },
    /// The `Status` pair, when they match: previous, an arrow, current.
    StatusPair { previous: String, status: String },
    /// The avatar line.
    Avatar(String),
    /// The bio, with the search page's symbol folding.
    Bio(String),
    /// Any other type draws nothing.
    Nothing,
}

/// `FeedDetailCell`: the detail for a record, from its type and the fields that
/// type reads.
#[must_use]
pub fn detail(row: &EntryRow, status_description: &str, previous_status_description: &str) -> Detail {
    match row.kind.trim() {
        // A location row shows the current location, or the previous one when
        // the current is empty.
        "GPS" | "Online" | "Offline" => {
            let location = if row.secondary.is_empty() {
                row.primary.clone()
            } else {
                row.secondary.clone()
            };
            Detail::Location(location)
        }
        "Status" => {
            if status_description == previous_status_description {
                Detail::StatusPair {
                    previous: previous_status_description.to_owned(),
                    status: status_description.to_owned(),
                }
            } else {
                Detail::StatusChange {
                    status: row.meta.clone(),
                    description: status_description.to_owned(),
                }
            }
        }
        "Avatar" => Detail::Avatar(row.secondary.clone()),
        "Bio" => Detail::Bio(crate::searchpage::replace_bio_symbols(&row.secondary)),
        _ => Detail::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: &str, primary: &str, secondary: &str) -> EntryRow {
        EntryRow {
            primary: primary.to_owned(),
            secondary: secondary.to_owned(),
            meta: "active".to_owned(),
            kind: kind.to_owned(),
        }
    }

    #[test]
    fn every_known_type_has_its_own_glyph() {
        let types = ["GPS", "Online", "Offline", "Status", "Avatar", "Bio"];
        let mut seen = Vec::new();
        for kind in types {
            let icon = type_icon(kind).expect("declared");
            assert!(!seen.contains(&icon.glyph), "{kind}");
            seen.push(icon.glyph);
        }
        // The edited types are dimmed; the presence types are not.
        assert!(type_icon("Status").expect("declared").dimmed);
        assert!(!type_icon("GPS").expect("declared").dimmed);
        // Unknown types draw no glyph at all.
        assert!(type_icon("notification").is_none());
        assert!(type_icon("").is_none());
        // Surrounding whitespace is trimmed before the lookup.
        assert_eq!(type_icon(" GPS "), type_icon("GPS"));
    }

    #[test]
    fn the_location_types_show_the_current_location() {
        for kind in ["GPS", "Online", "Offline"] {
            let value = row(kind, "previous", "wrld_1:1");
            assert_eq!(
                detail(&value, "", ""),
                Detail::Location("wrld_1:1".to_owned())
            );
        }
        // An empty current location falls back to the previous one.
        let value = row("GPS", "wrld_0:0", "");
        assert_eq!(detail(&value, "", ""), Detail::Location("wrld_0:0".to_owned()));
    }

    #[test]
    fn the_status_cell_switches_on_the_description() {
        let value = row("Status", "Ada", "is typing");
        // Matching descriptions show the pair rather than the change.
        assert_eq!(
            detail(&value, "same", "same"),
            Detail::StatusPair {
                previous: "same".to_owned(),
                status: "same".to_owned()
            }
        );
        // Differing (or missing) descriptions show the badge and the text.
        assert_eq!(
            detail(&value, "is typing", ""),
            Detail::StatusChange {
                status: "active".to_owned(),
                description: "is typing".to_owned()
            }
        );
    }

    #[test]
    fn the_avatar_and_bio_cells_use_the_secondary_text() {
        let value = row("Avatar", "Ada", "Fox");
        assert_eq!(detail(&value, "", ""), Detail::Avatar("Fox".to_owned()));
        // The bio folds its symbols, as the search page does.
        let value = row("Bio", "Ada", "＠home");
        assert_eq!(detail(&value, "", ""), Detail::Bio("@home".to_owned()));
        let empty = row("Bio", "Ada", "");
        assert_eq!(detail(&empty, "", ""), Detail::Bio(String::new()));
    }

    #[test]
    fn any_other_type_draws_nothing() {
        for kind in ["notification", "", "  "] {
            let value = row(kind, "Ada", "text");
            assert_eq!(detail(&value, "", ""), Detail::Nothing, "{kind}");
        }
    }
}
