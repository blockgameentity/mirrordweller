//! The entity dialogs: user, world, group and avatar, ported from
//! `src/components/dialogs/` — `EntityDialogScaffold`, the tab builders in
//! `userDialogViewData.ts`, `groupDialogFilters.ts`, `WorldDialogTabbedView` and
//! `AvatarDialogTabbedView` — and the `dialogStore` trail that opens them.
//!
//! The dialog is a modal over the shell: a header with the title and a close
//! button, the breadcrumb trail, the tab strip and the active tab's body.

/// The kind of entity a dialog shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    User,
    World,
    Group,
    Avatar,
}

impl Kind {
    /// The stable key the store and the tabs file use.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::World => "world",
            Self::Group => "group",
            Self::Avatar => "avatar",
        }
    }

    /// `dialogFromBreadcrumb`: the four kinds a trail can name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "user" => Some(Self::User),
            "world" => Some(Self::World),
            "group" => Some(Self::Group),
            "avatar" => Some(Self::Avatar),
            _ => None,
        }
    }

    /// The translation key prefix the tab labels are built from.
    #[must_use]
    pub fn prefix(self) -> &'static str {
        match self {
            Self::User => "dialog.user",
            Self::World => "dialog.world",
            Self::Group => "dialog.group",
            Self::Avatar => "dialog.avatar",
        }
    }
}

/// One tab of the strip, `EntityDialogTab` plus the `hidden` flag the user
/// dialog sets on the feed and instance-history tabs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub value: &'static str,
    pub label: &'static str,
    pub hidden: bool,
}

fn shown(value: &'static str, label: &'static str) -> Tab {
    Tab { value, label, hidden: false }
}

/// `buildUserDialogTabs`: the owner sees instance history, a visitor sees the
/// mutual friends, favorite worlds and activity tabs instead.
#[must_use]
pub fn user_tabs(is_current_user: bool, shared_connections_opt_out: bool) -> Vec<Tab> {
    let mut tabs = vec![shown("info", "Info")];
    if is_current_user {
        tabs.push(shown("instance-history", "Instance history"));
    }
    if !is_current_user {
        tabs.push(Tab { value: "feed", label: "Feed", hidden: true });
    }
    if !is_current_user && !shared_connections_opt_out {
        tabs.push(shown("mutual", "Mutual friends"));
    }
    tabs.push(shown("groups", "Groups"));
    tabs.push(shown("worlds", "Worlds"));
    if !is_current_user {
        tabs.push(shown("favorite-worlds", "Favorite worlds"));
    }
    tabs.push(shown("avatars", "Avatars"));
    if !is_current_user {
        tabs.push(shown("activity", "Activity"));
    }
    tabs.push(shown("json", "JSON"));
    tabs
}

/// `WorldDialogTabbedView`: instances, visit history, screenshots when the
/// cache is available, info, store when the world has one, JSON.
#[must_use]
pub fn world_tabs(screenshots_available: bool, has_store: bool) -> Vec<Tab> {
    let mut tabs = vec![
        shown("instances", "Instances"),
        shown("visit-history", "Visit history"),
    ];
    if screenshots_available {
        tabs.push(shown("screenshots", "Screenshots"));
    }
    tabs.push(shown("info", "Info"));
    if has_store {
        tabs.push(shown("store", "Store"));
    }
    tabs.push(shown("json", "JSON"));
    tabs
}

/// `getGroupDialogTabs`.
#[must_use]
pub fn group_tabs(has_store: bool, has_instances: bool) -> Vec<Tab> {
    let mut tabs = vec![shown("overview", "Overview")];
    if has_instances {
        tabs.push(shown("instances", "Instances"));
    }
    tabs.push(shown("events", "Events"));
    tabs.push(shown("posts", "Posts"));
    tabs.push(shown("members", "Members"));
    tabs.push(shown("photos", "Gallery"));
    tabs.push(shown("instance-history", "Previous instances"));
    if has_store {
        tabs.push(shown("store", "Store"));
    }
    tabs.push(shown("json", "JSON"));
    tabs
}

/// `AvatarDialogTabbedView`: info, performance for the owner, JSON.
#[must_use]
pub fn avatar_tabs(is_owner: bool) -> Vec<Tab> {
    let mut tabs = vec![shown("info", "Info")];
    if is_owner {
        tabs.push(shown("performance", "Performance"));
    }
    tabs.push(shown("json", "JSON"));
    tabs
}

/// `resolveTabValue`: the preferred tab when it exists, else the fallback.
#[must_use]
pub fn resolve_tab_value(tabs: &[Tab], preferred: &str, fallback: &str) -> String {
    if tabs.iter().any(|tab| tab.value == preferred) {
        preferred.to_owned()
    } else {
        fallback.to_owned()
    }
}

/// The visible tabs of `kind`, with the data flags the web dialog derives.
#[must_use]
pub fn tabs_for(kind: Kind, is_current_user: bool, extra: bool) -> Vec<Tab> {
    match kind {
        Kind::User => user_tabs(is_current_user, false),
        Kind::World => world_tabs(extra, false),
        Kind::Group => group_tabs(false, extra),
        Kind::Avatar => avatar_tabs(is_current_user),
    }
}

/// One step of the dialog trail, `DialogBreadcrumb`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Crumb {
    pub kind: Kind,
    pub entity_id: String,
    pub label: String,
}

/// The active dialog, `ActiveDialog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Active {
    pub kind: Kind,
    pub entity_id: String,
    pub title: String,
    pub description: String,
    pub tab: String,
    /// The facts the info tab lists, top to bottom.
    pub facts: Vec<(String, String)>,
    /// The rows the other tabs list.
    pub rows: Vec<(String, String)>,
    /// Per-tab counts, drawn beside the tab label as the web strip does.
    pub counts: Vec<(&'static str, u64)>,
    /// Whether the entity is the signed-in user's own.
    pub own: bool,
    /// A world's screenshots and a group's instances decide their tabs.
    pub extra: bool,
}

impl Active {
    /// An entity opened on its first tab, with nothing loaded.
    #[must_use]
    pub fn new(kind: Kind, entity_id: &str, title: &str) -> Self {
        let tabs = tabs_for(kind, true, false);
        let tab = tabs.first().map_or_else(|| "info".to_owned(), |t| t.value.to_owned());
        Self {
            kind,
            entity_id: entity_id.to_owned(),
            title: title.to_owned(),
            description: String::new(),
            tab,
            facts: Vec::new(),
            rows: Vec::new(),
            counts: Vec::new(),
            own: true,
            extra: false,
        }
    }

    /// The tabs this dialog offers, from its own flags.
    #[must_use]
    pub fn tabs(&self) -> Vec<Tab> {
        tabs_for(self.kind, self.own, self.extra)
    }

    /// `formatPreviousInstanceCount`: an oversized count is capped in the strip.
    #[must_use]
    pub fn count_text(&self, value: &str) -> Option<String> {
        let count = self.counts.iter().find(|(tab, _)| *tab == value).map(|(_, n)| *n)?;
        if count == 0 {
            return None;
        }
        if value == "instance-history" && count > 999 {
            return Some("999+".to_owned());
        }
        Some(count.to_string())
    }
}

/// The dialog store: the active dialog and its trail.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Host {
    pub active: Option<Active>,
    pub breadcrumbs: Vec<Crumb>,
}

impl Host {
    /// Whether a dialog covers the shell.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.active.is_some()
    }

    /// `openDialog`: opens `kind`/`entity_id` and appends its crumb.
    pub fn open(&mut self, kind: Kind, entity_id: &str, title: &str) {
        let active = Active::new(kind, entity_id, title);
        self.breadcrumbs.push(Crumb {
            kind,
            entity_id: entity_id.to_owned(),
            label: title.to_owned(),
        });
        self.active = Some(active);
    }

    /// Opens `kind` with the flags its tab strip depends on.
    pub fn open_with(&mut self, active: Active) {
        self.breadcrumbs.push(Crumb {
            kind: active.kind,
            entity_id: active.entity_id.clone(),
            label: active.title.clone(),
        });
        self.active = Some(active);
    }

    /// `closeDialog`: the dialog and its trail both go.
    pub fn close(&mut self) {
        self.active = None;
        self.breadcrumbs.clear();
    }

    /// `changeTab`: a hidden or unknown tab is refused.
    pub fn select_tab(&mut self, value: &str) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        let tabs = active.tabs();
        if !tabs.iter().any(|tab| tab.value == value && !tab.hidden) {
            return;
        }
        active.tab = value.to_owned();
    }

    /// `popToBreadcrumb`: the trail is cut back to `index`.
    pub fn pop_to(&mut self, index: usize) {
        self.breadcrumbs.truncate(index + 1);
        let Some(crumb) = self.breadcrumbs.get(index).cloned() else {
            return;
        };
        if crumb.kind == Kind::User
            || self
                .active
                .as_ref()
                .is_some_and(|active| active.entity_id == crumb.entity_id)
        {
            return;
        }
        self.active = Some(Active::new(crumb.kind, &crumb.entity_id, &crumb.label));
    }
}

pub use crate::entitydialogview::dialog;

#[cfg(test)]
#[path = "entitydialogtests.rs"]
mod tests;
