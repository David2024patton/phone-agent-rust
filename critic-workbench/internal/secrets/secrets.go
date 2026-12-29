// Package secrets stores the workbench's few operator and per-user
// secrets (the global MiMo API key and per-user GitHub tokens)
// encrypted at rest in the workbench database.
//
// Values are encrypted with AES-256-GCM under a key that comes only
// from the CRITIC_SETTINGS_KEY environment variable (base64 or hex,
// 32 bytes). The key is never stored, never logged, and never
// derived from anything else: when the variable is absent the store
// reports ErrNoKey and the settings endpoints refuse, because a
// fallback key compiled into the binary would be no encryption at
// all. Plaintext values are never logged either; diag records only
// that a secret was set or cleared, with its scope and key NAME.
//
// Records live in the ccw_setting table, one small record per secret,
// written through an explicit DTO (record below) with the same
// discipline as cmd/workbench's persister: an explicitly tagged ID
// field that always wins, plus a shadow field tagged json:"id" that
// soaks up the record id SurrealDB injects on read (see the persist
// package comment for the restart bug that discipline prevents).
package secrets

import (
	"context"
	"crypto/aes"
	"crypto/cipher"
	"crypto/rand"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"strings"
	"time"

	"criticworkbench/internal/diag"
)

// Table is the SurrealDB table holding the secret records.
const Table = "ccw_setting"

// Scopes and key names. ScopeGlobal holds operator-wide secrets;
// any other scope is a user ID and holds that user's secrets.
const (
	ScopeGlobal = "global"

	KeyMiMoAPIKey  = "mimo_api_key"
	KeyGitHubToken = "github_token"
	// KeyProviderAPIKey is the per-user model provider key
	// (provider choice, 2026-11-09): the key a user pastes
	// for the provider their account's panel runs through.
	// It lives under the user's own scope, like the GitHub
	// token, and is never returned by any read.
	KeyProviderAPIKey = "provider_api_key"
)

// EnvKey names the environment variable carrying the encryption
// key. It is set in the server deploy config only.
const EnvKey = "CRITIC_SETTINGS_KEY"

// recordFormatVersion versions the stored record shape, so a future
// shape change can migrate deliberately instead of guessing.
const recordFormatVersion = 1

// ErrNoKey reports that no encryption key is configured, so the
// store can neither encrypt nor decrypt. Endpoints translate it to
// the plain refusal "secrets storage not configured".
var ErrNoKey = errors.New("secrets: encryption key not configured (" + EnvKey + " is not set)")

// RecordStore is the slice of the SurrealDB client this package
// uses. *surrealdb.Client satisfies it. The seam exists so tests can
// drive the store, including its real JSON serialization, against a
// fake instead of a live database.
type RecordStore interface {
	Put(ctx context.Context, table, id string, record any) error
	Get(ctx context.Context, table, id string) (json.RawMessage, bool, error)
	Delete(ctx context.Context, table, id string) error
}

// RecordShape is the stored shape of one record in ccw_setting.
// A secret record's ciphertext is the base64 of nonce||sealed
// value and its plaintext never appears in the record. A settings
// record (a per-user settings value under its own key name)
// carries a plain JSON Value instead. Field tags are explicit
// and the shadow SurrealID field keeps the injected record id
// from ever landing on the identity field, exactly as in the
// persist DTOs. The type is exported so the settings surfaces in
// cmd/workbench persist their records in this one shape.
type RecordShape struct {
	SurrealID string `json:"id,omitempty"`
	ID        string `json:"ID"`
	Scope     string `json:"scope"`
	Key       string `json:"key"`
	// Ciphertext is the base64 of nonce||sealed value for a
	// secret record. It is empty on a settings record.
	Ciphertext string `json:"ciphertext,omitempty"`
	// Value holds a plain JSON settings value on a settings
	// record (today: a user's model provider profile, which
	// names a provider, an endpoint, and a model, never a
	// credential). It is empty on a secret record. The two
	// shapes share the table because both are one small
	// per-scope record; the key name says which shape a
	// record is, and each reader decodes only its own.
	Value         string    `json:"value,omitempty"`
	UpdatedBy     string    `json:"updated_by"`
	UpdatedAt     time.Time `json:"updated_at"`
	FormatVersion int       `json:"format_version"`
}

// recordID is the record key of one secret. Key names are fixed
// constants and user IDs are server generated, so the pair is
// unambiguous.
func recordID(scope, key string) string {
	return scope + "--" + key
}

// Store is the secrets store. A Store built without an encryption
// key is unconfigured: Configured reports false and Set/Get fail
// with ErrNoKey.
type Store struct {
	records RecordStore
	gcm     cipher.AEAD
	log     *diag.Logger
}

// New builds a Store over records, reading the encryption key from
// the CRITIC_SETTINGS_KEY environment variable. An absent variable
// yields an unconfigured store (not an error: the server still
// runs, the settings endpoints refuse). A present but malformed
// variable is an error, because silently ignoring a key the
// operator meant to set would be worse than a loud boot.
func New(records RecordStore, log *diag.Logger) (*Store, error) {
	raw := strings.TrimSpace(os.Getenv(EnvKey))
	if raw == "" {
		if log != nil {
			log.Warn("secrets", "encryption_key_unset", EnvKey+" is not set; secrets storage is not configured and the settings endpoints will refuse")
		}
		return &Store{records: records, log: log}, nil
	}
	key, err := decodeKey(raw)
	if err != nil {
		return nil, err
	}
	return NewWithKey(records, key, log)
}

// NewWithKey builds a Store with an explicit 32-byte key. It exists
// for tests and for any future wiring that sources the key from
// somewhere other than the environment.
func NewWithKey(records RecordStore, key []byte, log *diag.Logger) (*Store, error) {
	if len(key) != 32 {
		return nil, fmt.Errorf("secrets: encryption key must be exactly 32 bytes, got %d", len(key))
	}
	block, err := aes.NewCipher(key)
	if err != nil {
		return nil, fmt.Errorf("secrets: build cipher: %w", err)
	}
	gcm, err := cipher.NewGCM(block)
	if err != nil {
		return nil, fmt.Errorf("secrets: build gcm: %w", err)
	}
	return &Store{records: records, gcm: gcm, log: log}, nil
}

// decodeKey accepts the two encodings an operator would paste into
// a deploy env file: hex (64 characters) or base64 (standard or URL
// alphabet, padded or raw). Anything that does not decode to
// exactly 32 bytes is refused.
func decodeKey(raw string) ([]byte, error) {
	if len(raw) == 64 {
		if b, err := hex.DecodeString(raw); err == nil && len(b) == 32 {
			return b, nil
		}
	}
	for _, enc := range []*base64.Encoding{
		base64.StdEncoding, base64.RawStdEncoding,
		base64.URLEncoding, base64.RawURLEncoding,
	} {
		if b, err := enc.DecodeString(raw); err == nil && len(b) == 32 {
			return b, nil
		}
	}
	return nil, fmt.Errorf("secrets: %s must be the base64 or hex encoding of exactly 32 bytes", EnvKey)
}

// Configured reports whether the store can encrypt and decrypt.
func (s *Store) Configured() bool {
	return s != nil && s.gcm != nil
}

func (s *Store) backend() error {
	if s == nil || s.records == nil {
		return errors.New("secrets: no record store attached")
	}
	return nil
}

// Set encrypts value and stores it under (scope, key). The
// ciphertext is bound to its slot as GCM additional data, so a
// record copied to another scope or key name cannot be decrypted
// there. Diag records the set with scope and key name only.
func (s *Store) Set(ctx context.Context, scope, key, value, updatedBy string) error {
	if err := s.backend(); err != nil {
		return err
	}
	if !s.Configured() {
		return ErrNoKey
	}
	if scope == "" || key == "" {
		return errors.New("secrets: scope and key are required")
	}
	nonce := make([]byte, s.gcm.NonceSize())
	if _, err := rand.Read(nonce); err != nil {
		return fmt.Errorf("secrets: read nonce: %w", err)
	}
	sealed := s.gcm.Seal(nil, nonce, []byte(value), slotAD(scope, key))
	blob := append(nonce, sealed...)
	rec := RecordShape{
		ID:            recordID(scope, key),
		Scope:         scope,
		Key:           key,
		Ciphertext:    base64.StdEncoding.EncodeToString(blob),
		UpdatedBy:     updatedBy,
		UpdatedAt:     time.Now().UTC(),
		FormatVersion: recordFormatVersion,
	}
	if err := s.records.Put(ctx, Table, rec.ID, rec); err != nil {
		return err
	}
	if s.log != nil {
		s.log.Verdict("secrets", "secret_set", "secret stored encrypted (the value is never logged)", "scope", scope, "key", key, "updated_by", updatedBy)
	}
	return nil
}

// Get decrypts and returns the secret stored under (scope, key).
// The boolean reports whether a secret is stored there at all; a
// decrypt failure (wrong key, tampered or misplaced record) is an
// error, never a silent empty value.
func (s *Store) Get(ctx context.Context, scope, key string) (string, bool, error) {
	if err := s.backend(); err != nil {
		return "", false, err
	}
	if !s.Configured() {
		return "", false, ErrNoKey
	}
	rec, found, err := s.load(ctx, scope, key)
	if err != nil || !found {
		return "", found, err
	}
	blob, err := base64.StdEncoding.DecodeString(rec.Ciphertext)
	if err != nil {
		return "", false, fmt.Errorf("secrets: stored ciphertext for %s/%s is not valid base64: %w", scope, key, err)
	}
	ns := s.gcm.NonceSize()
	if len(blob) < ns {
		return "", false, fmt.Errorf("secrets: stored ciphertext for %s/%s is truncated", scope, key)
	}
	plain, err := s.gcm.Open(nil, blob[:ns], blob[ns:], slotAD(rec.Scope, rec.Key))
	if err != nil {
		return "", false, fmt.Errorf("secrets: decrypt stored secret for %s/%s: %w", scope, key, err)
	}
	return string(plain), true, nil
}

// IsSet reports whether a secret record exists under (scope, key),
// without decrypting it. It answers the settings endpoints' {set}
// reads; it never returns value material.
func (s *Store) IsSet(ctx context.Context, scope, key string) (bool, error) {
	if err := s.backend(); err != nil {
		return false, err
	}
	_, found, err := s.load(ctx, scope, key)
	return found, err
}

// Clear deletes the secret stored under (scope, key), whether or
// not one is there. Deleting needs no encryption key, so Clear
// works on an unconfigured store too; the endpoints still refuse
// earlier, this is only about the store not inventing a failure.
func (s *Store) Clear(ctx context.Context, scope, key, updatedBy string) error {
	if err := s.backend(); err != nil {
		return err
	}
	if err := s.records.Delete(ctx, Table, recordID(scope, key)); err != nil {
		return err
	}
	if s.log != nil {
		s.log.Info("secrets", "secret_cleared", "secret removed (the value is never logged)", "scope", scope, "key", key, "updated_by", updatedBy)
	}
	return nil
}

func (s *Store) load(ctx context.Context, scope, key string) (RecordShape, bool, error) {
	raw, found, err := s.records.Get(ctx, Table, recordID(scope, key))
	if err != nil || !found {
		return RecordShape{}, found, err
	}
	var rec RecordShape
	if err := json.Unmarshal(raw, &rec); err != nil {
		return RecordShape{}, false, fmt.Errorf("secrets: decode stored record for %s/%s: %w", scope, key, err)
	}
	return rec, true, nil
}

// slotAD binds a ciphertext to the (scope, key) slot it was sealed
// for, as GCM additional authenticated data.
func slotAD(scope, key string) []byte {
	return []byte(scope + "|" + key)
}
