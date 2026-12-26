//! Test doubles for the Net and IntentHost seams, shared by
//! the in-crate tests. Only compiled under cfg(test).

use std::cell::RefCell;
use std::collections::HashMap;
use std::net::IpAddr;

use crate::host::{ApproxLocation, IntentHost, PhoneTime};
use crate::net::{FetchReply, Net};

/// A fake transport: canned resolutions and fetch replies,
/// with every fetched URL recorded.
#[derive(Default)]
pub struct FakeNet {
    /// Host name to resolved addresses.
    pub resolve_map: HashMap<String, Vec<IpAddr>>,
    /// URL to fetch reply.
    pub fetch_map: HashMap<String, FetchReply>,
    /// Every URL fetch was called with, in order.
    pub fetched_urls: RefCell<Vec<String>>,
}

impl FakeNet {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Net for FakeNet {
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, String> {
        self.resolve_map
            .get(host)
            .cloned()
            .ok_or_else(|| format!("no fake resolution for {host}"))
    }

    fn fetch(&self, url: &str, _timeout_ms: u64) -> Result<FetchReply, String> {
        self.fetched_urls.borrow_mut().push(url.to_string());
        self.fetch_map
            .get(url)
            .cloned()
            .ok_or_else(|| format!("no fake reply for {url}"))
    }
}

/// A fake phone host: records its calls and returns canned
/// sentences. When `fail_with` is set, every action fails
/// with that sentence.
pub struct FakeHost {
    /// Recorded calls, one plain string per call.
    pub calls: RefCell<Vec<String>>,
    /// When set, every action returns this error sentence.
    pub fail_with: Option<String>,
    /// The foreground package the verification poll
    /// reads. Defaults to this app's own package, so a
    /// launch does not verify unless a test sets the
    /// target in front.
    pub foreground: RefCell<Option<String>>,
    /// When set, opening a non URL target fails with
    /// this sentence (the missing app shape); opening
    /// a URL still works, so the web fallback can land.
    pub open_fail_with: Option<String>,
}

impl Default for FakeHost {
    fn default() -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            fail_with: None,
            foreground: RefCell::new(Some("net.itak.phoneagent".to_string())),
            open_fail_with: None,
        }
    }
}

impl FakeHost {
    pub fn new() -> Self {
        Self::default()
    }

    fn check(&self) -> Result<(), String> {
        match &self.fail_with {
            Some(sentence) => Err(sentence.clone()),
            None => Ok(()),
        }
    }
}

impl IntentHost for FakeHost {
    fn draft_email(&self, to: &str, subject: &str, body: &str) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(format!("draft_email:{to}:{subject}:{body}"));
        self.check()?;
        Ok("A draft email was opened in the mail app. It has not been sent.".to_string())
    }

    fn draft_sms(&self, to: &str, body: &str) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(format!("draft_sms:{to}:{body}"));
        self.check()?;
        Ok("A draft text message was opened. It has not been sent.".to_string())
    }

    fn set_alarm(&self, hour: u32, minute: u32, label: &str) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(format!("set_alarm:{hour}:{minute}:{label}"));
        self.check()?;
        Ok(format!("An alarm was set for {hour}:{minute:02}."))
    }

    fn set_reminder(
        &self,
        title: &str,
        start_epoch_ms: i64,
        notes: &str,
    ) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(format!("set_reminder:{title}:{start_epoch_ms}:{notes}"));
        self.check()?;
        Ok(format!("A reminder was added: {title}."))
    }

    fn open_app(&self, target: &str) -> Result<String, String> {
        self.calls.borrow_mut().push(format!("open_app:{target}"));
        self.check()?;
        if !target.starts_with("http") {
            if let Some(sentence) = &self.open_fail_with {
                return Err(sentence.clone());
            }
        }
        Ok(format!("Opening {target} was requested."))
    }

    fn foreground_package(&self) -> Result<Option<String>, String> {
        self.check()?;
        Ok(self.foreground.borrow().clone())
    }

    fn phone_time(&self) -> Result<PhoneTime, String> {
        self.check()?;
        Ok(PhoneTime {
            // 2026-12-20 15:04:00 UTC.
            epoch_ms: 1_797_779_040_000,
            offset_minutes: -300,
            zone: "America/New_York".to_string(),
        })
    }

    fn location(&self) -> Result<ApproxLocation, String> {
        self.check()?;
        Ok(ApproxLocation {
            lat: 38.0406,
            lon: -85.4946,
            label: "Mount Washington, Kentucky".to_string(),
        })
    }
}
