//! A scripted fake `Http` for the write tool tests: it
//! answers per (method, URL) fixtures in the shapes the
//! GitHub API documents, records every call it receives
//! (method, URL, and body), and answers a 404 failure for
//! anything with no fixture, which is how the tests model
//! a file or branch that is not there.

use std::cell::RefCell;
use std::collections::HashMap;

use pa_connector_github::Http;
use serde_json::Value;

/// One recorded call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedCall {
    /// The HTTP method word: GET, POST, PUT, or DELETE.
    pub method: String,
    /// The full URL that was called.
    pub url: String,
    /// The request body as JSON text, empty for GET.
    pub body: String,
}

pub struct ScriptedHttp {
    replies: HashMap<(String, String), Result<String, String>>,
    pub calls: RefCell<Vec<RecordedCall>>,
}

impl Default for ScriptedHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl ScriptedHttp {
    pub fn new() -> Self {
        ScriptedHttp {
            replies: HashMap::new(),
            calls: RefCell::new(Vec::new()),
        }
    }

    /// Answer `method url` with a success body.
    pub fn on(&mut self, method: &str, url: &str, body: &str) -> &mut Self {
        self.replies
            .insert((method.to_string(), url.to_string()), Ok(body.to_string()));
        self
    }

    /// Answer `method url` with a failure message.
    pub fn on_error(&mut self, method: &str, url: &str, error: &str) -> &mut Self {
        self.replies.insert(
            (method.to_string(), url.to_string()),
            Err(error.to_string()),
        );
        self
    }

    /// Every recorded call, in order.
    pub fn calls(&self) -> Vec<RecordedCall> {
        self.calls.borrow().clone()
    }

    /// How many write calls (POST, PUT, DELETE) were made.
    pub fn write_call_count(&self) -> usize {
        self.calls
            .borrow()
            .iter()
            .filter(|call| call.method != "GET")
            .count()
    }

    fn respond(&self, method: &str, url: &str, body: String) -> Result<String, String> {
        self.calls.borrow_mut().push(RecordedCall {
            method: method.to_string(),
            url: url.to_string(),
            body,
        });
        match self.replies.get(&(method.to_string(), url.to_string())) {
            Some(reply) => reply.clone(),
            None => Err(format!("404 Not Found: no fixture for {method} {url}")),
        }
    }
}

impl Http for ScriptedHttp {
    fn get(&self, url: &str, _bearer: Option<&str>) -> Result<String, String> {
        self.respond("GET", url, String::new())
    }

    fn post_form(&self, url: &str, _fields: &[(String, String)]) -> Result<String, String> {
        self.respond("POST", url, String::new())
    }

    fn post_json(&self, url: &str, _bearer: Option<&str>, body: &Value) -> Result<String, String> {
        self.respond("POST", url, body.to_string())
    }

    fn put_json(&self, url: &str, _bearer: Option<&str>, body: &Value) -> Result<String, String> {
        self.respond("PUT", url, body.to_string())
    }

    fn delete_json(
        &self,
        url: &str,
        _bearer: Option<&str>,
        body: &Value,
    ) -> Result<String, String> {
        self.respond("DELETE", url, body.to_string())
    }
}
