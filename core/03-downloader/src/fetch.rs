//! The small text fetch: the version feed read.
//!
//! `fetch_text` ports `Updater.fetchText`. Unlike the byte
//! transfer in `crate::transfer`, it follows its own redirect
//! loop and reads the whole body into a string.

use std::io::Read;

use pa_config::Settings;

use crate::error::DlError;
use crate::transfer::is_redirect;
use crate::transport::Transport;

/// Fetch a small text body, porting `Updater.fetchText`.
///
/// Redirects are followed by hand, up to `settings.max_redirects`
/// hops. A non-200 final status is [`DlError::Http`]. The body is
/// read fully and decoded as UTF-8, lossy where the bytes are not
/// valid UTF-8. Use a transport built with the update timeouts
/// ([`crate::UreqTransport::new_update`]), as the Java's fetchText
/// connections carried the update timeouts.
///
/// # Errors
///
/// Returns [`DlError::TooManyRedirects`] when the redirect budget
/// runs out, [`DlError::Http`] for a non-200 status, and
/// [`DlError::Transport`] or [`DlError::Io`] for transfer
/// failures.
pub fn fetch_text(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
) -> Result<String, DlError> {
    let mut current_url = url.to_string();
    for _ in 0..settings.max_redirects {
        let mut resp = transport.get(&current_url, None)?;
        if is_redirect(resp.status) {
            if let Some(location) = resp.location.clone() {
                current_url = location;
                continue;
            }
        }
        if resp.status != 200 {
            return Err(DlError::Http(resp.status));
        }
        let mut bytes = Vec::new();
        resp.body.read_to_end(&mut bytes)?;
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    Err(DlError::TooManyRedirects)
}
