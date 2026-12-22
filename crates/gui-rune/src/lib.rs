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
pub mod components;
pub mod dashboard;
pub mod datatable;
pub mod favoriteimport;
pub mod favorites;
pub mod favoritespage;
pub mod feed;
pub mod feedscope;
pub mod feedtime;
pub mod fileutils;
pub mod friends;
pub mod entitydialog;
pub mod entitydialogview;
pub mod gamelog;
pub mod groups;
pub mod instancehistory;
pub mod instance_tags;
pub mod inventory;
pub mod fonts;
pub mod hydrate;
pub mod i18n;
pub mod iso;
pub mod jsonio;
pub mod location;
pub mod login;
pub mod moderation;
pub mod mutual;
pub mod nav;
pub mod navicons;
pub mod shortcuts;
pub mod sidepanel;
pub mod storage;
pub mod notifications;
pub mod pages;
pub mod pagesdata;
pub mod pagesdatatools;
pub mod pagesdatatoolsview;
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
pub mod settingspage;
pub mod settingssearch;
pub mod settingsvalues;
pub mod sharedconstants;
pub mod state;
pub mod tablelayout;
pub mod themes;
pub mod toolscatalog;
pub mod toolspage;
pub mod trust;
pub mod virtualrows;
pub mod vrchatlog;
pub mod accesstype;
pub mod activity;
pub mod assistant;
pub mod avatarperformance;
pub mod avatars;
pub mod browsehistory;
pub mod bytes;
pub mod gallery;
pub mod feedcolumns;
pub mod feedcolumnsdefs;
pub mod feedcolumnsview;
pub mod feeddetail;
pub mod feeddifference;
pub mod feedexpanded;
pub mod feedlistentries;
pub mod feedliststate;
pub mod feedlocationlink;
pub mod feednewrows;
pub mod feedpaging;
pub mod feedrows;
pub mod feedsearch;
pub mod feedempty;
pub mod feedview;
pub mod page_scaffold;
pub mod pagination;
pub mod tableviewmenu;
pub mod toolbar_controls;
pub mod statusbar;
mod statusbar_parts;
pub mod titlebar;
pub mod textutil;
pub mod theme;
pub mod view;
pub mod emojianimations;
pub mod links;
pub mod percent;
pub mod profilebackgrounds;
pub mod vrchatemojis;
pub mod vrchatendpoint;
pub mod vrchatids;
pub mod vrcxdeeplinks;
pub mod vrchatweburls;
pub mod widgets;
mod widgets_form;

pub use nav::{MenuItem, NavModel};
pub use state::{Renderer, Route, State};
pub use shell::view;

/// The window title, matching the Tauri config.
pub const TITLE: &str = "VRCX-0";

/// The window size the app opens at.
pub const SIZE: (f32, f32) = (1280.0, 800.0);

pub mod ported_components;
pub mod ported_services;
pub mod ported_repositories;
pub mod ported_lib;

/// The released app version, which the updater and VRChat's servers see. The
/// crate's own version is not it.
pub const VERSION: &str = "2.35.0";
