//! The Linux environment: the Termux userspace the
//! app provisions for itself, ported from the
//! original AndroidHarness LinuxEnvironment design
//! (the study note is docs/campaign/
//! study-linux-environment-backend-2026-12-30.md;
//! this crate is part A of that series, the
//! environment core).
//!
//! No proot, no bootstrap archive, no second app.
//! The crate downloads the Termux repository's
//! Debian index from Termux's own hosts, resolves
//! the dependency closure in its own code, downloads
//! the individual .deb files from latency-ranked
//! hosts (mirrors allowed; every file is SHA-256
//! verified against the official index, so a mirror
//! can only make a download faster, never different),
//! and extracts them itself into filesDir/linux with
//! the three repairs Termux packages need outside
//! the Termux app: absolute symlinks rewritten
//! relative, Termux shebangs rewritten to this
//! build's deployed prefix with the Android-bridge
//! wrappers dropped, and git's embedded SHELL_PATH
//! patched in its ELF.
//!
//! Installed state is a marker file plus per-package
//! file records with content stamps; the marker is
//! never trusted alone, and a package whose files
//! vanished reads as broken, not installed. App
//! start self-heals: relinks, re-patches, and
//! reinstalls the broken.
//!
//! Part B (0.36.142) adds the execution road: the
//! linker shims and the app-uid invocation builder
//! (shims, exec), the deployed-copy machinery for
//! the shell tier (deploy), the shell tier's own
//! environment map (envmap::tmp_process_env), and
//! the one process-wide manager every consumer
//! shares (shared). The approval ask class that
//! guards installs is part C, and the run and cache
//! surfaces are parts D and E.

pub mod closure;
pub mod config;
pub mod deb;
pub mod deploy;
pub mod diag;
pub mod download;
pub mod envmap;
pub mod exec;
pub mod extract;
pub mod http;
pub mod index;
pub mod manager;
pub mod mirrors;
pub mod preview;
pub mod repairs;
pub mod shared;
pub mod shims;
pub mod status;
pub mod store;

pub use config::LinuxEnvConfig;
pub use exec::Invocation;
pub use http::{Fetcher, UreqFetcher};
pub use index::PkgMeta;
pub use manager::{InstallPhase, InstallStatus, LinuxEnvManager};
pub use preview::{preview_lines, InstallPreview};
pub use shared::shared_manager;
pub use status::{EnvState, EnvStatus};
