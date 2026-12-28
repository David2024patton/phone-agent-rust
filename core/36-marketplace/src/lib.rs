//! Module 36-marketplace: the skill and plugin
//! marketplace install flow (parity KG34).
//!
//! The original's flow (plugins/ in the study clone):
//! marketplace sources list PluginListings, the manager
//! downloads and inspects the real bundle before
//! installing, the install lands in a store with an
//! origin record and a digest, and the catalog matches
//! listings to installed records by origin identity so
//! a listing reads as installed. This crate owns the
//! pure decisions behind our port of that shape.
//!
//! File map, one job per file:
//!
//! - `config` holds the marketplace configuration,
//!   built by the shell from the named `marketplace_*`
//!   settings in core/01-config. No endpoint, cap, or
//!   timeout lives as a literal in a surface.
//! - `diag` holds the telemetry event names. The shell
//!   emits them through the app telemetry channel (the
//!   Beacon collector at pulse.itak.live); pulses carry
//!   event names and counts only, never a listing's
//!   text, a query, or any content.
//! - `model` holds one listing and one install record
//!   as the surfaces show them, plus the plain failure
//!   words every refusal uses.
//! - `catalog` parses a catalog document (a JSON array
//!   of listings, the shape a marketplace source
//!   serves), searches and filters it, computes the
//!   origin identity a listing and an install record
//!   are matched by, and marks listings installed.
//! - `install` validates a listing ahead of the fetch
//!   and decides whether its bundle may land through
//!   the one skill store road.
//!
//! One install path only: installing lands the
//! listing's skill through pa-skills (the skill_manage
//! road, manage::save_user), pinned by name plus
//! source because the owner tapped Install, and writes
//! one record in the marketplace installs file beside
//! the pins. Removing goes back through the same store
//! (delete, forget the pin, drop the record). There is
//! no second skill engine, and installing grants no
//! approvals and widens no tool's authority: a skill's
//! allowed-tools list stays data, exactly as it does
//! for skill_manage.

pub mod catalog;
pub mod config;
pub mod diag;
pub mod install;
pub mod model;

pub use catalog::{entries_with_state, parse_catalog, search, CatalogEntry};
pub use config::MarketplaceConfig;
pub use install::{check_installable, InstallRefusal};
pub use model::{InstallRecord, Listing, ListingKind};
