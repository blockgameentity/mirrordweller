//! What the shell remembers between frames.
//!
//! `State` has no slot for the shell, so it lives beside the UI thread. Every
//! access goes through [`read`] and [`edit`], which take the state, so moving it
//! into a field later only changes these two functions.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use rune::{PointerPress, TextEdit};
use serde_json::Value;

use super::dock::groups_data::SavedCollection;
use super::dock::open_instance::OpenInstance;
use super::dock::prefs::Prefs;
use crate::sidepanel::TabItem;
use crate::state::State;

/// Which of the friends list's sections are open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenSections {
    pub favorites: bool,
    pub online: bool,
    pub active: bool,
    pub offline: bool,
    pub same_instance: bool,
}

impl Default for OpenSections {
    fn default() -> Self {
        Self { favorites: true, online: true, active: false, offline: true, same_instance: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Population {
    pub users: Option<u64>,
    pub capacity: u64,
    pub closed: bool,
}

/// What a right click was on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Friend(String),
    Myself,
    /// An instance: a same-instance header, a group instance or a world room.
    Instance(String),
    Tab(String),
    Nav(String),
    StatusBar,
    Chatbox,
    Inbox,
    Widget,
}

#[derive(Debug, Clone)]
pub struct Context {
    pub target: Target,
    pub at: PointerPress,
}

#[derive(Debug, Clone)]
pub struct Hover {
    pub id: String,
    /// The row the card is anchored to.
    pub key: String,
    /// Somebody else the pointer went to while the card was open: it moves there.
    pub next: Option<(String, String)>,
    /// A later enter or leave wins over an earlier delayed one.
    pub seq: u64,
    pub open: bool,
}

#[derive(Debug, Clone, Default)]
pub struct HoverProfile {
    pub profile: Value,
    pub memo: String,
    pub blocked: bool,
    pub muted: bool,
    pub avatar_hidden: bool,
    pub mutuals: Vec<String>,
}

/// The snapshots the ticker reads, as the host serialises them.
#[derive(Debug, Clone, Default)]
pub struct Live {
    /// How the account's own runtime is doing.
    pub runtime: Value,
    pub ancillary: Value,
    pub vrc_status: Value,
    pub players: Value,
    pub chatbox_config: Value,
    pub chatbox_status: Value,
    /// The queue event's payload; null when not queued.
    pub queue: Value,
    pub proxy_enabled: bool,
    pub proxy_server: String,
    pub game_location: Value,
    pub collection_import: Value,
}

#[derive(Debug, Clone, Default)]
pub struct Shell {
    pub started: bool,
    pub started_ms: i64,
    /// When each periodic job last ran.
    pub due: HashMap<&'static str, i64>,
    /// A digest of the host snapshots that landed last.
    pub snapshot: u64,
    /// Views drawn since then. A landing with news draws one itself; more mean
    /// something changed here that may need storing.
    pub touched: std::sync::Arc<std::sync::atomic::AtomicU32>,
    /// More is wanted than one tick may ask for: the next one comes at once.
    pub more: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Bumped whenever the pointer moves to something else that can be read ahead.
    pub ahead_seq: u64,
    /// The account the per-account data below was loaded for.
    pub account: String,
    pub config_loaded: bool,
    /// How many rows were ever sent to the database, and how many of them it has answered for.
    pub config_writes: (u64, u64),
    /// The decoded background picture, when it is a local file.
    pub backdrop: super::backdrop::Decoded,
    /// Config rows by resolved key.
    pub config: HashMap<String, String>,
    pub prefs: Prefs,
    pub sections: OpenSections,
    pub collapsed: BTreeSet<String>,
    pub live: Live,

    /// `(location, since)` per friend, from the dwell registry.
    pub dwell: HashMap<String, (String, Option<i64>, bool)>,
    /// `(location, since)` of friends who were there before the app started, as the
    /// recorded history has it.
    pub arrived: HashMap<String, (String, i64)>,
    /// Latest game-log sighting per friend, for the "Last seen" order.
    pub last_seen: HashMap<String, String>,
    pub population: HashMap<String, Population>,
    pub asked_population: HashMap<String, Instant>,

    pub group_instances: Vec<Rc<OpenInstance>>,
    pub group_order: Vec<String>,
    pub group_names: HashMap<String, String>,
    pub group_icons: HashMap<String, String>,
    pub groups_loading: bool,
    pub groups_error: String,
    pub groups_loaded: bool,
    pub saved_groups: Vec<SavedCollection>,

    /// World profiles with their instances, for world room tabs.
    pub rooms: HashMap<String, Value>,
    pub rooms_asked: HashMap<String, Instant>,
    pub rooms_failed: HashSet<String>,
    /// When the user last joined each instance.
    pub joins: HashMap<String, i64>,
    pub refreshing: bool,
    pub refreshed_at: Option<Instant>,

    pub context: Option<Context>,
    pub submenu: Option<String>,
    pub hover: Option<Hover>,
    pub hover_seq: u64,
    /// The dialog input renames this tab.
    pub renaming: Option<String>,
    pub profiles: HashMap<String, HoverProfile>,

    pub editing_status: bool,
    /// The newest debug logging check already answered.
    pub debug_check: u64,
    /// The `me:player` pair last warned about, and the warning's toast.
    pub isolation_prompt: Option<(String, u64)>,
    pub self_extra: Value,
    /// `Session::user_rev` when `self_extra` was taken (0 if untagged).
    pub self_base_rev: u64,
    /// Monotonic revision bumped whenever `self_extra` changes.
    pub self_extra_rev: u64,
    /// The group of the instance the user is in, once its name was asked for.
    pub self_group: String,
    /// When the realtime connection was last seen up.
    pub connected_at: String,

    pub tabs_draft: Option<Vec<TabItem>>,
    pub order_draft: Option<Vec<String>>,
    pub advanced_open: bool,

    pub nav_draft: Option<super::nav::Draft>,
    /// Open folders of the sidebar.
    pub nav_open: BTreeSet<String>,
    /// The dashboard a pin asked for.
    pub dashboard: String,
    /// The window's width, for narrow layouts.
    pub width: f32,
    /// The window's height, once drawn.
    pub height: f32,
    pub ctrl_held: bool,
    /// Ctrl is physically down, whether or not it still counts for the hints.
    pub ctrl_down: bool,
    pub shift_held: bool,
    /// The sections show their Ctrl+number.
    pub hints: bool,
    /// Ctrl+wheel travel not yet worth a zoom step.
    pub wheel: f32,
    /// The notice that last told the zoom.
    pub zoom_toast: u64,
    /// Something was opened while on Settings.
    pub settings_dock: bool,
    /// The friends dock was explicitly opened on a phone-width viewport.
    pub phone_dock: bool,
    /// The sidebar was explicitly expanded on a portrait monitor.
    pub portrait_nav_expanded: bool,
    /// Monotonic revision bumped whenever `slice::edit` mutates shell state.
    pub rev: u64,
}

thread_local! {
    static SHELL: RefCell<Shell> = RefCell::new(Shell::default());
}

/// Reads the shell's state. `edit` must not be called inside `f`.
pub fn read<T>(_s: &State, f: impl FnOnce(&Shell) -> T) -> T {
    SHELL.with(|shell| f(&shell.borrow()))
}

/// Changes the shell's state.
pub fn edit<T>(_s: &mut State, f: impl FnOnce(&mut Shell) -> T) -> T {
    SHELL.with(|shell| {
        let mut sh = shell.borrow_mut();
        sh.rev = sh.rev.wrapping_add(1);
        f(&mut sh)
    })
}

/// Changes ephemeral UI-only shell fields (hover, context menu, prefetch seq,
/// poll timestamps) without bumping `sh.rev`, so roster and places caches stay hot.
pub fn edit_ui<T>(_s: &mut State, f: impl FnOnce(&mut Shell) -> T) -> T {
    SHELL.with(|shell| f(&mut shell.borrow_mut()))
}

/// A copy of the whole slice.
pub fn snapshot(s: &State) -> Shell {
    read(s, Clone::clone)
}

/// The draft of the status text being typed in the dock.
pub fn status_input(s: &mut State) -> &mut TextEdit {
    &mut s.shell_status_input
}

/// The one text being typed in a shell dialog (a name, a proxy address).
pub fn dialog_input(s: &mut State) -> &mut TextEdit {
    &mut s.shell_dialog_input
}
