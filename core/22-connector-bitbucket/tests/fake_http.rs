//! A fake `Http` for the read tool and health tests: it
//! hands back one canned body (or one canned failure) and
//! remembers the last URL it was asked for and how the call
//! authenticated, so tests can prove the Basic pair was used
//! and the bearer path was not.

use std::cell::RefCell;

use pa_connector_bitbucket::Http;

pub struct FakeHttp {
    pub body: String,
    pub error: Option<String>,
    pub last_url: RefCell<Option<String>>,
    pub last_basic_user: RefCell<Option<String>>,
    pub last_bearer: RefCell<Option<String>>,
}

impl FakeHttp {
    pub fn with_body(body: &str) -> Self {
        FakeHttp {
            body: body.to_string(),
            error: None,
            last_url: RefCell::new(None),
            last_basic_user: RefCell::new(None),
            last_bearer: RefCell::new(None),
        }
    }

    pub fn with_error(error: &str) -> Self {
        FakeHttp {
            body: String::new(),
            error: Some(error.to_string()),
            last_url: RefCell::new(None),
            last_basic_user: RefCell::new(None),
            last_bearer: RefCell::new(None),
        }
    }

    pub fn url(&self) -> String {
        self.last_url.borrow().clone().unwrap_or_default()
    }

    pub fn basic_user(&self) -> String {
        self.last_basic_user.borrow().clone().unwrap_or_default()
    }

    pub fn used_bearer(&self) -> bool {
        self.last_bearer.borrow().is_some()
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

    fn get_basic(&self, url: &str, user: &str, _pass: &str) -> Result<String, String> {
        *self.last_url.borrow_mut() = Some(url.to_string());
        *self.last_basic_user.borrow_mut() = Some(user.to_string());
        match &self.error {
            Some(err) => Err(err.clone()),
            None => Ok(self.body.clone()),
        }
    }
}
