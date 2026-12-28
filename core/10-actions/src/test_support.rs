//! Test fakes for the action host seam. Only
//! compiled under cfg(test).

use std::cell::{Cell, RefCell};

use pa_perception::{HostApp, HostStatus};

use crate::host::{ActionHost, DeviceState, NodeHint, PressOutcome, SurfaceInfo, SurfaceKind};

/// Build one snapshot JSON string: a single app
/// window for `package`, a root labeled `label`
/// with bounds covering a 1080 by 2400 screen, and
/// `children` as the root's child nodes.
pub fn snapshot_json(package: &str, label: &str, children: serde_json::Value) -> String {
    serde_json::json!({
        "foreground_package": package,
        "windows": [{
            "surface": "app",
            "package": package,
            "root": {
                "class": "android.widget.FrameLayout",
                "label": label,
                "bounds": [0, 0, 1080, 2400],
                "children": children
            }
        }]
    })
    .to_string()
}

/// One recorded press call: x, y, duration, node
/// hint, settle.
pub type PressArgs = (i32, i32, u64, Option<NodeHint>, u64);

/// One recorded stroke call: points, duration,
/// settle.
pub type StrokeArgs = (Vec<(i32, i32)>, u64, u64);

/// A fake action host with scripted answers and
/// call counters, so tests can prove what the
/// executors did and did not ask for.
///
/// Snapshots are a script: each snapshot() call
/// hands back the next string in `snapshots`, and
/// once the script runs out the last one is handed
/// back again. When `app_after_launch` is set,
/// current_app() reports it once launch() has been
/// called, the way a real launch moves the new app
/// to the front.
pub struct FakeHost {
    /// The app current_app reports.
    pub app: HostApp,
    /// The app current_app reports after a launch,
    /// when set.
    pub app_after_launch: Option<HostApp>,
    /// The snapshot script, in call order.
    pub snapshots: RefCell<Vec<String>>,
    /// The device state device() reports.
    pub device_state: DeviceState,
    /// When set, current_app fails with this text.
    pub current_app_error: Option<String>,
    /// When set, snapshot fails with this text.
    pub snapshot_error: Option<String>,
    /// When set, device fails with this text.
    pub device_error: Option<String>,
    /// When set, press fails with this text.
    pub press_error: Option<String>,
    /// When set, set_text fails with this text.
    pub set_text_error: Option<String>,
    /// When set, launch fails with this text.
    pub launch_error: Option<String>,
    /// How many times snapshot() was called.
    pub snapshot_calls: Cell<u32>,
    /// How many times press() was called.
    pub press_calls: Cell<u32>,
    /// How many times stroke() was called.
    pub stroke_calls: Cell<u32>,
    /// How many times set_text() was called.
    pub set_text_calls: Cell<u32>,
    /// How many times launch() was called.
    pub launch_calls: Cell<u32>,
    /// How many times global() was called.
    pub global_calls: Cell<u32>,
    /// The press arguments, in call order: x, y,
    /// duration, node hint, settle.
    pub press_args: RefCell<Vec<PressArgs>>,
    /// The stroke arguments, in call order: points,
    /// duration, settle.
    pub stroke_args: RefCell<Vec<StrokeArgs>>,
    /// The set_text arguments, in call order: the
    /// text and the node hint.
    pub set_text_args: RefCell<Vec<(String, Option<NodeHint>)>>,
    /// The launch arguments, in call order.
    pub launch_args: RefCell<Vec<String>>,
    /// The global arguments, in call order.
    pub global_args: RefCell<Vec<String>>,
    /// The web fallback URLs opened, in call order.
    pub open_url_args: RefCell<Vec<String>>,
    /// How far through the snapshot script the
    /// calls have read.
    snapshot_cursor: Cell<usize>,
}

impl FakeHost {
    /// A host whose foreground app is `package` with
    /// the given label, an empty snapshot script, a
    /// healthy battery, and a main surface.
    pub fn new(package: &str, label: &str) -> FakeHost {
        FakeHost {
            app: HostApp {
                package: package.to_string(),
                label: label.to_string(),
            },
            app_after_launch: None,
            snapshots: RefCell::new(Vec::new()),
            device_state: DeviceState {
                battery_percent: Some(80),
                charging: false,
                battery_temp_tenths: Some(300),
            },
            current_app_error: None,
            snapshot_error: None,
            device_error: None,
            press_error: None,
            set_text_error: None,
            launch_error: None,
            snapshot_calls: Cell::new(0),
            press_calls: Cell::new(0),
            stroke_calls: Cell::new(0),
            set_text_calls: Cell::new(0),
            launch_calls: Cell::new(0),
            global_calls: Cell::new(0),
            press_args: RefCell::new(Vec::new()),
            stroke_args: RefCell::new(Vec::new()),
            set_text_args: RefCell::new(Vec::new()),
            launch_args: RefCell::new(Vec::new()),
            global_args: RefCell::new(Vec::new()),
            open_url_args: RefCell::new(Vec::new()),
            snapshot_cursor: Cell::new(0),
        }
    }
}

impl ActionHost for FakeHost {
    fn status(&self) -> Result<HostStatus, String> {
        Ok(HostStatus { service_on: true })
    }

    fn current_app(&self) -> Result<HostApp, String> {
        match &self.current_app_error {
            Some(text) => Err(text.clone()),
            None => {
                if self.launch_calls.get() > 0 {
                    if let Some(app) = &self.app_after_launch {
                        return Ok(app.clone());
                    }
                }
                Ok(self.app.clone())
            }
        }
    }

    fn snapshot(&self) -> Result<String, String> {
        self.snapshot_calls.set(self.snapshot_calls.get() + 1);
        match &self.snapshot_error {
            Some(text) => Err(text.clone()),
            None => {
                let script = self.snapshots.borrow();
                if script.is_empty() {
                    return Ok("{}".to_string());
                }
                let index = self.snapshot_cursor.get().min(script.len() - 1);
                self.snapshot_cursor.set(self.snapshot_cursor.get() + 1);
                Ok(script[index].clone())
            }
        }
    }

    fn surface(&self) -> Result<SurfaceInfo, String> {
        Ok(SurfaceInfo {
            kind: SurfaceKind::Main,
            display_id: 0,
            shizuku_ready: false,
        })
    }

    fn device(&self) -> Result<DeviceState, String> {
        match &self.device_error {
            Some(text) => Err(text.clone()),
            None => Ok(self.device_state),
        }
    }

    fn press(
        &self,
        x: i32,
        y: i32,
        duration_ms: u64,
        node: Option<&NodeHint>,
        settle_ms: u64,
    ) -> Result<PressOutcome, String> {
        self.press_calls.set(self.press_calls.get() + 1);
        self.press_args
            .borrow_mut()
            .push((x, y, duration_ms, node.cloned(), settle_ms));
        match &self.press_error {
            Some(text) => Err(text.clone()),
            None => Ok(PressOutcome {
                via: "gesture".to_string(),
            }),
        }
    }

    fn stroke(
        &self,
        points: &[(i32, i32)],
        duration_ms: u64,
        settle_ms: u64,
    ) -> Result<PressOutcome, String> {
        self.stroke_calls.set(self.stroke_calls.get() + 1);
        self.stroke_args
            .borrow_mut()
            .push((points.to_vec(), duration_ms, settle_ms));
        Ok(PressOutcome {
            via: "gesture".to_string(),
        })
    }

    fn set_text(&self, text: &str, node: Option<&NodeHint>) -> Result<(), String> {
        self.set_text_calls.set(self.set_text_calls.get() + 1);
        self.set_text_args
            .borrow_mut()
            .push((text.to_string(), node.cloned()));
        match &self.set_text_error {
            Some(text) => Err(text.clone()),
            None => Ok(()),
        }
    }

    fn launch(&self, package: &str, _settle_ms: u64) -> Result<(), String> {
        self.launch_calls.set(self.launch_calls.get() + 1);
        self.launch_args.borrow_mut().push(package.to_string());
        match &self.launch_error {
            Some(text) => Err(text.clone()),
            None => Ok(()),
        }
    }

    fn open_url(&self, url: &str) -> Result<(), String> {
        self.open_url_args.borrow_mut().push(url.to_string());
        Ok(())
    }

    fn global(&self, button: &str) -> Result<(), String> {
        self.global_calls.set(self.global_calls.get() + 1);
        self.global_args.borrow_mut().push(button.to_string());
        Ok(())
    }
}
