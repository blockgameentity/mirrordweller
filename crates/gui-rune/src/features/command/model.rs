//! What a row of the panel is, and the groups rows come in.

use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::Route;

/// Something the app can do from the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Status,
    Profile,
    RefreshFriends,
    Lock,
    Shortcuts,
    Updates,
    Changelog,
    Background,
    About,
    Restart,
    SignOut,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Entity(Kind, String),
    Page(Route),
    Tool(&'static str),
    Setting(&'static str),
    Command(Command),
    /// The pasted text, to be opened by what it names.
    Direct(crate::features::command::direct::Target),
    /// Look the typed text up on VRChat.
    Discover(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub target: Target,
    pub name: String,
    pub detail: String,
    pub image: String,
    /// A friend's status, for the dot beside the picture.
    pub status: Option<String>,
    /// Where a friend can be joined.
    pub join: Option<String>,
    /// In the game, which is where a request for an invite arrives.
    pub reachable: bool,
    pub favorite: bool,
    /// The shortcut that does the same.
    pub hint: String,
}

impl Item {
    #[must_use]
    pub fn new(target: Target, name: impl Into<String>) -> Self {
        Self {
            target,
            name: name.into(),
            detail: String::new(),
            image: String::new(),
            status: None,
            join: None,
            reachable: false,
            favorite: false,
            hint: String::new(),
        }
    }

    #[must_use]
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }
}

/// Groups in the order they appear when nothing tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Direct,
    Clipboard,
    Recent,
    Suggested,
    Friends,
    Pages,
    Actions,
    OwnAvatars,
    FavoriteAvatars,
    OwnWorlds,
    FavoriteWorlds,
    Worlds,
    OwnGroups,
    JoinedGroups,
    Settings,
    Search,
}

impl Section {
    #[must_use]
    pub fn title(self) -> String {
        match self {
            Self::Direct => i18n::display("prompt.direct_access_omni.header"),
            Self::Clipboard => i18n::t("ui.command.clipboard", "On your clipboard"),
            Self::Recent => i18n::display("side_panel.search_recent"),
            Self::Suggested => i18n::t("ui.command.joinable", "Friends you can join"),
            Self::Friends => i18n::display("side_panel.search_friends"),
            Self::Pages => i18n::display("side_panel.search_pages_and_tools"),
            Self::Actions => i18n::display("dialog.group.label.actions"),
            Self::OwnAvatars => i18n::display("side_panel.search_own_avatars"),
            Self::FavoriteAvatars => i18n::display("side_panel.search_fav_avatars"),
            Self::OwnWorlds => i18n::display("side_panel.search_own_worlds"),
            Self::FavoriteWorlds => i18n::display("side_panel.search_fav_worlds"),
            Self::Worlds => i18n::display("side_panel.search_worlds"),
            Self::OwnGroups => i18n::display("side_panel.search_own_groups"),
            Self::JoinedGroups => i18n::display("side_panel.search_joined_groups"),
            Self::Settings => i18n::display("view.settings.header"),
            Self::Search => i18n::display("side_panel.search_categories"),
        }
    }

    /// Fixed places: what was asked for directly stays on top, the way out to
    /// VRChat stays at the bottom.
    #[must_use]
    pub fn pinned(self) -> i8 {
        match self {
            Self::Direct | Self::Clipboard => -1,
            Self::Search => 1,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub section: Section,
    pub items: Vec<Item>,
}
