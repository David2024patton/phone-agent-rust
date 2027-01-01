//! Where package files come from: the port of the
//! original's PackageMirrors. The package index,
//! with every file's SHA-256, is always read from
//! Termux's own hosts, so a mirror can only make a
//! download faster: anything it serves that does not
//! match the official checksum is thrown away and
//! fetched from the next host.
//!
//! Ranking probes every host at once for the small
//! Release file, quickest first, and keeps the
//! official hosts as the last resort even when the
//! probe could not reach them. A ranking is kept for
//! the config's TTL (the original's six hours).

use crate::config::LinuxEnvConfig;
use crate::http::Fetcher;
use crate::index::probe_url;

/// One cached ranking.
#[derive(Debug, Clone)]
pub struct MirrorRank {
    /// Every host that answered, quickest first, with
    /// the official hosts appended as the last resort.
    pub order: Vec<String>,
    /// When the ranking was probed, in wall-clock
    /// milliseconds.
    pub ranked_at_ms: u64,
}

/// Rank the download hosts: official and mirror hosts
/// probed in parallel, reachable ones quickest first,
/// official hosts appended as the last resort. When
/// nothing answers, the order is the official hosts
/// alone (a download then simply tries them in turn).
pub fn rank_hosts(fetcher: &dyn Fetcher, config: &LinuxEnvConfig, now_ms: u64) -> MirrorRank {
    let all: Vec<String> = config
        .official_hosts
        .iter()
        .chain(&config.mirror_hosts)
        .cloned()
        .collect();
    let mut timings: Vec<(String, u64)> = Vec::new();
    if !all.is_empty() {
        let results: Vec<(String, Option<u64>)> = std::thread::scope(|scope| {
            let handles: Vec<_> = all
                .iter()
                .map(|base| {
                    scope.spawn(|| {
                        let ms = fetcher.probe_ms(&probe_url(base));
                        (base.clone(), ms)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_else(|_| (String::new(), None)))
                .filter(|(base, _)| !base.is_empty())
                .collect()
        });
        timings = results
            .into_iter()
            .filter_map(|(base, ms)| ms.map(|ms| (base, ms)))
            .collect();
        timings.sort_by_key(|(_, ms)| *ms);
    }
    let mut order: Vec<String> = timings.into_iter().map(|(base, _)| base).collect();
    for official in &config.official_hosts {
        if !order.contains(official) {
            order.push(official.clone());
        }
    }
    MirrorRank {
        order,
        ranked_at_ms: now_ms,
    }
}

/// True when a cached ranking is still inside its
/// TTL.
pub fn rank_is_fresh(rank: &MirrorRank, config: &LinuxEnvConfig, now_ms: u64) -> bool {
    now_ms.saturating_sub(rank.ranked_at_ms) < config.rank_ttl_ms && !rank.order.is_empty()
}

/// Wall-clock milliseconds now, the clock rankings
/// are stamped with.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::Mutex;

    struct FakeFetcher {
        probes: Mutex<HashMap<String, Option<u64>>>,
    }

    impl Fetcher for FakeFetcher {
        fn fetch_text(&self, _url: &str) -> Result<String, String> {
            Err("not used".to_owned())
        }
        fn probe_ms(&self, url: &str) -> Option<u64> {
            self.probes.lock().unwrap().get(url).copied().flatten()
        }
        fn download(
            &self,
            _url: &str,
            _dest: &Path,
            _on_progress: &mut dyn FnMut(u64, Option<u64>),
        ) -> Result<(u64, String), String> {
            Err("not used".to_owned())
        }
    }

    #[test]
    fn ranking_is_quickest_first_with_officials_last_resort() {
        let config = LinuxEnvConfig {
            official_hosts: vec!["https://off1".to_owned(), "https://off2".to_owned()],
            mirror_hosts: vec!["https://m1".to_owned(), "https://m2".to_owned()],
            ..LinuxEnvConfig::default()
        };
        let mut probes = HashMap::new();
        probes.insert("https://off1/dists/stable/Release".to_owned(), Some(300));
        probes.insert("https://off2/dists/stable/Release".to_owned(), None);
        probes.insert("https://m1/dists/stable/Release".to_owned(), Some(50));
        probes.insert("https://m2/dists/stable/Release".to_owned(), Some(120));
        let fetcher = FakeFetcher {
            probes: Mutex::new(probes),
        };
        let rank = rank_hosts(&fetcher, &config, 1_000);
        assert_eq!(
            rank.order,
            ["https://m1", "https://m2", "https://off1", "https://off2"]
        );
        assert!(rank_is_fresh(&rank, &config, 1_000));
        assert!(!rank_is_fresh(
            &rank,
            &config,
            1_000 + config.rank_ttl_ms + 1
        ));
    }
}
