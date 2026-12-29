package auth

import (
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/base64"
	"encoding/hex"
	"errors"
	"os"
	"sort"
	"strconv"
	"strings"
	"time"
)

// API keys let agents and scripts call the workbench API without a
// browser session. A key belongs to exactly one user, carries that
// user's owner scope and role through AuthenticateAPIKey, and can be
// revoked by its owner at any time.
//
// Plaintext keys are shown exactly once, at creation. The store keeps
// only the SHA-256 hex of the full plaintext. That is the right call
// here, and it is deliberately different from password storage: a key
// is 240 bits of crypto/rand output, not a low entropy human secret,
// so a leaked hash cannot be brute forced back into a usable key and
// a slow KDF would buy nothing. Lookup compares hashes with
// crypto/subtle.ConstantTimeCompare.

// KeyPrefix is the literal prefix on every workbench API key.
const KeyPrefix = "ccw_"

// keyRandomBytes is the entropy behind the random part of a key.
// Base64 raw URL encoding turns 30 bytes into exactly 40 characters.
const keyRandomBytes = 30

// Sentinel errors for API keys. Callers should test with errors.Is.
var (
	// ErrInvalidAPIKey covers every authentication failure: empty,
	// wrong prefix, unknown, or revoked. One error for all of them,
	// so a caller learns nothing about which keys exist.
	ErrInvalidAPIKey = errors.New("auth: invalid api key")
	// ErrAPIKeyNotFound is returned when revoking a key that does not
	// exist or does not belong to the requesting user. The two cases
	// share one error so ownership cannot be probed.
	ErrAPIKeyNotFound = errors.New("auth: api key not found")
	// ErrAPIKeyCapExceeded is returned when creating a key would
	// put the user past the per-user live key cap. Existing keys
	// are never touched by a refusal: nothing is silently revoked
	// to make room.
	ErrAPIKeyCapExceeded = errors.New("auth: api key cap exceeded")
)

// DefaultMaxLiveAPIKeysPerUser is the per-user cap on live
// (unrevoked) API keys when nothing overrides it. Ten is generous
// for a two-person workbench (a human plus a handful of agents per
// person) while still bounding how much credential material one
// account can spray into the world.
const DefaultMaxLiveAPIKeysPerUser = 10

// apiKeyCapEnvVar overrides the per-user live key cap. It follows
// the CRITIC_ prefix convention of internal/config (CRITIC_ plus
// the field name). Follow-up: move this into internal/config as a
// Config field and wire it through SetAPIKeyCap at startup, so the
// auth package stops reading the environment directly.
const apiKeyCapEnvVar = "CRITIC_MAX_API_KEYS_PER_USER"

// SetAPIKeyCap sets the per-user live key cap for this store.
// A value of zero or below clears the override, restoring the
// environment-or-default resolution.
func (s *Store) SetAPIKeyCap(n int) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if n < 0 {
		n = 0
	}
	s.apiKeyCap = n
}

// APIKeyCap reports the effective per-user live key cap: the
// SetAPIKeyCap override when set, else the CRITIC_ environment
// override when it parses to a positive integer, else
// DefaultMaxLiveAPIKeysPerUser.
func (s *Store) APIKeyCap() int {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return s.keyCapLocked()
}

// keyCapLocked is APIKeyCap with the store lock held.
func (s *Store) keyCapLocked() int {
	if s.apiKeyCap > 0 {
		return s.apiKeyCap
	}
	if raw := strings.TrimSpace(os.Getenv(apiKeyCapEnvVar)); raw != "" {
		if n, err := strconv.Atoi(raw); err == nil && n > 0 {
			return n
		}
	}
	return DefaultMaxLiveAPIKeysPerUser
}

// APIKey is one stored API key record. Hash is the SHA-256 hex of the
// plaintext and is never serialised; methods on Store return copies
// with Hash zeroed, so the hash never leaves the store at all.
type APIKey struct {
	ID         string
	UserID     string
	Name       string
	Prefix     string
	CreatedAt  time.Time
	LastUsedAt *time.Time
	Revoked    bool
	Hash       string `json:"-"`
}

func hashAPIKey(plaintext string) string {
	sum := sha256.Sum256([]byte(plaintext))
	return hex.EncodeToString(sum[:])
}

// CreateAPIKey issues a new key for an existing user and returns the
// record plus the plaintext. The plaintext is returned here and only
// here; it is never stored and cannot be recovered later.
func (s *Store) CreateAPIKey(userID, name string) (APIKey, string, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if _, ok := s.users[userID]; !ok {
		s.logf("auth: api key create refused user=%s reason=user_not_found", userID)
		return APIKey{}, "", ErrUserNotFound
	}
	if cap := s.keyCapLocked(); s.liveKeyCountLocked(userID) >= cap {
		s.logf("auth: api key create refused user=%s reason=key_cap cap=%d", userID, cap)
		return APIKey{}, "", ErrAPIKeyCapExceeded
	}
	buf := make([]byte, keyRandomBytes)
	if _, err := rand.Read(buf); err != nil {
		return APIKey{}, "", err
	}
	plaintext := KeyPrefix + base64.RawURLEncoding.EncodeToString(buf)
	idBuf := make([]byte, 8)
	if _, err := rand.Read(idBuf); err != nil {
		return APIKey{}, "", err
	}
	k := APIKey{
		ID:        "key-" + hex.EncodeToString(idBuf),
		UserID:    userID,
		Name:      name,
		Prefix:    plaintext[:12],
		CreatedAt: time.Now().UTC(),
		Hash:      hashAPIKey(plaintext),
	}
	if s.keys == nil {
		s.keys = make(map[string]APIKey)
	}
	s.keys[k.ID] = k
	s.persistKey(k)
	s.logf("auth: api key created user=%s key=%s prefix=%s", userID, k.ID, k.Prefix)
	out := k
	out.Hash = ""
	return out, plaintext, nil
}

// liveKeyCountLocked counts the user's live (unrevoked) keys.
// The caller holds the store lock.
func (s *Store) liveKeyCountLocked(userID string) int {
	n := 0
	for _, k := range s.keys {
		if k.UserID == userID && !k.Revoked {
			n++
		}
	}
	return n
}

// AuthenticateAPIKey resolves a plaintext key to its user and key
// record. Empty, wrong prefix, unknown, and revoked keys all fail
// with ErrInvalidAPIKey. On success the key's LastUsedAt is updated.
func (s *Store) AuthenticateAPIKey(plaintext string) (User, APIKey, error) {
	if plaintext == "" || !strings.HasPrefix(plaintext, KeyPrefix) {
		s.logf("auth: api key refused reason=bad_shape")
		return User{}, APIKey{}, ErrInvalidAPIKey
	}
	want := hashAPIKey(plaintext)
	s.mu.Lock()
	defer s.mu.Unlock()
	for id, k := range s.keys {
		if subtle.ConstantTimeCompare([]byte(k.Hash), []byte(want)) != 1 {
			continue
		}
		if k.Revoked {
			s.logf("auth: api key refused key=%s reason=revoked", id)
			return User{}, APIKey{}, ErrInvalidAPIKey
		}
		u, ok := s.users[k.UserID]
		if !ok {
			s.logf("auth: api key refused key=%s reason=user_gone", id)
			return User{}, APIKey{}, ErrInvalidAPIKey
		}
		now := time.Now().UTC()
		k.LastUsedAt = &now
		s.keys[id] = k
		s.persistKey(k)
		s.logf("auth: api key accepted user=%s key=%s", u.ID, id)
		out := k
		out.Hash = ""
		return u, out, nil
	}
	s.logf("auth: api key refused reason=unknown")
	return User{}, APIKey{}, ErrInvalidAPIKey
}

// ListAPIKeys returns the given user's keys in creation order, with
// Hash zeroed on every copy. It never returns another user's keys.
func (s *Store) ListAPIKeys(userID string) []APIKey {
	s.mu.RLock()
	defer s.mu.RUnlock()
	out := make([]APIKey, 0)
	for _, k := range s.keys {
		if k.UserID != userID {
			continue
		}
		k.Hash = ""
		out = append(out, k)
	}
	sort.Slice(out, func(i, j int) bool {
		if !out[i].CreatedAt.Equal(out[j].CreatedAt) {
			return out[i].CreatedAt.Before(out[j].CreatedAt)
		}
		return out[i].ID < out[j].ID
	})
	return out
}

// RevokeAPIKey marks one of the user's own keys revoked. Revoking a
// key that does not exist or belongs to someone else fails with
// ErrAPIKeyNotFound. Revoking an already revoked key is a no-op.
func (s *Store) RevokeAPIKey(userID, keyID string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	k, ok := s.keys[keyID]
	if !ok || k.UserID != userID {
		s.logf("auth: api key revoke refused user=%s key=%s reason=not_found_or_not_owner", userID, keyID)
		return ErrAPIKeyNotFound
	}
	if k.Revoked {
		return nil
	}
	k.Revoked = true
	s.keys[keyID] = k
	s.persistKey(k)
	s.logf("auth: api key revoked user=%s key=%s", userID, keyID)
	return nil
}
