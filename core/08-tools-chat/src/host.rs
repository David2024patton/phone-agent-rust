//! The phone seam. The shell owns the Android intents; this
//! crate only names what each intent looks like, so tests can
//! drive every phone tool through a fake.
//!
//! Every Ok value is a plain words sentence the model can use,
//! written by the shell side that did the work. For time and
//! location the shell returns numbers and this crate formats
//! the sentence, so the rounding rules stay testable here.

/// The phone clock reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneTime {
    /// Milliseconds since the Unix epoch.
    pub epoch_ms: i64,
    /// The phone zone offset from UTC, in minutes.
    pub offset_minutes: i32,
    /// The phone zone name, for example America/New_York.
    pub zone: String,
}

/// An approximate location reading.
#[derive(Debug, Clone, PartialEq)]
pub struct ApproxLocation {
    /// Latitude in degrees.
    pub lat: f64,
    /// Longitude in degrees.
    pub lon: f64,
    /// A plain words label for the area, when the shell has one.
    pub label: String,
}

/// The phone actions the intent tools run over.
pub trait IntentHost {
    /// Open a drafted email in the mail app, unsent.
    fn draft_email(&self, to: &str, subject: &str, body: &str) -> Result<String, String>;
    /// Open a drafted text message, unsent.
    fn draft_sms(&self, to: &str, body: &str) -> Result<String, String>;
    /// Set an alarm for the given hour and minute.
    fn set_alarm(&self, hour: u32, minute: u32, label: &str) -> Result<String, String>;
    /// Add a calendar reminder starting at the given epoch ms.
    fn set_reminder(&self, title: &str, start_epoch_ms: i64, notes: &str)
        -> Result<String, String>;
    /// Open a web link or an app package id. The Ok
    /// text says only that opening was requested; a
    /// success claim needs `foreground_package`.
    fn open_app(&self, target: &str) -> Result<String, String>;
    /// The package in front right now, for foreground
    /// verification. Ok(None) means the foreground
    /// could not be read (eyes off or no reading), so
    /// no launch may be claimed as verified.
    fn foreground_package(&self) -> Result<Option<String>, String>;
    /// Read the phone clock.
    fn phone_time(&self) -> Result<PhoneTime, String>;
    /// Read the approximate location.
    fn location(&self) -> Result<ApproxLocation, String>;
}
