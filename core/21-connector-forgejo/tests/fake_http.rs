//! A fake `Http` for the read tool, auth, and health tests:
//! it hands back one canned body (or one canned failure) and
//! remembers the last URL and form fields it was asked for.
//!
//! Each test file uses a different subset of the helpers, so
//! unused ones are allowed here rather than split apart.

// Different test files use different subsets of the helpers.
#![allow(dead_code)]

use std::cell::RefCell;

use pa_connector_forgejo::Http;

pub struct FakeHttp {
    pub body: String,
    pub error: Option<String>,
    pub last_url: RefCell<Option<String>>,
    pub last_bearer: RefCell<Option<String>>,
    pub last_post_url: RefCell<Option<String>>,
    pub last_fields: RefCell<Vec<(String, String)>>,
}

impl FakeHttp {
    pub fn with_body(body: &str) -> Self {
        FakeHttp {
            body: body.to_string(),
            error: None,
            last_url: RefCell::new(None),
            last_bearer: RefCell::new(None),
            last_post_url: RefCell::new(None),
            last_fields: RefCell::new(Vec::new()),
        }
    }

    pub fn with_error(error: &str) -> Self {
        FakeHttp {
            body: String::new(),
            error: Some(error.to_string()),
            last_url: RefCell::new(None),
            last_bearer: RefCell::new(None),
            last_post_url: RefCell::new(None),
            last_fields: RefCell::new(Vec::new()),
        }
    }

    pub fn url(&self) -> String {
        self.last_url.borrow().clone().unwrap_or_default()
    }

    pub fn post_url(&self) -> String {
        self.last_post_url.borrow().clone().unwrap_or_default()
    }

    pub fn fields(&self) -> Vec<(String, String)> {
        self.last_fields.borrow().clone()
    }
}

impl Http for FakeHttp {
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<String, String> {
        *self.last_url.borrow_mut() = Some(url.to_string());
        *self.last_bearer.borrow_mut() = bearer.map(str::to_string);
        match &self.error {
            Some(err) => Err(err.clone()),
            None => Ok(self.body.clone()),
        }
    }

    fn post_form(&self, url: &str, fields: &[(String, String)]) -> Result<String, String> {
        *self.last_post_url.borrow_mut() = Some(url.to_string());
        *self.last_fields.borrow_mut() = fields.to_vec();
        match &self.error {
            Some(err) => Err(err.clone()),
            None => Ok(self.body.clone()),
        }
    }
}
