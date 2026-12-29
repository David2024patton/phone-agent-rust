package auth

import (
	"strconv"
	"strings"
	"time"

	"criticworkbench/internal/diag"
)

// Persister is the write-through persistence seam for the store.
// When a Persister is attached with SetPersister, the store keeps
// working in memory exactly as before, but every mutation is also
// saved through the Persister, and startup state is hydrated from
// it. That is what lets accounts, sessions, and API keys survive a
// server restart.
//
// Persistence is best effort by design: a failed save never fails
// the operation that caused it (availability first), but every
// failure is logged through diag as a refusal so a broken backing
// store is loud, not silent.
//
// Implementations must be safe for concurrent use and must not
// call back into the Store: saves are issued while the store lock
// is held, so a callback would deadlock.
//
// Note on the key record type: the brief for this seam called it
// KeyRecord, but the record type this package has always used is
// APIKey, so the interface uses APIKey.
type Persister interface {
	SaveUser(User) error
	SaveSession(Session) error
	DeleteSession(token string) error
	SaveAPIKey(APIKey) error
	LoadAuth() (users []User, sessions []Session, keys []APIKey, err error)
}

// SetPersister attaches a Persister (nil detaches) and a diag
// logger, then hydrates the store from the Persister: users,
// sessions, and API keys are loaded into the in-memory maps.
// Sessions whose ExpiresAt is already past are skipped, so an
// expired login never resurrects across a restart. The ID
// counters advance past the highest user-N and key-N suffixes
// found, so records created after hydration never collide with
// restored ones.
//
// Hydration runs under the store lock and should be called once,
// at startup, before the store serves traffic. If LoadAuth fails,
// the error is returned and logged, and the Persister is DETACHED
// (fail closed, decided after audit 2026-10-29 finding follow-up):
// a boot that could not read the database must not write to it
// either, because the store's in-memory state no longer provably
// matches what is on disk. The store runs memory-only for the rest
// of that boot. Accounts created during such a degraded boot,
// including env bootstrap accounts, therefore live in memory only
// and vanish at the next restart; that is the intended posture. A
// later restart whose hydration succeeds reattaches normally.
func (s *Store) SetPersister(p Persister, log *diag.Logger) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.persister = p
	s.log = log
	if p == nil {
		return nil
	}
	users, sessions, keys, err := p.LoadAuth()
	if err != nil {
		// Fail closed: detach, so no write-through reaches the
		// database from a store that never hydrated from it.
		s.persister = nil
		if log != nil {
			log.Refuse("auth", "persistence_detached", "auth: hydration load failed; persister detached for this boot, persistence is off and writes stay in memory only until a clean restart", "op", "LoadAuth", "error", err)
		}
		return err
	}
	if s.users == nil {
		s.users = make(map[string]User)
	}
	if s.byEmail == nil {
		s.byEmail = make(map[string]string)
	}
	if s.sessions == nil {
		s.sessions = make(map[string]Session)
	}
	if s.keys == nil {
		s.keys = make(map[string]APIKey)
	}
	for _, u := range users {
		s.users[u.ID] = u
		s.byEmail[normaliseEmail(u.Email)] = u.ID
		if n, ok := numericSuffix(u.ID, "user-"); ok && n > s.nextID {
			s.nextID = n
		}
	}
	now := time.Now().UTC()
	restoredSessions := 0
	for _, sess := range sessions {
		if !sess.ExpiresAt.After(now) {
			continue
		}
		s.sessions[sess.Token] = sess
		restoredSessions++
	}
	for _, k := range keys {
		s.keys[k.ID] = k
		if n, ok := numericSuffix(k.ID, "key-"); ok && n > s.nextKeyID {
			s.nextKeyID = n
		}
	}
	s.logf("auth: hydrated from persister users=%d sessions=%d keys=%d", len(users), restoredSessions, len(keys))
	return nil
}

// numericSuffix parses the integer after prefix in an ID of the
// form prefix+N ("user-7", "key-12"). Anything else, including the
// random hex key IDs CreateAPIKey issues today, reports false.
func numericSuffix(id, prefix string) (int, bool) {
	if !strings.HasPrefix(id, prefix) {
		return 0, false
	}
	n, err := strconv.Atoi(id[len(prefix):])
	if err != nil || n < 0 {
		return 0, false
	}
	return n, true
}

// persistFailed is the single loud exit for persistence errors.
// The caller's operation has already succeeded in memory and is
// never rolled back; this only makes the failure visible.
func (s *Store) persistFailed(op string, err error) {
	if s.log != nil {
		s.log.Refuse("auth", "persist_failed", "auth: persistence write failed; in-memory state kept", "op", op, "error", err)
	}
}

// persistUser saves u if a persister is attached. Called with the
// store lock held, after the in-memory map is already updated.
func (s *Store) persistUser(u User) {
	if s.persister == nil {
		return
	}
	if err := s.persister.SaveUser(u); err != nil {
		s.persistFailed("SaveUser", err)
	}
}

// persistSession saves sess if a persister is attached. Called
// with the store lock held.
func (s *Store) persistSession(sess Session) {
	if s.persister == nil {
		return
	}
	if err := s.persister.SaveSession(sess); err != nil {
		s.persistFailed("SaveSession", err)
	}
}

// dropSession removes a session from the persister if attached.
// Called with the store lock held.
func (s *Store) dropSession(token string) {
	if s.persister == nil {
		return
	}
	if err := s.persister.DeleteSession(token); err != nil {
		s.persistFailed("DeleteSession", err)
	}
}

// persistKey saves k if a persister is attached. k must be the
// stored record, Hash included: the hash is what makes a restored
// key authenticatable after a restart. Called with the store lock
// held.
func (s *Store) persistKey(k APIKey) {
	if s.persister == nil {
		return
	}
	if err := s.persister.SaveAPIKey(k); err != nil {
		s.persistFailed("SaveAPIKey", err)
	}
}
