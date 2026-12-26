//! Module 08-tools-chat: the chat tools family.
//!
//! Twelve small tools the agent loop can call in chat:
//! read only calculators and date math, guarded network reads,
//! draft intents that open the phone apps unsent, phone reads,
//! world acting intents, and one sensitive location read.
//! The crate is transport free: the shell passes plain config
//! values in and owns the real network and Android intents
//! behind the Net and IntentHost seams.

pub mod calculate;
pub mod config;
pub mod contract;
pub mod datetime;
pub mod foreground_verify;
pub mod grammar;
pub mod host;
pub mod intents;
pub mod net;
pub mod read_url;
pub mod render_html;
pub mod search_budget;
pub mod text_extract;
pub mod tools;
pub mod url_guard;
pub mod web_search;

#[cfg(test)]
mod test_support;

pub use config::ToolsConfig;
pub use contract::{is_chat_tool, spec_for, ToolSpec, TOOL_FAMILY, TOOL_SPECS};
pub use foreground_verify::{expected_package, judge as judge_foreground, Foreground, Verdict};
pub use grammar::{build_gbnf, parse_call_envelope, EnvelopeParse};
pub use host::{ApproxLocation, IntentHost, PhoneTime};
pub use net::{FetchReply, Net};
pub use search_budget::{shared_budget, SearchSourceBudget, SharedSearchBudget};
pub use tools::{run_tool, run_tool_with_budget, tool_definitions, ChatToolOutcome};
pub use url_guard::{check_url, is_public_ip};
