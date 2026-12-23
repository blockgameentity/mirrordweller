//! The tools catalog, ported 1:1 from `src/shared/constants/tools.ts` and
//! `src/features/tools/toolsPageHelpers.ts`: the eight categories, the thirty
//! tools with their actions and host capabilities, and the quick-access and
//! recent-tool key handling the page's toolbar uses.

/// What a tool click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Opens a route.
    Route(&'static str),
    /// Calls a host API that opens a folder.
    AppApi {
        method: &'static str,
        success_message_key: &'static str,
        error_message_key: &'static str,
    },
    /// Opens one of the host's own dialogs or panels.
    StoreAction {
        target: &'static str,
        method: &'static str,
    },
    /// Opens a dialog by key.
    Dialog(&'static str),
}

/// `ToolDefinition`: one row of the catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    pub key: &'static str,
    pub category: &'static str,
    pub icon_key: &'static str,
    pub nav_icon: &'static str,
    pub title_key: &'static str,
    pub description_key: &'static str,
    pub nav_eligible: bool,
    /// The host capability the tool needs, if any.
    pub required_capability: Option<&'static str>,
    /// The capabilities it needs together, if any.
    pub required_capabilities: &'static [&'static str],
    /// `requiredCapabilityMode`: only `supported` is used.
    pub required_capability_mode: Option<&'static str>,
    pub action: Action,
}

/// `toolDefinitions`, in catalog order.
#[path = "toolscatalog_tools.rs"]
mod tools;
pub use tools::*;

/// `quickAccessConfigKey`.
pub const QUICK_ACCESS_CONFIG_KEY: &str = "VRCX_toolsQuickAccessList";
/// `recentToolsConfigKey`.
pub const RECENT_TOOLS_CONFIG_KEY: &str = "VRCX_toolsRecentList";
/// `RECENT_TOOLS_LIMIT`.
pub const RECENT_TOOLS_LIMIT: usize = 3;

#[path = "toolscatalog_part.rs"]
mod part;
pub use part::*;
