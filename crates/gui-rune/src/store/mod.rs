//! What every feature reads: who is signed in, the friends and where they are,
//! the favourites and the state of the connection.
//!
//! The runtime owns these facts. This is the synchronous mirror the view draws,
//! kept current by the runtime's events, so no feature fetches them again.

mod closed;
mod favorites;
pub mod history;
mod reduce;
mod roster;
mod shelf;

pub use closed::Closed;
pub use favorites::{FavoriteGroup, Favorites};
pub use reduce::on_event;
pub use roster::{Friend, Place, Presence, Roster};
pub use shelf::{SETTLED, Shelf};

/// How far a piece of the store has loaded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Load {
    #[default]
    Idle,
    Loading,
    Ready,
    Failed(String),
}

/// Monotonic counter for `Session::user_rev`, so every distinct `session.user`
/// value gets a unique revision without deep JSON equality checks.
static NEXT_USER_REV: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Returns a fresh non-zero revision for `Session::user_rev`.
#[must_use]
pub fn next_user_rev() -> u64 {
    NEXT_USER_REV.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The signed-in account.
#[derive(Debug, Clone, Default)]
pub struct Session {
    /// `AuthenticatedSessionProjection::revision`, so a late event is dropped.
    pub revision: u64,
    pub generation: u64,
    pub user_id: String,
    pub display_name: String,
    pub endpoint: String,
    pub websocket: String,
    /// VRChat's own user object, with the fields the runtime does not type.
    pub user: serde_json::Value,
    /// Monotonic revision bumped whenever `user` is replaced or patched.
    pub user_rev: u64,
}

/// The connection to VRChat and to the game.
#[derive(Debug, Clone, Default)]
pub struct Connection {
    pub realtime: bool,
    pub interrupted: bool,
    pub game_running: bool,
    pub steamvr_running: bool,
    /// VRChat's status page: `none` when everything is up.
    pub indicator: String,
    pub summary: String,
}

/// The shared mirror, reached as `state.store`.
#[derive(Debug, Clone, Default)]
pub struct Store {
    pub session: Option<Session>,
    pub roster: Roster,
    pub favorites: Favorites,
    pub connection: Connection,
    pub closed: Closed,
}

impl Store {
    /// The signed-in user's id, or an empty string.
    #[must_use]
    pub fn me(&self) -> &str {
        self.session.as_ref().map_or("", |session| session.user_id.as_str())
    }
}
