//! The shared manager: one process-wide
//! LinuxEnvManager, rebuilt when the mapped config
//! changes (a settings edit, a fresh setup).
//!
//! Part A left two shapes behind: the doors shared a
//! process-wide manager in the shell, while the tool
//! seam built a fresh manager per call, so its index
//! cache lived for one call and two install locks
//! existed in one process. Part B settles it here:
//! the cell lives in this crate, every consumer (the
//! doors through the shell, the package tools, the
//! runners) holds the same manager, and installs
//! serialize on the one lock the manager carries.

use std::sync::{Arc, Mutex, OnceLock};

use crate::config::LinuxEnvConfig;
use crate::http::UreqFetcher;
use crate::manager::LinuxEnvManager;

/// The cell: the config the held manager was built
/// from, and the manager itself.
type ManagerCell = Mutex<Option<(LinuxEnvConfig, Arc<LinuxEnvManager>)>>;

/// The process-wide manager for `config`, built on
/// first use and rebuilt when the config changes.
pub fn shared_manager(config: &LinuxEnvConfig) -> Arc<LinuxEnvManager> {
    static MANAGER: OnceLock<ManagerCell> = OnceLock::new();
    let cell = MANAGER.get_or_init(|| Mutex::new(None));
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((held, manager)) = &*guard {
        if held == config {
            return manager.clone();
        }
    }
    let fetcher = Arc::new(UreqFetcher::new(
        config.connect_timeout_ms,
        config.read_timeout_ms,
    ));
    let manager = Arc::new(LinuxEnvManager::new(config.clone(), fetcher));
    *guard = Some((config.clone(), manager.clone()));
    manager
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_config_shares_one_manager() {
        let config = LinuxEnvConfig::default();
        let one = shared_manager(&config);
        let two = shared_manager(&config);
        assert!(Arc::ptr_eq(&one, &two));
        let mut other = config.clone();
        other.tmp_root = "/data/local/tmp/other".to_owned();
        let three = shared_manager(&other);
        assert!(!Arc::ptr_eq(&one, &three));
    }
}
