//! The VRCX-0 interface, rendered with Rune instead of a web view.
//!
//! The React app in `src/` is the reference: every route, the shell layout and
//! the settings surface are mirrored here so the Rust build can stand in for the
//! web build without a browser.

#![forbid(unsafe_code)]

pub mod backend;
pub mod demo;
pub mod features;
pub mod section;
pub mod shell;
pub mod store;
pub mod ui;
pub mod chatbox;
pub mod dashboard;
pub mod favoriteimport;
pub mod favorites;
pub mod feedtime;
pub mod fileutils;
pub mod friends;
pub mod entitydialog;
pub mod gamelog;
pub mod groups;
pub mod instancehistory;
pub mod instance_tags;
pub mod inventory;
pub mod fonts;
pub mod i18n;
pub mod iso;
pub mod location;
pub mod moderation;
pub mod mutual;
pub mod nav;
pub mod navicons;
pub mod shortcuts;
pub mod sidepanel;
pub mod notifications;
pub mod playerlist;
pub mod collectionshare;
pub mod colour;
pub mod presence;
pub mod profilelimits;
pub mod privacylock;
pub mod quicksearch;
pub mod release;
pub mod searchpage;
pub mod searchsizes;
pub mod settingsmanifest;
pub mod settingssearch;
pub mod settingsvalues;
pub mod state;
pub mod themes;
pub mod toolscatalog;
pub mod trust;
pub mod vrchatlog;
pub mod accesstype;
pub mod activity;
pub mod assistant;
pub mod avatarperformance;
pub mod avatars;
pub mod bytes;
pub mod gallery;
pub mod feedcolumns;
pub mod statusbar;
pub mod emojianimations;
pub mod links;
pub mod percent;
pub mod profilebackgrounds;
pub mod vrchatemojis;
pub mod vrchatendpoint;
pub mod vrchatids;
pub mod vrcxdeeplinks;
pub mod vrchatweburls;

pub use state::{Renderer, Route, State};
pub use shell::view;

/// The window title, matching the Tauri config.
pub const TITLE: &str = "VRCX-0";

/// The window size the app opens at.
pub const SIZE: (f32, f32) = (1280.0, 800.0);

/// The released app version, which the updater and VRChat's servers see.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
