//! The per-turn search source budget: the
//! SearchSourceBudget equivalent the research nudges
//! and hidden notes read.
//!
//! One budget lives for one chat turn. It is built
//! from the turn's search depth and the depth's
//! minimum reads (both named settings in 01-config,
//! handed in through ToolsConfig), and it is shared
//! by the two tools that bring sources in:
//! web_search claims every result URL it returns, and
//! read_url (ours' web_fetch equivalent) claims every
//! page it actually reads.
//!
//! Counting, matching the original's SearchBudget:
//! `used` is the number of distinct result URLs
//! claimed this turn; `pages_read` is the number of
//! distinct pages actually read. A search result
//! counts as a read of its passage, so claiming a
//! search result claims both. Claiming the same URL
//! twice counts once.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use crate::config::ToolsConfig;

/// The shared handle the registry and the tools pass
/// around: one budget per turn, behind one lock.
pub type SharedSearchBudget = Arc<Mutex<SearchSourceBudget>>;

/// One turn's source budget.
#[derive(Debug, Clone)]
pub struct SearchSourceBudget {
    /// The turn's search depth word, normalized by
    /// 01-config ("instant", "deep", "deep_research",
    /// or "max_research").
    depth: String,
    /// Pages this depth must read before the answer.
    min_reads: u64,
    /// Distinct result URLs claimed this turn.
    claimed: HashSet<String>,
    /// Distinct pages read this turn.
    read: HashSet<String>,
}

impl SearchSourceBudget {
    /// Build a budget for one turn from the tools
    /// config: the depth word and the minimum reads
    /// the depth's named setting carries.
    pub fn from_config(config: &ToolsConfig) -> Self {
        Self {
            depth: config.search_depth.clone(),
            min_reads: config.min_reads_for_depth(),
            claimed: HashSet::new(),
            read: HashSet::new(),
        }
    }

    /// Build a budget directly, for tests and for
    /// consumers that already resolved the minimum.
    pub fn new(depth: &str, min_reads: u64) -> Self {
        Self {
            depth: depth.to_owned(),
            min_reads,
            claimed: HashSet::new(),
            read: HashSet::new(),
        }
    }

    /// The turn's search depth word.
    pub fn depth(&self) -> &str {
        &self.depth
    }

    /// Pages this depth must read before the answer.
    pub fn min_reads(&self) -> u64 {
        self.min_reads
    }

    /// Distinct result URLs claimed this turn.
    pub fn used(&self) -> u64 {
        self.claimed.len() as u64
    }

    /// Distinct pages read this turn.
    pub fn pages_read(&self) -> u64 {
        self.read.len() as u64
    }

    /// Claim one search result URL: it counts toward
    /// `used`, and its returned passage counts toward
    /// `pages_read`. Empty URLs claim nothing.
    pub fn claim_search_result(&mut self, url: &str) {
        let url = url.trim();
        if url.is_empty() {
            return;
        }
        self.claimed.insert(url.to_owned());
        self.read.insert(url.to_owned());
    }

    /// Claim one page actually read (a web_fetch /
    /// read_url fetch that returned content): it
    /// counts toward `pages_read`, and toward `used`
    /// as a claimed source. Empty URLs claim nothing.
    pub fn claim_read(&mut self, url: &str) {
        let url = url.trim();
        if url.is_empty() {
            return;
        }
        self.claimed.insert(url.to_owned());
        self.read.insert(url.to_owned());
    }

    /// True when this turn still owes reading: a
    /// minimum is set, at least one source was
    /// claimed, and fewer pages were read than the
    /// minimum. The exact trigger the hidden research
    /// note and the research nudge share.
    pub fn owes_reading(&self) -> bool {
        self.min_reads > 0 && self.used() > 0 && self.pages_read() < self.min_reads
    }

    /// The counters as one JSON object, the shape the
    /// registry hands the agent loop and the shape the
    /// diag line prints.
    pub fn snapshot(&self) -> serde_json::Value {
        serde_json::json!({
            "depth": self.depth,
            "min_reads": self.min_reads,
            "used": self.used(),
            "pages_read": self.pages_read(),
        })
    }
}

/// Wrap a fresh budget for one turn in its shared
/// handle.
pub fn shared_budget(config: &ToolsConfig) -> SharedSearchBudget {
    Arc::new(Mutex::new(SearchSourceBudget::from_config(config)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_urls_count_once() {
        let mut b = SearchSourceBudget::new("deep_research", 5);
        b.claim_search_result("https://a.example/1");
        b.claim_search_result("https://a.example/1");
        b.claim_search_result("https://b.example/2");
        assert_eq!(b.used(), 2);
        assert_eq!(b.pages_read(), 2);
    }

    #[test]
    fn reads_count_distinct_pages() {
        let mut b = SearchSourceBudget::new("deep", 2);
        b.claim_read("https://a.example/1");
        b.claim_read("https://a.example/1");
        b.claim_read("https://a.example/2");
        assert_eq!(b.pages_read(), 2);
        assert_eq!(b.used(), 2);
        assert!(!b.owes_reading());
    }

    #[test]
    fn owes_reading_needs_a_minimum_and_a_claim() {
        let mut b = SearchSourceBudget::new("deep_research", 5);
        assert!(!b.owes_reading(), "nothing claimed yet");
        b.claim_search_result("https://a.example/1");
        assert!(b.owes_reading(), "1 of 5 read");
        let mut instant = SearchSourceBudget::new("instant", 0);
        instant.claim_search_result("https://a.example/1");
        assert!(!instant.owes_reading(), "no minimum, no debt");
    }

    #[test]
    fn empty_urls_claim_nothing() {
        let mut b = SearchSourceBudget::new("deep", 2);
        b.claim_search_result("");
        b.claim_read("   ");
        assert_eq!(b.used(), 0);
        assert_eq!(b.pages_read(), 0);
    }

    #[test]
    fn config_builds_the_depth_minimum() {
        let mut config = ToolsConfig::default();
        config.search_depth = "max_research".to_owned();
        let b = SearchSourceBudget::from_config(&config);
        assert_eq!(b.depth(), "max_research");
        assert_eq!(b.min_reads(), 8);
        let snap = b.snapshot();
        assert_eq!(snap["depth"], "max_research");
        assert_eq!(snap["min_reads"], 8);
        assert_eq!(snap["used"], 0);
        assert_eq!(snap["pages_read"], 0);
    }
}
