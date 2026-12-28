//! A fake `Http` for the read tool and health tests: it hands
//! back one canned body for GET and one for POST (or one
//! canned failure for both), and remembers the last URLs, the
//! last credentials it was handed, and the last POST body.
//!
//! It records the credentials only so tests can prove the
//! crate passes the token to the transport as the Basic
//! password and never prints it. The fake values are fake.

use std::cell::RefCell;

use pa_connector_azuredevops::Http;

#[allow(dead_code)]
pub struct FakeHttp {
    pub get_body: String,
    pub post_body: String,
    pub error: Option<String>,
    pub last_get_url: RefCell<Option<String>>,
    pub last_post_url: RefCell<Option<String>>,
    pub last_post_body: RefCell<Option<String>>,
    pub last_user: RefCell<Option<String>>,
    pub last_pass: RefCell<Option<String>>,
}

#[allow(dead_code)]
impl FakeHttp {
    pub fn with_get_body(body: &str) -> Self {
        FakeHttp {
            get_body: body.to_string(),
            post_body: String::new(),
            error: None,
            last_get_url: RefCell::new(None),
            last_post_url: RefCell::new(None),
            last_post_body: RefCell::new(None),
            last_user: RefCell::new(None),
            last_pass: RefCell::new(None),
        }
    }

    pub fn with_bodies(get_body: &str, post_body: &str) -> Self {
        FakeHttp {
            post_body: post_body.to_string(),
            ..FakeHttp::with_get_body(get_body)
        }
    }

    pub fn with_error(error: &str) -> Self {
        FakeHttp {
            error: Some(error.to_string()),
            ..FakeHttp::with_get_body("")
        }
    }

    pub fn get_url(&self) -> String {
        self.last_get_url.borrow().clone().unwrap_or_default()
    }

    pub fn post_url(&self) -> String {
        self.last_post_url.borrow().clone().unwrap_or_default()
    }

    pub fn post_body(&self) -> String {
        self.last_post_body.borrow().clone().unwrap_or_default()
    }
}

#[allow(dead_code)]
impl Http for FakeHttp {
    fn get_basic(&self, url: &str, user: &str, pass: &str) -> Result<String, String> {
        *self.last_get_url.borrow_mut() = Some(url.to_string());
        *self.last_user.borrow_mut() = Some(user.to_string());
        *self.last_pass.borrow_mut() = Some(pass.to_string());
        match &self.error {
            Some(err) => Err(err.clone()),
            None => Ok(self.get_body.clone()),
        }
    }

    fn post_json(&self, url: &str, user: &str, pass: &str, body: &str) -> Result<String, String> {
        *self.last_post_url.borrow_mut() = Some(url.to_string());
        *self.last_post_body.borrow_mut() = Some(body.to_string());
        *self.last_user.borrow_mut() = Some(user.to_string());
        *self.last_pass.borrow_mut() = Some(pass.to_string());
        match &self.error {
            Some(err) => Err(err.clone()),
            None => Ok(self.post_body.clone()),
        }
    }
}
