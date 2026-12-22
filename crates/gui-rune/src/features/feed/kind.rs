//! The six kinds of feed entry.

use vrcx_0_contracts::feed::FeedFilter;

use crate::i18n;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Gps,
    Online,
    Offline,
    Status,
    Avatar,
    Bio,
}

impl Kind {
    pub const ALL: [Self; 6] =
        [Self::Gps, Self::Online, Self::Offline, Self::Status, Self::Avatar, Self::Bio];

    /// The stored name, as the database and the saved filters spell it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Gps => "GPS",
            Self::Online => "Online",
            Self::Offline => "Offline",
            Self::Status => "Status",
            Self::Avatar => "Avatar",
            Self::Bio => "Bio",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == value)
    }

    pub fn filter(self) -> FeedFilter {
        match self {
            Self::Gps => FeedFilter::Gps,
            Self::Online => FeedFilter::Online,
            Self::Offline => FeedFilter::Offline,
            Self::Status => FeedFilter::Status,
            Self::Avatar => FeedFilter::Avatar,
            Self::Bio => FeedFilter::Bio,
        }
    }

    pub fn label(self) -> String {
        i18n::display(&format!("view.feed.filters.{}", self.key()))
    }
}

/// A type selection as stored: known names once each, and "all six" is empty.
pub fn normalize(kinds: impl IntoIterator<Item = Kind>) -> Vec<Kind> {
    let mut out = Vec::new();
    for kind in kinds {
        if !out.contains(&kind) {
            out.push(kind);
        }
    }
    if out.len() == Kind::ALL.len() {
        out.clear();
    }
    out
}

pub fn toggle(current: &[Kind], kind: Kind) -> Vec<Kind> {
    let mut next = current.to_vec();
    match next.iter().position(|entry| *entry == kind) {
        Some(index) => {
            next.remove(index);
        }
        None => next.push(kind),
    }
    normalize(next)
}
