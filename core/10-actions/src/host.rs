//! The action host seam: what the shell's bridge
//! implements so this crate can act on the screen
//! without knowing anything about Android.
//!
//! The read side (status, current app, snapshot)
//! mirrors the perception host, and reuses its wire
//! types, so one shell bridge can serve both crates.
//! The acting side is one method per road the shell
//! can take: a press, a stroke, a text set, an app
//! launch, a global button.
//!
//! Every failure arrives as `Err` carrying plain
//! words: the sentence the model should read. The
//! bridge composes those sentences itself (the
//! accessibility service is off, no field is
//! focused, the app is not installed), and the
//! executors pass them through as error outcomes
//! unchanged.

use pa_perception::{HostApp, HostStatus};

/// Which surface an action would land on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    /// The real screen David is looking at.
    Main,
    /// The virtual display capsule, for background
    /// work.
    Capsule,
}

/// The surface the hands would act on, as the host
/// reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceInfo {
    /// Which surface kind this is.
    pub kind: SurfaceKind,
    /// The Android display id of the surface.
    pub display_id: i32,
    /// True when the Shizuku transport behind a
    /// capsule surface is ready.
    pub shizuku_ready: bool,
}

/// The device state the guards read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceState {
    /// Battery charge, in percent, when the host
    /// could read it.
    pub battery_percent: Option<u32>,
    /// True when the phone is charging.
    pub charging: bool,
    /// Battery temperature, in tenths of a degree
    /// Celsius, when the host could read it.
    pub battery_temp_tenths: Option<i32>,
}

/// A plain copy of the node a target was resolved
/// from, handed back to the host with a press or a
/// text set so the shell can prefer the node road
/// over raw coordinates when it can.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeHint {
    /// The package that owns the node.
    pub package: String,
    /// The node's screen bounds: left, top, right,
    /// bottom.
    pub bounds: [i32; 4],
    /// The node's own text, when it carries any.
    pub text: String,
    /// The node's content description, when it
    /// carries one.
    pub desc: String,
}

/// How one press or stroke landed, as the host
/// reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressOutcome {
    /// The road the shell used: "node" when it acted
    /// on the accessibility node itself, "gesture"
    /// when it dispatched a gesture at the
    /// coordinates, or "shizuku_input" when it went
    /// through the Shizuku input transport.
    pub via: String,
}

/// The action host the app-core bridge implements.
pub trait ActionHost {
    /// Whether the accessibility service is on.
    fn status(&self) -> Result<HostStatus, String>;
    /// The app in front right now.
    fn current_app(&self) -> Result<HostApp, String>;
    /// The raw snapshot JSON string for the screen
    /// right now. Parse it with
    /// `pa_perception::parse_snapshot`.
    fn snapshot(&self) -> Result<String, String>;
    /// The surface the hands would act on.
    fn surface(&self) -> Result<SurfaceInfo, String>;
    /// The device state the guards read.
    fn device(&self) -> Result<DeviceState, String>;
    /// Press at a point for a duration: a tap when
    /// the duration is short, a long press when it
    /// is long. When a node hint rides along, the
    /// shell may act on the node itself instead.
    /// `settle_ms` is how long to wait afterwards
    /// for the screen to settle.
    fn press(
        &self,
        x: i32,
        y: i32,
        duration_ms: u64,
        node: Option<&NodeHint>,
        settle_ms: u64,
    ) -> Result<PressOutcome, String>;
    /// Drag through the given points over a duration:
    /// a scroll or a swipe, by the points and the
    /// duration the caller chose.
    fn stroke(
        &self,
        points: &[(i32, i32)],
        duration_ms: u64,
        settle_ms: u64,
    ) -> Result<PressOutcome, String>;
    /// Set text: into the node the hint names, or
    /// into the currently focused field when no hint
    /// rides along. The shell errors in plain words
    /// when there is nowhere for the text to go.
    fn set_text(&self, text: &str, node: Option<&NodeHint>) -> Result<(), String>;
    /// Bring an app to the front by package name.
    fn launch(&self, package: &str, settle_ms: u64) -> Result<(), String>;
    /// Open a web URL as the agent taken fallback
    /// when a launch does not verify. The default
    /// says the fallback is not available on this
    /// host, so no executor claims it happened.
    fn open_url(&self, _url: &str) -> Result<(), String> {
        Err("The web fallback is not available.".to_string())
    }
    /// Press a system button: "back", "home",
    /// "recents", or "notifications".
    fn global(&self, button: &str) -> Result<(), String>;
}
