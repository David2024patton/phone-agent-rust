package auth

import "time"

// Session lifecycle: expiry cleanup for the session map.
//
// Before this file, an expired session was only removed when
// something happened to validate that exact token (ValidateSession
// deletes the one it was asked about). Sessions nobody presented
// again sat in the map, and in the persister, forever. The sweep
// closes that hole without a background goroutine: ValidateSession
// runs it opportunistically under the lock it already holds, at
// most once per sweepInterval, and SweepExpired is exported so
// tests and a future scheduler can drive it directly.

// sweepInterval is the minimum spacing between opportunistic
// sweeps triggered by ValidateSession. A minute keeps the map
// scan (linear in live sessions) off the hot path while bounding
// how long a dead session can linger past its expiry.
const sweepInterval = time.Minute

// SweepExpired deletes every session whose expiry is at or before
// now, dropping each one from the persister exactly as
// RevokeSession does, and returns how many were removed. It also
// resets the opportunistic sweep clock, so a manual sweep defers
// the next automatic one by a full interval.
func (s *Store) SweepExpired(now time.Time) int {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.sweepExpiredLocked(now)
}

// sweepExpiredLocked is SweepExpired with the store lock held.
func (s *Store) sweepExpiredLocked(now time.Time) int {
	removed := 0
	for tok, sess := range s.sessions {
		if sess.ExpiresAt.After(now) {
			continue
		}
		delete(s.sessions, tok)
		// Mirror RevokeSession exactly: the persisted copy is
		// dropped too, or the dead session would resurrect on
		// the next restart's hydration.
		s.dropSession(tok)
		removed++
	}
	s.lastSweep = now
	if removed > 0 {
		s.logf("auth: session sweep removed=%d", removed)
	}
	return removed
}

// sweepIfDueLocked runs the sweep when at least sweepInterval has
// passed since the last one. The caller holds the store lock and
// has already made sure the token it is validating is not itself
// an expired session awaiting its ErrSessionExpired verdict.
func (s *Store) sweepIfDueLocked(now time.Time) {
	if now.Sub(s.lastSweep) < sweepInterval {
		return
	}
	s.sweepExpiredLocked(now)
}
