//! What Discover searches for.

/// `SearchActiveTab`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tab {
    User,
    World,
    Avatar,
    Group,
}

impl Tab {
    /// Every tab, in the order the app declares them.
    pub const ALL: [Tab; 4] = [Tab::User, Tab::World, Tab::Avatar, Tab::Group];

    /// The tab's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::World => "world",
            Self::Avatar => "avatar",
            Self::Group => "group",
        }
    }
}
