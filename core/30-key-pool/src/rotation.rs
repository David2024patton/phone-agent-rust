//! Rotation state and the rotation decision, mirroring the
//! original's `RotatingKeyProvider`.
//!
//! Rotation is per request. Each provider carries a cursor
//! that advances by one on every request when its pool's
//! rotate switch is on; the request starts at
//! `cursor mod enabled_count` and its attempts walk forward
//! from there, wrapping. With rotate off, every request
//! starts at the first enabled key.
//!
//! A failure advances to the next key only before any reply
//! text exists (the shell enforces that half: it rotates on
//! an HTTP failure, which arrives before the stream opens)
//! and only when the failure says the key itself was refused
//! or spent: HTTP 401, 402, 403, or 429, or an error code
//! naming a rate limit or an exhausted quota.

use std::collections::HashMap;
use std::sync::Mutex;

/// Beacon pulse event names for the rotation steps. Names
/// only: an event never carries a key value, label, or id.
pub const EVENT_ROTATE_ADVANCE: &str = "key_pool_rotate_advance";
/// Beacon pulse event name for a pool running out of keys.
pub const EVENT_POOL_EXHAUSTED: &str = "key_pool_exhausted";
/// Beacon pulse event name for a pool whose keys are all off.
pub const EVENT_NONE_ENABLED: &str = "key_pool_none_enabled";

/// The door error codes that mean the key was refused or
/// spent, from the original's RotatingKeyProvider set.
const ROTATABLE_ERROR_CODES: [&str; 6] = [
    "rate_limit_exceeded",
    "rate_limit_error",
    "insufficient_quota",
    "quota_exceeded",
    "resource_exhausted",
    "credit_balance_too_low",
];

/// Whether a failure with this HTTP status and error code
/// word may advance to the next key in the pool.
///
/// The code word may be the door's own code (the original's
/// set above) or our core classifier's word for the same
/// facts: `quota` is our classifier's quota-exhaustion code,
/// raised from the door's body markers under any status.
pub fn can_rotate(status: u16, error_code: &str) -> bool {
    if matches!(status, 401 | 402 | 403 | 429) {
        return true;
    }
    let code = error_code.to_ascii_lowercase();
    ROTATABLE_ERROR_CODES.contains(&code.as_str()) || code == "quota"
}

/// Per-provider rotation cursors, one counter per provider
/// record id. The counter only ever moves forward; the start
/// index is the counter modulo the enabled key count at
/// request time, exactly the original's AtomicLong cursor.
#[derive(Debug, Default)]
pub struct RotationCursors {
    counters: Mutex<HashMap<String, u64>>,
}

impl RotationCursors {
    /// An empty cursor set.
    pub fn new() -> Self {
        RotationCursors {
            counters: Mutex::new(HashMap::new()),
        }
    }

    /// The start index for one request from `provider_id`
    /// with `enabled_count` enabled keys. When `rotate` is
    /// on, the provider's cursor is read and advanced, so the
    /// next request starts one key later. When off, the start
    /// is always 0 and the cursor is untouched. An empty pool
    /// starts at 0.
    pub fn start_index(&self, provider_id: &str, enabled_count: usize, rotate: bool) -> usize {
        if enabled_count == 0 || !rotate {
            return 0;
        }
        let mut guard = match self.counters.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let counter = guard.entry(provider_id.to_owned()).or_insert(0);
        let start = (*counter % enabled_count as u64) as usize;
        *counter = counter.wrapping_add(1);
        start
    }

    /// The attempt order for one request: the enabled key
    /// indices in the order they should be tried, starting at
    /// `start` and wrapping once through the whole pool.
    pub fn attempt_order(enabled_count: usize, start: usize) -> Vec<usize> {
        if enabled_count == 0 {
            return Vec::new();
        }
        let start = start % enabled_count;
        (0..enabled_count)
            .map(|i| (start + i) % enabled_count)
            .collect()
    }
}
