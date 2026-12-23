//! `src/shared/constants/accessType.ts`: the instance access types and the
//! localisation key each one shows.

/// One instance access type, in the map's declaration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessType {
    Public,
    Group,
    FriendsPlus,
    Friends,
    InvitePlus,
    Invite,
    GroupPublic,
    GroupPlus,
    GroupMembers,
}

impl AccessType {
    /// Every entry, in `accessTypeLocaleKeyMap`'s order.
    pub const ALL: [Self; 9] = [
        Self::Public,
        Self::Group,
        Self::FriendsPlus,
        Self::Friends,
        Self::InvitePlus,
        Self::Invite,
        Self::GroupPublic,
        Self::GroupPlus,
        Self::GroupMembers,
    ];

    /// The wire value VRChat sends, which is the map's key.
    #[must_use]
    pub fn wire(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Group => "group",
            Self::FriendsPlus => "friends+",
            Self::Friends => "friends",
            Self::InvitePlus => "invite+",
            Self::Invite => "invite",
            Self::GroupPublic => "groupPublic",
            Self::GroupPlus => "groupPlus",
            Self::GroupMembers => "groupMembers",
        }
    }

    /// `accessTypeLocaleKeyMap`'s value: the key the label comes from.
    #[must_use]
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Public => "dialog.new_instance.access_type_public",
            Self::Group => "dialog.new_instance.access_type_group",
            Self::FriendsPlus => "dialog.new_instance.access_type_friend_plus",
            Self::Friends => "dialog.new_instance.access_type_friend",
            Self::InvitePlus => "dialog.new_instance.access_type_invite_plus",
            Self::Invite => "dialog.new_instance.access_type_invite",
            Self::GroupPublic => "dialog.new_instance.group_access_type_public",
            Self::GroupPlus => "dialog.new_instance.group_access_type_plus",
            Self::GroupMembers => "dialog.new_instance.group_access_type_members",
        }
    }

    /// The type a wire value names, if the map has it.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.wire() == value)
    }

    /// The label, or the wire value when the dictionary has no entry.
    #[must_use]
    pub fn label(self) -> &'static str {
        crate::i18n::label(self.label_key())
    }
}


/// What people call an access type ("Group+"), from the name in a location
/// ("groupPlus"). A name nobody knows stays as it is.
#[must_use]
pub fn name(raw: &str) -> String {
    AccessType::parse(raw).map_or_else(|| raw.to_owned(), |kind| kind.label().to_owned())
}
#[cfg(test)]
#[path = "accesstype_tests.rs"]
mod tests;

