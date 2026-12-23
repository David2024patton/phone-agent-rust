//! The compiled-program cache: parsed trees kept for
//! reuse, access ordered, eldest evicted.
//!
//! A port of the original's cache shape
//! (`llm/ReasoningMapping.kt`): a LinkedHashMap in access
//! order mode, evicting the eldest entry when the size
//! passes the capacity (16 by default). The key is the
//! expression text plus the two parse bounds that shape
//! the tree (node cap and depth cap), so a tree parsed
//! under one caller's looser bounds is never served to a
//! caller with tighter ones. The length bounds are not in
//! the key: they are checked before the cache is consulted
//! and do not shape the tree.
//!
//! The cache is the crate's only state, held behind a
//! mutex; parsing happens outside the lock, and a lost
//! race simply parses twice and keeps one tree.

use crate::ast::Expr;
use crate::config::Bounds;
use crate::error::MappingError;
use crate::parser::parse;
use std::sync::{Arc, Mutex};

type CacheKey = (String, usize, usize);

/// An access-ordered cache of parsed expressions.
pub struct ProgramCache {
    entries: Mutex<Vec<(CacheKey, Arc<Expr>)>>,
}

impl ProgramCache {
    /// An empty cache.
    pub const fn new() -> ProgramCache {
        ProgramCache {
            entries: Mutex::new(Vec::new()),
        }
    }

    /// The parsed tree for `expression` under `bounds`,
    /// from the cache when present, parsed and stored when
    /// not. Storing past the bounds' cache capacity evicts
    /// the eldest (least recently used) entries.
    pub fn get_or_parse(
        &self,
        expression: &str,
        bounds: &Bounds,
    ) -> Result<Arc<Expr>, MappingError> {
        let key: CacheKey = (
            expression.to_string(),
            bounds.max_parse_nodes,
            bounds.max_parse_depth,
        );
        if let Some(found) = self.lookup(&key, bounds.program_cache_capacity) {
            return Ok(found);
        }
        let parsed = Arc::new(parse(expression, bounds)?);
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        // Another caller may have stored the same key while
        // this one was parsing; keep the stored tree.
        if let Some(at) = entries.iter().position(|(k, _)| *k == key) {
            let (_, existing) = entries.remove(at);
            let tree = existing.clone();
            entries.push((key, existing));
            evict(&mut entries, bounds.program_cache_capacity);
            return Ok(tree);
        }
        entries.push((key, parsed.clone()));
        evict(&mut entries, bounds.program_cache_capacity);
        Ok(parsed)
    }

    fn lookup(&self, key: &CacheKey, capacity: usize) -> Option<Arc<Expr>> {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let at = entries.iter().position(|(k, _)| k == key)?;
        let (_, tree) = entries.remove(at);
        let found = tree.clone();
        entries.push((key.clone(), tree));
        evict(&mut entries, capacity);
        Some(found)
    }

    /// Number of cached programs. Test visibility only.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Whether an expression parsed under `bounds` is
    /// cached. Test visibility only.
    #[cfg(test)]
    fn contains(&self, expression: &str, bounds: &Bounds) -> bool {
        let key: CacheKey = (
            expression.to_string(),
            bounds.max_parse_nodes,
            bounds.max_parse_depth,
        );
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|(k, _)| *k == key)
    }
}

fn evict(entries: &mut Vec<(CacheKey, Arc<Expr>)>, capacity: usize) {
    while entries.len() > capacity {
        entries.remove(0);
    }
}

#[cfg(test)]
mod tests {
    use super::ProgramCache;
    use crate::config::Bounds;

    fn expr(n: usize) -> String {
        format!("{{\"k{n}\": {n}}}")
    }

    #[test]
    fn evicts_the_eldest_past_capacity() {
        let cache = ProgramCache::new();
        let bounds = Bounds::default();
        for n in 0..17 {
            cache.get_or_parse(&expr(n), &bounds).expect("parse");
        }
        assert_eq!(cache.len(), 16);
        assert!(!cache.contains(&expr(0), &bounds), "eldest evicted");
        assert!(cache.contains(&expr(16), &bounds), "newest kept");
    }

    #[test]
    fn access_refreshes_an_entry() {
        let cache = ProgramCache::new();
        let bounds = Bounds::default();
        for n in 0..16 {
            cache.get_or_parse(&expr(n), &bounds).expect("parse");
        }
        // Touch entry 0 so it is no longer the eldest, then
        // add one more: entry 1 is evicted instead.
        cache.get_or_parse(&expr(0), &bounds).expect("parse");
        cache.get_or_parse(&expr(16), &bounds).expect("parse");
        assert!(cache.contains(&expr(0), &bounds), "touched entry kept");
        assert!(!cache.contains(&expr(1), &bounds), "new eldest evicted");
    }

    #[test]
    fn trees_are_keyed_by_parse_bounds() {
        let cache = ProgramCache::new();
        let tight = Bounds {
            max_parse_nodes: 4,
            ..Bounds::default()
        };
        // Five nodes: too many for the tight bounds, fine
        // for the defaults. The tight refusal must not
        // poison the default entry, and vice versa.
        assert!(cache.get_or_parse("{\"a\": [1, 2]}", &tight).is_err());
        assert!(cache
            .get_or_parse("{\"a\": [1, 2]}", &Bounds::default())
            .is_ok());
        assert!(cache.get_or_parse("{\"a\": [1, 2]}", &tight).is_err());
    }
}
