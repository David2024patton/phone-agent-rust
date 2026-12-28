//! A fake browser host for the runners' tests: canned
//! state and outcomes, and a record of the calls it was
//! handed, so a test can prove a runner asked the host
//! for the right operation with the right values.

use std::cell::RefCell;

use crate::config::BrowserConfig;
use crate::host::BrowserHost;
use crate::state::{BrowserConsoleLog, BrowserEvalOutcome, BrowserScreenshotResult, BrowserState};
use crate::targets::ElementTarget;

/// A canned host: every operation answers from the fields
/// below, and every call is recorded in `calls`.
#[derive(Default)]
pub struct FakeHost {
    /// The state every state-returning operation answers.
    pub state: BrowserState,
    /// The eval outcome eval_user answers.
    pub eval_outcome: Option<BrowserEvalOutcome>,
    /// The logs get_logs answers.
    pub logs: Vec<BrowserConsoleLog>,
    /// When set, every operation fails with this sentence.
    pub fail_with: Option<String>,
    /// One line per call, naming the operation and its
    /// plain arguments (never typed text).
    pub calls: RefCell<Vec<String>>,
}

impl FakeHost {
    fn record(&self, line: String) {
        self.calls.borrow_mut().push(line);
    }

    fn state_or_fail(&self) -> Result<BrowserState, String> {
        match &self.fail_with {
            Some(error) => Err(error.clone()),
            None => Ok(self.state.clone()),
        }
    }
}

impl BrowserHost for FakeHost {
    fn navigate(&self, url: &str, _config: &BrowserConfig) -> Result<BrowserState, String> {
        self.record(format!("navigate {url}"));
        self.state_or_fail()
    }

    fn click(
        &self,
        target: &ElementTarget,
        _config: &BrowserConfig,
    ) -> Result<BrowserState, String> {
        self.record(format!("click {}", target.error_subject()));
        self.state_or_fail()
    }

    fn type_text(
        &self,
        target: &ElementTarget,
        _text: &str,
        clear_first: bool,
        _config: &BrowserConfig,
    ) -> Result<BrowserState, String> {
        self.record(format!(
            "type {} clear={clear_first}",
            target.error_subject()
        ));
        self.state_or_fail()
    }

    fn scroll(&self, dx: i64, dy: i64, _config: &BrowserConfig) -> Result<BrowserState, String> {
        self.record(format!("scroll {dx},{dy}"));
        self.state_or_fail()
    }

    fn extract_state(&self, _config: &BrowserConfig) -> Result<BrowserState, String> {
        self.record("extract_state".to_owned());
        self.state_or_fail()
    }

    fn eval_user(&self, code: &str, _config: &BrowserConfig) -> Result<BrowserEvalOutcome, String> {
        self.record(format!(
            "eval {}",
            code.chars().take(24).collect::<String>()
        ));
        match &self.fail_with {
            Some(error) => Err(error.clone()),
            None => Ok(self.eval_outcome.clone().unwrap_or(BrowserEvalOutcome {
                ok: true,
                value: Some("null".to_owned()),
                error: None,
                notices: Vec::new(),
            })),
        }
    }

    fn screenshot(&self, _config: &BrowserConfig) -> Result<BrowserScreenshotResult, String> {
        self.record("screenshot".to_owned());
        match &self.fail_with {
            Some(error) => Err(error.clone()),
            None => Ok(BrowserScreenshotResult {
                filename: "20261227_010203.jpg".to_owned(),
                rel_path: ".alpha83/screenshots/20261227_010203.jpg".to_owned(),
                size_bytes: 12345,
                mime: "image/jpeg".to_owned(),
            }),
        }
    }

    fn get_logs(
        &self,
        level: Option<&str>,
        source: Option<&str>,
        clear: bool,
        _config: &BrowserConfig,
    ) -> Result<Vec<BrowserConsoleLog>, String> {
        self.record(format!(
            "get_logs level={} source={} clear={clear}",
            level.unwrap_or(""),
            source.unwrap_or("")
        ));
        match &self.fail_with {
            Some(error) => Err(error.clone()),
            None => Ok(self.logs.clone()),
        }
    }

    fn wait_for(
        &self,
        condition: &str,
        value: &str,
        timeout_ms: u64,
        _config: &BrowserConfig,
    ) -> Result<BrowserState, String> {
        self.record(format!("wait_for {condition} {value} {timeout_ms}"));
        self.state_or_fail()
    }

    fn back(&self, _config: &BrowserConfig) -> Result<BrowserState, String> {
        self.record("back".to_owned());
        self.state_or_fail()
    }

    fn forward(&self, _config: &BrowserConfig) -> Result<BrowserState, String> {
        self.record("forward".to_owned());
        self.state_or_fail()
    }

    fn refresh(&self, _config: &BrowserConfig) -> Result<BrowserState, String> {
        self.record("refresh".to_owned());
        self.state_or_fail()
    }

    fn get_url(&self, _config: &BrowserConfig) -> Result<(String, String), String> {
        self.record("get_url".to_owned());
        match &self.fail_with {
            Some(error) => Err(error.clone()),
            None => Ok((self.state.url.clone(), self.state.title.clone())),
        }
    }

    fn open_external(&self, url: &str, _config: &BrowserConfig) -> Result<(), String> {
        self.record(format!("open_external {url}"));
        match &self.fail_with {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }
}
