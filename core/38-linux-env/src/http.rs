//! The HTTP road: one Fetcher trait the manager runs
//! on, with the production implementation over ureq
//! (the same client the rest of the build uses, TLS
//! through rustls). Tests hand the manager a fake, so
//! no test ever touches the network.
//!
//! Timeouts are the original's: 20 seconds to connect,
//! 60 seconds to read, both from the config.

use std::io::Read;
use std::path::Path;
use std::time::Instant;

use sha2::{Digest, Sha256};

/// One repository fetch surface.
pub trait Fetcher: Send + Sync {
    /// Fetch a whole URL as text (the package index).
    fn fetch_text(&self, url: &str) -> Result<String, String>;
    /// Probe one URL with a HEAD request: the elapsed
    /// milliseconds when it answered successfully,
    /// None on any failure.
    fn probe_ms(&self, url: &str) -> Option<u64>;
    /// Stream a URL to `dest`, hashing the bytes as
    /// they land. Returns the byte count and the
    /// SHA-256 of what was written. Progress is
    /// reported as (downloaded, total when the server
    /// named one) at most every 100 ms of wall time,
    /// and once at the end, the original's cadence.
    fn download(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<(u64, String), String>;
}

/// The production fetcher: a ureq agent with the
/// config's timeouts.
pub struct UreqFetcher {
    agent: ureq::Agent,
}

impl UreqFetcher {
    /// Build the agent from the config's timeouts.
    pub fn new(connect_timeout_ms: u64, read_timeout_ms: u64) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_millis(connect_timeout_ms))
            .timeout_read(std::time::Duration::from_millis(read_timeout_ms))
            .build();
        Self { agent }
    }
}

impl Fetcher for UreqFetcher {
    fn fetch_text(&self, url: &str) -> Result<String, String> {
        let response = self
            .agent
            .get(url)
            .call()
            .map_err(|e| format!("HTTP fetch failed for the repository index: {e}"))?;
        response
            .into_string()
            .map_err(|e| format!("Reading the repository index failed: {e}"))
    }

    fn probe_ms(&self, url: &str) -> Option<u64> {
        let started = Instant::now();
        match self.agent.head(url).call() {
            Ok(_) => Some(started.elapsed().as_millis() as u64),
            Err(_) => None,
        }
    }

    fn download(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<(u64, String), String> {
        let response = self
            .agent
            .get(url)
            .call()
            .map_err(|e| format!("Download failed: {e}"))?;
        let total: Option<u64> = response
            .header("Content-Length")
            .and_then(|v| v.parse().ok());
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create the download folder: {e}"))?;
        }
        let mut file = std::fs::File::create(dest)
            .map_err(|e| format!("Could not create the download file: {e}"))?;
        let mut reader = response.into_reader();
        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let mut last_report = Instant::now();
        on_progress(0, total);
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("Download failed while reading: {e}"))?;
            if n == 0 {
                break;
            }
            use std::io::Write;
            file.write_all(&buf[..n])
                .map_err(|e| format!("Download failed while writing: {e}"))?;
            hasher.update(&buf[..n]);
            downloaded += n as u64;
            if last_report.elapsed().as_millis() >= 100 {
                on_progress(downloaded, total);
                last_report = Instant::now();
            }
        }
        on_progress(downloaded, total);
        let digest = hasher.finalize();
        Ok((downloaded, hex(&digest)))
    }
}

/// Lowercase hex for a digest, the shape index
/// checksums are spelled in.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_spells_lowercase() {
        assert_eq!(hex(&[0xab, 0x0c, 0xff]), "ab0cff");
    }
}
