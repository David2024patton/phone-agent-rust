//! Live proof for the chat tools network paths.
//!
//! Runs read_url against https://example.com and web_search
//! for a plain query through the shipped code paths, with a
//! ureq backed Net, and prints both outcomes. The coordinator
//! runs this by hand; it is not part of the test suite.
//!
//! Run with: cargo run -p pa-tools-chat --example live_proof

use std::io::Read;
use std::net::{IpAddr, ToSocketAddrs};
use std::time::Duration;

use pa_tools_chat::{
    run_tool, ApproxLocation, FetchReply, IntentHost, Net, PhoneTime, ToolsConfig,
};

struct UreqNet {
    agent: ureq::Agent,
}

impl Net for UreqNet {
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, String> {
        let addrs = (host, 443)
            .to_socket_addrs()
            .map_err(|err| format!("resolve failed: {err}"))?;
        Ok(addrs.map(|addr| addr.ip()).collect())
    }

    fn fetch(&self, url: &str, timeout_ms: u64) -> Result<FetchReply, String> {
        let request = self
            .agent
            .get(url)
            .timeout(Duration::from_millis(timeout_ms));
        let response = match request.call() {
            Ok(response) => response,
            Err(ureq::Error::Status(_code, response)) => response,
            Err(err) => return Err(format!("fetch failed: {err}")),
        };
        let status = response.status();
        let location = response.header("Location").map(|s| s.to_string());
        let content_type = response.header("Content-Type").unwrap_or("").to_string();
        let mut body = Vec::new();
        response
            .into_reader()
            .take(2_000_000)
            .read_to_end(&mut body)
            .map_err(|err| format!("read failed: {err}"))?;
        Ok(FetchReply {
            status,
            location,
            content_type,
            body,
        })
    }
}

/// A host that only reads the clock; the live proof runs no
/// intent tools.
struct ClockOnlyHost;

impl IntentHost for ClockOnlyHost {
    fn draft_email(&self, _to: &str, _subject: &str, _body: &str) -> Result<String, String> {
        Err("Not available in the live proof.".to_string())
    }

    fn draft_sms(&self, _to: &str, _body: &str) -> Result<String, String> {
        Err("Not available in the live proof.".to_string())
    }

    fn set_alarm(&self, _hour: u32, _minute: u32, _label: &str) -> Result<String, String> {
        Err("Not available in the live proof.".to_string())
    }

    fn set_reminder(
        &self,
        _title: &str,
        _start_epoch_ms: i64,
        _notes: &str,
    ) -> Result<String, String> {
        Err("Not available in the live proof.".to_string())
    }

    fn open_app(&self, _target: &str) -> Result<String, String> {
        Err("Not available in the live proof.".to_string())
    }

    fn foreground_package(&self) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn phone_time(&self) -> Result<PhoneTime, String> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|err| format!("clock failed: {err}"))?;
        Ok(PhoneTime {
            epoch_ms: now.as_millis() as i64,
            offset_minutes: 0,
            zone: "UTC".to_string(),
        })
    }

    fn location(&self) -> Result<ApproxLocation, String> {
        Err("Not available in the live proof.".to_string())
    }
}

fn main() {
    let net = UreqNet {
        agent: ureq::AgentBuilder::new().redirects(0).build(),
    };
    let host = ClockOnlyHost;
    let config = ToolsConfig::default();

    let page = run_tool(
        "read_url",
        &serde_json::json!({"url": "https://example.com", "source": "user_words"}),
        &config,
        &net,
        &host,
    );
    println!("read_url proof={} error={}", page.proof, page.is_error);
    println!("{}", page.text);

    let search = run_tool(
        "web_search",
        &serde_json::json!({"query": "example domain documentation", "source": "user_words"}),
        &config,
        &net,
        &host,
    );
    println!(
        "\nweb_search proof={} error={}",
        search.proof, search.is_error
    );
    println!("{}", search.text);
}
