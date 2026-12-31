//! Module 01-config: Every named value in the app: limits, defaults, switches. Nothing hard coded anywhere else; every other module reads its settings from here.
//!
//! Port of the Java settings surface. The defaults match, value for
//! value, the constants that were spread across the Java sources:
//! `AppConfig.java` (pulse, heartbeat, generation caps, fit rules),
//! `DownloadService.java` (model download retry and timeout values),
//! `Updater.java` (self-update feed, retry and timeout values),
//! `MainActivity.java` plus `jni/bridge.cpp` (context size, threads,
//! batch, sampler, system prompt, step pulse cadence), and
//! `Telemetry.java` (pulse timeouts).
//!
//! This struct is the dashboard-ready settings surface: a JSON file
//! of overrides can replace any subset of the values at load time,
//! and [`Settings::save`] writes the full set back out as pretty
//! JSON so a settings screen can show exactly what is in effect.

pub mod chat_experience;
pub mod custom_sections;
pub mod local_limits;
pub mod model_visibility;
mod settings;
mod store;

pub use custom_sections::{CustomEntry, CustomSection};
pub use local_limits::{LocalBackend, LocalLimits, LocalSpeculativeMode, LocalThinkingMode};
pub use model_visibility::ModelVisibilityState;
pub use settings::{ContextCaps, Settings, DEFAULT_MAX_TOKENS};
