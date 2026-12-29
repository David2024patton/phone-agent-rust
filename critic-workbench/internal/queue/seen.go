package queue

// Seen stamps for the review queue (TODO T-H.23): when the
// owner marks a queue card seen, the stamp lands here. A
// stamp names the run the owner looked at, not just the
// pull request, so a fresh review result for the same pull
// request is never born muted: the item reads seen only
// while the run that speaks for it is the stamped one
// (see Build). Seen items keep their place in the queue;
// the stamp only mutes the card.
//
// The store mirrors the pending registry's shape
// (internal/prpending): an in-memory map with a persister
// seam, write-through on mutation, hydration once at
// attach, and a persistence failure logged loudly but never
// failing the caller's operation.

import (
	"errors"
	"fmt"
	"sort"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/diag"
)

// SeenRecord is one owner's seen stamp on one queue item:
// the pull request, and the run whose result the owner
// looked at when stamping. HeadSHA records the head that
// run judged, for the card's and the log's benefit.
type SeenRecord struct {
	ID            string    `json:"id"`
	Owner         string    `json:"owner"`
	RepoKey       string    `json:"repo_key"`
	Number        int       `json:"number"`
	RunID         string    `json:"run_id"`
	HeadSHA       string    `json:"head_sha"`
	SeenAt        time.Time `json:"seen_at"`
	FormatVersion int       `json:"format_version"`
}

// MakeSeenID derives the deterministic stamp id from the
// owner and the queue item: one owner holds at most one
// stamp per pull request, and re-stamping replaces it. The
// repo key's slash becomes a dash so the id is safe as a
// database record key.
func MakeSeenID(owner, repoKey string, number int) string {
	repo := strings.NewReplacer("/", "-", " ", "-").Replace(normalizeRepoKey(repoKey))
	own := strings.NewReplacer("/", "-", " ", "-").Replace(strings.TrimSpace(owner))
	return fmt.Sprintf("qseen-%s-%s-%d", own, repo, number)
}

// SeenPersister is the durability seam for seen stamps.
type SeenPersister interface {
	SaveQueueSeen(rec SeenRecord) error
	LoadQueueSeen() ([]SeenRecord, error)
}

// SeenStore is the in-memory seen registry. Safe for
// concurrent use.
type SeenStore struct {
	mu        sync.Mutex
	byID      map[string]SeenRecord
	persister SeenPersister
	log       *diag.Logger
	now       func() time.Time
}

// NewSeenStore returns an empty seen registry.
func NewSeenStore(log *diag.Logger) *SeenStore {
	if log == nil {
		log = diag.Discard("queue")
	}
	return &SeenStore{byID: make(map[string]SeenRecord), log: log, now: time.Now}
}

// SetPersister attaches durability and hydrates every
// persisted stamp. A load failure returns the error and
// leaves the store exactly as it was, mirroring the
// pending registry's contract.
func (s *SeenStore) SetPersister(p SeenPersister, log *diag.Logger) error {
	if p == nil {
		return errors.New("queue: seen persister is required")
	}
	recs, err := p.LoadQueueSeen()
	if err != nil {
		return fmt.Errorf("queue: load seen stamps: %w", err)
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	fresh := make(map[string]SeenRecord, len(recs))
	for _, rec := range recs {
		if rec.ID == "" {
			rec.ID = MakeSeenID(rec.Owner, rec.RepoKey, rec.Number)
		}
		fresh[rec.ID] = rec
	}
	s.byID = fresh
	s.persister = p
	if log != nil {
		s.log = log
	}
	return nil
}

func (s *SeenStore) persistSave(rec SeenRecord) {
	if s.persister == nil {
		return
	}
	if err := s.persister.SaveQueueSeen(rec); err != nil {
		s.log.Error("queue", "seen_persist_save_failed", "seen stamp was not persisted; it lives in memory until the next successful write", "stamp", rec.ID, "error", err.Error())
	}
}

// Mark stamps one queue item seen for its owner, naming the
// run the owner looked at. Re-marking the same item
// replaces the stamp. It returns the stored stamp.
func (s *SeenStore) Mark(rec SeenRecord) (SeenRecord, error) {
	rec.RepoKey = normalizeRepoKey(rec.RepoKey)
	if rec.Owner == "" || rec.RepoKey == "" || rec.Number <= 0 || rec.RunID == "" {
		return SeenRecord{}, errors.New("queue: a seen stamp needs an owner, a repo key, a pull request number, and a run id")
	}
	rec.ID = MakeSeenID(rec.Owner, rec.RepoKey, rec.Number)
	if rec.SeenAt.IsZero() {
		rec.SeenAt = s.now()
	}
	rec.FormatVersion = FormatVersion
	s.mu.Lock()
	s.byID[rec.ID] = rec
	s.mu.Unlock()
	s.persistSave(rec)
	return rec, nil
}

// Get returns the owner's stamp for one queue item.
func (s *SeenStore) Get(owner, repoKey string, number int) (SeenRecord, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	rec, ok := s.byID[MakeSeenID(owner, repoKey, number)]
	return rec, ok
}

// ForOwner returns the owner's stamps keyed by SeenKey, the
// shape Build consumes, oldest first in no particular order
// (a map: order is meaningless by construction).
func (s *SeenStore) ForOwner(owner string) map[string]SeenRecord {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make(map[string]SeenRecord)
	for _, rec := range s.byID {
		if rec.Owner == owner {
			out[SeenKey(rec.RepoKey, rec.Number)] = rec
		}
	}
	return out
}

// List returns every stamp, newest first. Used by tests and
// diagnostics.
func (s *SeenStore) List() []SeenRecord {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make([]SeenRecord, 0, len(s.byID))
	for _, rec := range s.byID {
		out = append(out, rec)
	}
	sort.Slice(out, func(i, j int) bool {
		if !out[i].SeenAt.Equal(out[j].SeenAt) {
			return out[i].SeenAt.After(out[j].SeenAt)
		}
		return out[i].ID < out[j].ID
	})
	return out
}
