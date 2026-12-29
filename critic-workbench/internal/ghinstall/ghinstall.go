// Package ghinstall is the multi-tenant GitHub App installation
// registry for the Critic Workbench (David's design note,
// 2026-11-07, TODO T-H.12): one GitHub App, registered once, and
// one installation record per workbench account. A record binds a
// GitHub installation id to the workbench owner who connected it.
// Repo fetches resolve only against the calling account's own
// active records, so another tenant's repos are neither visible
// nor fetchable through this server: the same owner isolation the
// runs themselves carry.
//
// Lifecycle: records are born active when an account binds an
// installation, move to suspended or revoked when GitHub's
// webhooks say so, and a non-active record never resolves. The
// record is the whole state; which repos an installation covers
// is answered live by GitHub at fetch time, never cached here.
package ghinstall

import (
	"errors"
	"fmt"
	"sort"
	"sync"
	"time"

	"criticworkbench/internal/diag"
)

// Record format version, carried on every record so a future
// shape change migrates deliberately instead of silently.
const RecordVersion = 1

// Installation statuses. Only StatusActive resolves for fetches.
const (
	StatusActive    = "active"
	StatusSuspended = "suspended"
	StatusRevoked   = "revoked"
)

// Record is one tenant's GitHub App installation binding.
// Record kinds: a record binds an installation of ONE of the
// two GitHub Apps. KindCode (the empty value, so every record
// written before kinds existed reads as code) belongs to the
// read-only app and resolves repo fetches; KindResults belongs
// to the write app and names the account's one results repo.
// The kinds never resolve for each other: that separation is
// the wall between reading code and writing results.
const (
	KindCode    = "code"
	KindResults = "results"
)

type Record struct {
	Version        int    `json:"version"`
	Owner          string `json:"owner"`
	InstallationID int64  `json:"installation_id"`
	GitHubLogin    string `json:"github_login"`
	TargetType     string `json:"target_type"`
	Status         string `json:"status"`
	// Kind is KindCode or KindResults (empty reads as code).
	Kind string `json:"kind"`
	// Repo is the results repo (owner/name) a results record
	// was verified against at bind time. Empty on code records.
	Repo      string    `json:"repo"`
	CreatedAt time.Time `json:"created_at"`
	UpdatedAt time.Time `json:"updated_at"`
}

// KindOf normalizes a record's kind: anything that is not
// explicitly results is a code record.
func (r Record) KindOf() string {
	if r.Kind == KindResults {
		return KindResults
	}
	return KindCode
}

// Persister is the durability seam, mirroring the other stores:
// mutations write through, hydration happens once at attach, and
// a persistence failure is logged loudly but never fails the
// caller's operation.
type Persister interface {
	SaveGHInstall(rec Record) error
	DeleteGHInstall(installationID int64) error
	LoadGHInstalls() ([]Record, error)
}

// Store is the in-memory registry. Safe for concurrent use.
type Store struct {
	mu        sync.Mutex
	byID      map[int64]Record
	persister Persister
	log       *diag.Logger
	now       func() time.Time
}

// New returns an empty registry.
func New(log *diag.Logger) *Store {
	if log == nil {
		log = diag.Discard("ghinstall")
	}
	return &Store{byID: make(map[int64]Record), log: log, now: time.Now}
}

// SetPersister attaches durability and hydrates every persisted
// record. A load failure returns the error and leaves the store
// exactly as it was (no persister attached, no partial records),
// mirroring the run store's contract.
func (s *Store) SetPersister(p Persister, log *diag.Logger) error {
	if p == nil {
		return errors.New("ghinstall: persister is required")
	}
	recs, err := p.LoadGHInstalls()
	if err != nil {
		return fmt.Errorf("ghinstall: load installations: %w", err)
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	fresh := make(map[int64]Record, len(recs))
	for _, rec := range recs {
		fresh[rec.InstallationID] = rec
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
	if err := s.persister.SaveGHInstall(rec); err != nil {
		s.log.Error("ghinstall", "persist_save_failed", "installation record was not persisted; it lives in memory until the next successful write", "installation", rec.InstallationID, "error", err.Error())
	}
}

func (s *Store) persistDelete(installationID int64) {
	if s.persister == nil {
		return
	}
	if err := s.persister.DeleteGHInstall(installationID); err != nil {
		s.log.Error("ghinstall", "persist_delete_failed", "installation removal was not persisted", "installation", installationID, "error", err.Error())
	}
}

// Bind creates or refreshes the record for an installation under
// the given owner. Binding an installation already bound to a
// different owner is refused: an installation belongs to exactly
// one tenant, and a silent steal would break the other tenant's
// access without a word.
func (s *Store) Bind(rec Record) (Record, error) {
	if rec.Owner == "" || rec.InstallationID <= 0 {
		return Record{}, errors.New("ghinstall: a record needs an owner and a positive installation id")
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if rec.KindOf() == KindResults {
		// One results repo per account in v1: a second,
		// different results installation is refused until the
		// first is disconnected, so filing can never be
		// ambiguous about its target.
		for _, other := range s.byID {
			if other.Owner == rec.Owner && other.KindOf() == KindResults && other.InstallationID != rec.InstallationID {
				return Record{}, fmt.Errorf("ghinstall: account %s already has a results repo connected; disconnect it before connecting another", rec.Owner)
			}
		}
	}
	now := s.now()
	if existing, ok := s.byID[rec.InstallationID]; ok {
		if existing.Owner != rec.Owner {
			return Record{}, fmt.Errorf("ghinstall: installation %d is already connected to another account", rec.InstallationID)
		}
		rec.CreatedAt = existing.CreatedAt
	} else {
		rec.CreatedAt = now
	}
	rec.Version = RecordVersion
	rec.UpdatedAt = now
	if rec.Status == "" {
		rec.Status = StatusActive
	}
	s.byID[rec.InstallationID] = rec
	s.persistSave(rec)
	return rec, nil
}

// Get returns the record for an installation, whoever owns it.
// Callers that act for a tenant must check Owner themselves; the
// tenant-facing reads below already scope by owner.
func (s *Store) Get(installationID int64) (Record, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	rec, ok := s.byID[installationID]
	return rec, ok
}

// ListByOwner returns one tenant's records, oldest first. It
// never returns another tenant's records.
func (s *Store) ListByOwner(owner string) []Record {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make([]Record, 0)
	for _, rec := range s.byID {
		if rec.Owner == owner {
			out = append(out, rec)
		}
	}
	sort.Slice(out, func(i, j int) bool { return out[i].InstallationID < out[j].InstallationID })
	return out
}

// HasActive reports whether the installation is bound to this
// owner and currently active. This is the repo-resolution gate:
// foreign, suspended, revoked, and unknown installations all
// answer false.
func (s *Store) HasActive(owner string, installationID int64) bool {
	rec, ok := s.Get(installationID)
	return ok && rec.Owner == owner && rec.Status == StatusActive && rec.KindOf() == KindCode
}

// ResultsForOwner returns the owner's one results record, if
// any. Code records never answer here, and a results record
// never answers a code-side question: the two apps' records
// live in one registry under a hard kind wall.
func (s *Store) ResultsForOwner(owner string) (Record, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	for _, rec := range s.byID {
		if rec.Owner == owner && rec.KindOf() == KindResults {
			return rec, true
		}
	}
	return Record{}, false
}

// SetStatus moves a record's lifecycle state (the webhook path).
// It reports whether the record exists; unknown installations
// are the caller's to log, never an error, because a webhook can
// legitimately arrive for an installation nobody has bound yet.
func (s *Store) SetStatus(installationID int64, status string) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	rec, ok := s.byID[installationID]
	if !ok {
		return false
	}
	rec.Status = status
	rec.UpdatedAt = s.now()
	s.byID[installationID] = rec
	s.persistSave(rec)
	return true
}

// Remove deletes a record, but only for its owning tenant: a
// foreign installation id answers false exactly like an unknown
// one, so the removal path leaks nothing about other tenants.
func (s *Store) Remove(owner string, installationID int64) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	rec, ok := s.byID[installationID]
	if !ok || rec.Owner != owner {
		return false
	}
	delete(s.byID, installationID)
	s.persistDelete(installationID)
	return true
}
