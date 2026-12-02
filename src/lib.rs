//! SimQ – a queue/tracker for simulation requests.
//!
//! All logic lives in the library so that it can be tested without a user interface:
//! - `model`  – domain types (status, location kinds, derived request)
//! - `hlc`    – hybrid logical clock
//! - `ops`    – the event format and reading/writing files in the shared folder
//! - `replay` – the deterministic state machine
//! - `store`  – local SQLite cache
//! - `sync`   – folder reading, submitting own events and the background thread
//! - `config` – local configuration and identity
//! - `export` – CSV export and statistics
//! - `news`   – "new in this version", shown once after an update
//! - `ui`     – the egui user interface, the same in the desktop and the web app
//! - `door`   – logging in to a server: the team key in locked boxes
//! - `fsx`    – file operations: the real disk, or memory in the browser
//! - `web`    – the web app: GitHub over fetch, storage in the browser

pub mod blobs;
pub mod config;
pub mod door;
pub mod export;
pub mod fsx;
pub mod github;
pub mod hlc;
pub mod i18n;
pub mod model;
pub mod news;
pub mod ops;
pub mod replay;
// The web app has no SQLite: its cache lives in memory (see `store_web.rs`).
#[cfg_attr(target_arch = "wasm32", path = "store_web.rs")]
pub mod store;
pub mod sync;
pub mod theme;
pub mod ui;
pub mod update;
#[cfg(target_arch = "wasm32")]
pub mod web;

#[cfg(test)]
pub(crate) mod testutil;
