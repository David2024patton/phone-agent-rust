// Package learnings is the per-repo, per-owner memory of
// corrections for the Critic Workbench (TODO T-H.22 wave 3):
// when an owner accepts a finding, rejects one, or leaves a
// standing note about a repo, the record is kept here and
// read into every later panel brief for that repo, so the
// owner's corrections stick instead of being re-litigated on
// every run. Findings themselves stay cold-start; only the
// owner's own words persist.
//
// Every record carries its Owner and its RepoKey, and every
// read is owner scoped: one owner's learnings never surface
// for another owner, and a delete by a foreign owner answers
// not found exactly like a missing record.
package learnings

import (
	"crypto/sha256"
	"errors"
	"fmt"
	"sort"
	"strings"
	"sync"
	"time"
	"unicode/utf8"

	"criticworkbench/internal/diag"
)

// FormatVersion is the current record format version.
const FormatVersion = 1

// Record kinds: the owner's verdict on a finding like this
// one, or a free-standing note.
const (
	KindRejected = "rejected"
	KindAccepted = "accepted"
	KindNote     = "note"
)

// MaxTextBytes caps a learning's text: a standing note is a
// sentence or two for a panel brief, not a document.
const MaxTextBytes = 500

// MaxBriefRecords caps how many learnings one panel brief
// carries, newest first.
const MaxBriefRecords = 25

// Record is one owner's correction or note about one repo.
type Record struct {
	ID         string
	Owner      string
	RepoKey    string
	Kind       string
	FindingKey string
	Text       string
	CreatedAt  time.Time
	// FormatVersion carries the record format version.
	FormatVersion int
}

// Sentinel errors.
var (
	ErrNotFound      = errors.New("learnings: not found")
	ErrInvalidOwner  = errors.New("learnings: invalid owner")
	ErrInvalidRecord = errors.New("learnings: invalid record")
	ErrDuplicate     = errors.New("learnings: duplicate id")
)

// ValidKind reports whether kind is one of the closed set.
func ValidKind(kind string) bool {
	switch kind {
	case KindRejected, KindAccepted, KindNote:
		return true
	}
	return false
}

// NormalizeRepoKey canonicalizes a repo key for matching:
// trimmed, lowercased (GitHub owner and repo names are case
// insensitive), with any trailing ".git" or slash removed.
func NormalizeRepoKey(key string) string {
	k := strings.ToLower(strings.TrimSpace(key))
	k = strings.TrimSuffix(k, "/")
	k = strings.TrimSuffix(k, ".git")
	return k
}

// FindingKey builds the stable key a learning attaches to:
// the finding's category, its checklist id, and a hash of
// its normalized title. The title normalization mirrors the
// panel's grouping normalization (lowercase, collapse
// spaces, strip surrounding punctuation) reimplemented
// locally: this package must not import the panel, whose
// gate vocabulary is a runtime concern, not a storage one.
func FindingKey(category, checklistID, title string) string {
	norm := normalizeTitle(title)
	h := sha256.Sum256([]byte(norm))
	return fmt.Sprintf("%s|%s|%x", strings.ToLower(strings.TrimSpace(category)), strings.TrimSpace(checklistID), h[:8])
}

func normalizeTitle(title string) string {
	t := strings.ToLower(strings.TrimSpace(title))
	var b strings.Builder
	for _, r := range t {
		if r == '.' || r == ',' || r == ';' || r == ':' || r == '!' || r == '?' || r == '"' || r == '\'' || r == '(' || r == ')' || r == '[' || r == ']' {
			continue
		}
		b.WriteRune(r)
	}
	return strings.Join(strings.Fields(b.String()), " ")
}

// TruncateText caps text at MaxTextBytes on a rune
// boundary, so a stored learning never splits a character.
func TruncateText(text string) string {
	if len(text) <= MaxTextBytes {
		return text
	}
	cut := MaxTextBytes
	for cut > 0 && cut < len(text) && !utf8.RuneStart(text[cut]) {
		cut--
	}
	return text[:cut]
}

// Persister is the durability seam, mirroring the other
// stores: mutations write through, hydration happens once
// at attach, and a persistence failure is logged loudly
// but never fails the caller's operation.
type Persister interface {
	SaveLearning(rec Record) error
	DeleteLearning(id string) error
	LoadLearnings() ([]Record, error)
}

// Store is the in-memory learnings registry. Safe for
// concurrent use.
type Store struct {
	mu        sync.Mutex
	byID      map[string]Record
	persister Persister
	log       *diag.Logger
	now       func() time.Time
}

// New returns an empty registry.
func New(log *diag.Logger) *Store {
	if log == nil {
		log = diag.Discard("learnings")
	}
	return &Store{byID: make(map[string]Record), log: log, now: time.Now}
}

// SetPersister attaches durability and hydrates every
// persisted record. A load failure returns the error and
// leaves the store exactly as it was.
func (s *Store) SetPersister(p Persister, log *diag.Logger) error {
	if p == nil {
		return errors.New("learnings: persister is required")
	}
	recs, err := p.LoadLearnings()
	if err != nil {
		return fmt.Errorf("learnings: load learnings: %w", err)
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	fresh := make(map[string]Record, len(recs))
	for _, rec := range recs {
		fresh[rec.ID] = rec
	}
	s.byID = fresh
	s.persister = p
	if log != nil {
		s.log = log
	}
	return nil
}

func (s *Store) persistSave(rec Record) {
	if s.persister == nil {
		return
	}
	if err := s.persister.SaveLearning(rec); err != nil {
		s.log.Error("learnings", "persist_save_failed", "learning record was not persisted; it lives in memory until the next successful write", "learning", rec.ID, "error", err.Error())
	}
}

func (s *Store) persistDelete(id string) {
	if s.persister == nil {
		return
	}
	if err := s.persister.DeleteLearning(id); err != nil {
		s.log.Error("learnings", "persist_delete_failed", "learning removal was not persisted", "learning", id, "error", err.Error())
	}
}

// Add validates and stores one learning. The caller mints
// the ID (the workbench's prefixed id helper); an empty ID
// is refused rather than invented here, so every minted id
// in the system comes from one place.
func (s *Store) Add(rec Record) (Record, error) {
	if rec.Owner == "" {
		return Record{}, ErrInvalidOwner
	}
	if rec.ID == "" || NormalizeRepoKey(rec.RepoKey) == "" {
		return Record{}, fmt.Errorf("%w: a learning needs an id and a repo", ErrInvalidRecord)
	}
	if !ValidKind(rec.Kind) {
		return Record{}, fmt.Errorf("%w: kind must be rejected, accepted, or note", ErrInvalidRecord)
	}
	rec.Text = TruncateText(strings.TrimSpace(rec.Text))
	if rec.Text == "" {
		return Record{}, fmt.Errorf("%w: a learning needs the owner's words", ErrInvalidRecord)
	}
	rec.RepoKey = NormalizeRepoKey(rec.RepoKey)
	rec.FormatVersion = FormatVersion
	s.mu.Lock()
	if _, exists := s.byID[rec.ID]; exists {
		s.mu.Unlock()
		return Record{}, ErrDuplicate
	}
	if rec.CreatedAt.IsZero() {
		rec.CreatedAt = s.now().UTC()
	}
	s.byID[rec.ID] = rec
	s.mu.Unlock()
	s.persistSave(rec)
	return rec, nil
}

// List returns one owner's learnings for one repo, newest
// first. It never returns another owner's records.
func (s *Store) List(owner, repoKey string) []Record {
	if owner == "" {
		return nil
	}
	key := NormalizeRepoKey(repoKey)
	s.mu.Lock()
	defer s.mu.Unlock()
	var out []Record
	for _, rec := range s.byID {
		if rec.Owner == owner && rec.RepoKey == key {
			out = append(out, rec)
		}
	}
	sort.Slice(out, func(i, j int) bool {
		if !out[i].CreatedAt.Equal(out[j].CreatedAt) {
			return out[i].CreatedAt.After(out[j].CreatedAt)
		}
		return out[i].ID > out[j].ID
	})
	return out
}

// Get returns one learning only when it belongs to owner.
func (s *Store) Get(owner, id string) (Record, error) {
	if owner == "" {
		return Record{}, ErrInvalidOwner
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	rec, ok := s.byID[id]
	if !ok || rec.Owner != owner {
		return Record{}, ErrNotFound
	}
	return rec, nil
}

// Remove deletes one learning, but only for its owning
// tenant: a foreign id answers false exactly like an
// unknown one, so the removal path leaks nothing.
func (s *Store) Remove(owner, id string) bool {
	s.mu.Lock()
	rec, ok := s.byID[id]
	if !ok || rec.Owner != owner {
		s.mu.Unlock()
		return false
	}
	delete(s.byID, id)
	s.mu.Unlock()
	s.persistDelete(id)
	return true
}
