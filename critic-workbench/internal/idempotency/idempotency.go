// Package idempotency is the bounded replay window for run
// creation (API contracts lane item 36, Critic 5, 2026-12-07).
//
// A client that creates a run may name the operation with a
// key: the Idempotency-Key header on POST /api/runs, or the
// client_request_id argument on the MCP run tools. The first
// successful creation records key -> run id in this store; a
// replay of the same key by the same owner inside the window
// returns the original run instead of creating a second one,
// so a retried request (a timeout, a dropped connection, an
// agent re-sending) can never double-spend a panel.
//
// The window is bounded two ways, both config with defaults at
// the wiring layer: entries expire after the window, and the
// store holds at most a fixed number of entries (expired ones
// are reaped first, then the oldest). The store is in memory:
// a server restart clears it, which is the honest meaning of a
// replay window; a replay that arrives after a restart plus a
// full window creates a fresh run, never a corrupt one.
package idempotency

import (
	"sync"
	"time"
)

// DefaultWindow and DefaultMaxEntries are the wiring defaults
// (config CRITIC_IDEMPOTENCY_WINDOW_SEC and
// CRITIC_IDEMPOTENCY_MAX_ENTRIES override them).
const (
	DefaultWindow     = 24 * time.Hour
	DefaultMaxEntries = 10000
)

// MaxKeyLength bounds one key; the doors refuse longer keys
// plainly rather than storing unbounded client strings.
const MaxKeyLength = 255

type entry struct {
	runID string
	at    time.Time
}

// Store is a goroutine-safe key -> run id window. The zero
// value is not usable; build one with New.
type Store struct {
	mu      sync.Mutex
	entries map[string]entry
	window  time.Duration
	max     int
	now     func() time.Time
}

// New builds a Store. A non-positive window or capacity takes
// the package defaults.
func New(window time.Duration, maxEntries int) *Store {
	if window <= 0 {
		window = DefaultWindow
	}
	if maxEntries <= 0 {
		maxEntries = DefaultMaxEntries
	}
	return &Store{
		entries: make(map[string]entry),
		window:  window,
		max:     maxEntries,
		now:     time.Now,
	}
}

func scopeKey(scope, owner, key string) string {
	return scope + "\x00" + owner + "\x00" + key
}

// Lookup returns the run id a live entry names. An expired
// entry is reaped and reported as a miss.
func (s *Store) Lookup(scope, owner, key string) (string, bool) {
	if s == nil || key == "" {
		return "", false
	}
	k := scopeKey(scope, owner, key)
	s.mu.Lock()
	defer s.mu.Unlock()
	e, ok := s.entries[k]
	if !ok {
		return "", false
	}
	if s.now().Sub(e.at) > s.window {
		delete(s.entries, k)
		return "", false
	}
	return e.runID, true
}

// Record stores key -> runID, stamped now. When the store is
// full, expired entries are reaped first and then the oldest
// entries are evicted until there is room: the window stays
// bounded no matter what clients send.
func (s *Store) Record(scope, owner, key, runID string) {
	if s == nil || key == "" || runID == "" {
		return
	}
	k := scopeKey(scope, owner, key)
	s.mu.Lock()
	defer s.mu.Unlock()
	now := s.now()
	if _, exists := s.entries[k]; !exists && len(s.entries) >= s.max {
		for ek, e := range s.entries {
			if now.Sub(e.at) > s.window {
				delete(s.entries, ek)
			}
		}
		for len(s.entries) >= s.max {
			var oldestKey string
			var oldest time.Time
			for ek, e := range s.entries {
				if oldestKey == "" || e.at.Before(oldest) {
					oldestKey, oldest = ek, e.at
				}
			}
			delete(s.entries, oldestKey)
		}
	}
	s.entries[k] = entry{runID: runID, at: now}
}

// Len reports the live entry count, for tests and the debug
// surface.
func (s *Store) Len() int {
	if s == nil {
		return 0
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	return len(s.entries)
}
