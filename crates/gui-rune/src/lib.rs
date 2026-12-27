//! The Mirrordweller interface, rendered with Rune instead of a web view.
//!
//! How it looks and where things live is described in `DESIGN.md`.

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
pub mod launch;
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
pub mod answer;
pub mod activity;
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

/// The window title.
pub const TITLE: &str = "Mirrordweller";

/// The window size the app opens at.
pub const SIZE: (f32, f32) = (1280.0, 800.0);

/// The released app version, which the updater and VRChat's servers see.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
