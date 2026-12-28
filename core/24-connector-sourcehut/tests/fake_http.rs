//! A fake `Http` for the read tool, health, and auth tests:
//! it hands back one canned body (or one canned failure) and
//! remembers the last URL, bearer, and body it was asked for.

use std::cell::RefCell;

use pa_connector_sourcehut::Http;

pub struct FakeHttp {
    pub body: String,
    pub error: Option<String>,
    pub last_url: RefCell<Option<String>>,
    pub last_bearer: RefCell<Option<String>>,
    pub last_body: RefCell<Option<String>>,
}

impl FakeHttp {
    pub fn with_body(body: &str) -> Self {
        FakeHttp {
            body: body.to_string(),
            error: None,
            last_url: RefCell::new(None),
            last_bearer: RefCell::new(None),
            last_body: RefCell::new(None),
        }
    }

    pub fn with_error(error: &str) -> Self {
        FakeHttp {
            body: String::new(),
            error: Some(error.to_string()),
            last_url: RefCell::new(None),
            last_bearer: RefCell::new(None),
            last_body: RefCell::new(None),
        }
    }

    pub fn url(&self) -> String {
        self.last_url.borrow().clone().unwrap_or_default()
    }

    pub fn bearer(&self) -> String {
        self.last_bearer.borrow().clone().unwrap_or_default()
    }

    pub fn sent_body(&self) -> String {
        self.last_body.borrow().clone().unwrap_or_default()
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

    fn post_json(&self, url: &str, bearer: Option<&str>, body: &str) -> Result<String, String> {
        *self.last_url.borrow_mut() = Some(url.to_string());
        *self.last_bearer.borrow_mut() = bearer.map(str::to_string);
        *self.last_body.borrow_mut() = Some(body.to_string());
        match &self.error {
            Some(err) => Err(err.clone()),
            None => Ok(self.body.clone()),
        }
    }
}
