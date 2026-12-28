//! Test fakes for the screen host seam. Only compiled
//! under cfg(test).

use std::cell::Cell;

use crate::host::{CaptureScope, HostApp, HostCapture, HostStatus, ScreenHost};

/// A fake screen host with canned answers and call
/// counters, so tests can prove what the runners did
/// and did not ask for.
pub struct FakeHost {
    /// The app current_app reports.
    pub app: HostApp,
    /// The snapshot JSON snapshot() hands back.
    pub snapshot_json: String,
    /// The file capture() reports.
    pub capture_file: String,
    /// When set, current_app fails with this text.
    pub current_app_error: Option<String>,
    /// When set, snapshot fails with this text.
    pub snapshot_error: Option<String>,
    /// When set, capture fails with this text.
    pub capture_error: Option<String>,
    /// How many times capture() was called.
    pub capture_calls: Cell<u32>,
    /// How many times snapshot() was called.
    pub snapshot_calls: Cell<u32>,
}

impl FakeHost {
    /// A host whose foreground app is `package` with
    /// the given label, an empty snapshot, and a
    /// capture that lands in a fixed file.
    pub fn new(package: &str, label: &str) -> FakeHost {
        FakeHost {
            app: HostApp {
                package: package.to_string(),
                label: label.to_string(),
            },
            snapshot_json: "{}".to_string(),
            capture_file: "/data/captures/shot-1.png".to_string(),
            current_app_error: None,
            snapshot_error: None,
            capture_error: None,
            capture_calls: Cell::new(0),
            snapshot_calls: Cell::new(0),
        }
    }
}

impl ScreenHost for FakeHost {
    fn status(&self) -> Result<HostStatus, String> {
        Ok(HostStatus { service_on: true })
    }

    fn current_app(&self) -> Result<HostApp, String> {
        match &self.current_app_error {
            Some(text) => Err(text.clone()),
            None => Ok(self.app.clone()),
        }
    }

    fn snapshot(&self) -> Result<String, String> {
        self.snapshot_calls.set(self.snapshot_calls.get() + 1);
        match &self.snapshot_error {
            Some(text) => Err(text.clone()),
            None => Ok(self.snapshot_json.clone()),
        }
    }

    fn capture(&self, _scope: CaptureScope) -> Result<HostCapture, String> {
        self.capture_calls.set(self.capture_calls.get() + 1);
        match &self.capture_error {
            Some(text) => Err(text.clone()),
            None => Ok(HostCapture {
                file: self.capture_file.clone(),
                width: 1080,
                height: 2400,
            }),
        }
    }
}
