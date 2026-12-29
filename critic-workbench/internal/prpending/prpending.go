// Package prpending is the pending pull request review
// registry for the Critic Workbench (TODO T-H.22, wave 5a):
// when the GitHub App's webhook delivers a pull_request or
// push event for a repo one workbench account has connected,
// the delivery lands here as a pending record. The diff run
// engine (the next wave) consumes these records newest first
// and judges them; the review poster stamps what it posted
// back onto the record. This package is intake and state
// only: it starts no runs and posts nothing.
//
// Records dedupe by construction: the id is derived from the
// repo, the pull request number, and the head commit, so a
// redelivery of the same event (GitHub redelivers) lands on
// the same record and changes nothing, while a synchronize
// with a new head commit is a genuinely new record.
package prpending

import (
	"errors"
	"fmt"
	"sort"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/diag"
)

// RecordVersion is the format version stamped on every
// record, so a future shape change migrates deliberately.
const RecordVersion = 1

// Record is one pending review intake: a pull request (or a
// push, with Number 0) on one repo, waiting for the diff run
// engine. Owner is the WORKBENCH owner slug taken from the
// installation record the delivery arrived under, never from
// the payload. PostedReviewID and PostedCommentID stamp what
// the review poster created for this record (a review on the
// first head, the standing summary comment after); zero
// means nothing posted yet. ReviewRunID is the review claim
// (TODO T-H.22 wave 5b): the diff run that claimed this
// record for review posting, stamped BEFORE the post so a
// crash or a duplicate completion tail cannot post the same
// run's review twice. Empty means unclaimed. LastRunID is
// a different fact from the claim: the newest diff run
// started for this record, stamped at start time by
// whatever started it (the review queue's start action),
// so the queue card can name the newest run for the pull
// request instead of only learning about a run when its
// review posts. Empty means no run was ever started
// through a path that stamps it.
type Record struct {
	Version         int       `json:"version"`
	ID              string    `json:"id"`
	Owner           string    `json:"owner"`
	InstallationID  int64     `json:"installation_id"`
	RepoKey         string    `json:"repo_key"`
	Number          int       `json:"number"`
	HeadSHA         string    `json:"head_sha"`
	BaseSHA         string    `json:"base_sha"`
	Action          string    `json:"action"`
	ReceivedAt      time.Time `json:"received_at"`
	PostedReviewID  int64     `json:"posted_review_id"`
	PostedCommentID int64     `json:"posted_comment_id"`
	ReviewRunID     string    `json:"review_run_id"`
	LastRunID       string    `json:"last_run_id"`
	UpdatedAt       time.Time `json:"updated_at"`
}

// MakeID derives the deterministic record id from repo key,
// pull request number, and head commit: the same delivery
// always derives the same id, which is what makes
// redeliveries dedupe. The repo key's slash becomes a dash
// so the id is safe as a database record key.
func MakeID(repoKey string, number int, headSHA string) string {
	repo := strings.NewReplacer("/", "-", " ", "-").Replace(strings.ToLower(strings.TrimSpace(repoKey)))
	return fmt.Sprintf("prp-%s-%d-%s", repo, number, strings.TrimSpace(headSHA))
}

// Persister is the durability seam, mirroring the other
// stores: mutations write through, hydration happens once at
// attach, and a persistence failure is logged loudly but
// never fails the caller's operation.
type Persister interface {
	SavePRPending(rec Record) error
	LoadPRPendings() ([]Record, error)
}

// Store is the in-memory registry. Safe for concurrent use.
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
		log = diag.Discard("prpending")
	}
	return &Store{byID: make(map[string]Record), log: log, now: time.Now}
}

// SetPersister attaches durability and hydrates every
// persisted record. A load failure returns the error and
// leaves the store exactly as it was, mirroring the
// installation registry's contract.
func (s *Store) SetPersister(p Persister, log *diag.Logger) error {
	if p == nil {
		return errors.New("prpending: persister is required")
	}
	recs, err := p.LoadPRPendings()
	if err != nil {
		return fmt.Errorf("prpending: load pending records: %w", err)
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	fresh := make(map[string]Record, len(recs))
	for _, rec := range recs {
		if rec.ID == "" {
			rec.ID = MakeID(rec.RepoKey, rec.Number, rec.HeadSHA)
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

func (s *Store) persistSave(rec Record) {
	if s.persister == nil {
		return
	}
	if err := s.persister.SavePRPending(rec); err != nil {
		s.log.Error("prpending", "persist_save_failed", "pending record was not persisted; it lives in memory until the next successful write", "pending", rec.ID, "error", err.Error())
	}
}

// Upsert records one delivery. A record whose id already
// exists is a redelivery: the stored record is returned
// unchanged with created=false and nothing is rewritten. A
// new id is stored with its version stamped and created
// reports true.
func (s *Store) Upsert(rec Record) (stored Record, created bool, err error) {
	rec.RepoKey = strings.ToLower(strings.TrimSpace(rec.RepoKey))
	if rec.Owner == "" || rec.RepoKey == "" || rec.HeadSHA == "" {
		return Record{}, false, errors.New("prpending: a record needs an owner, a repo key, and a head commit")
	}
	if rec.ID == "" {
		rec.ID = MakeID(rec.RepoKey, rec.Number, rec.HeadSHA)
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if existing, ok := s.byID[rec.ID]; ok {
		return existing, false, nil
	}
	now := s.now()
	if rec.ReceivedAt.IsZero() {
		rec.ReceivedAt = now
	}
	rec.Version = RecordVersion
	rec.UpdatedAt = now
	s.byID[rec.ID] = rec
	s.persistSave(rec)
	return rec, true, nil
}

// Get returns one record by id.
func (s *Store) Get(id string) (Record, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	rec, ok := s.byID[id]
	return rec, ok
}

// Count reports how many records the registry holds.
func (s *Store) Count() int {
	s.mu.Lock()
	defer s.mu.Unlock()
	return len(s.byID)
}

// List returns every record, newest first (ReceivedAt
// descending, id ascending as the tiebreak), the order the
// diff run engine consumes.
func (s *Store) List() []Record {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make([]Record, 0, len(s.byID))
	for _, rec := range s.byID {
		out = append(out, rec)
	}
	sortNewestFirst(out)
	return out
}

// ForPR returns every record for one pull request (one repo,
// one number), newest first: the engine claims the head of
// this list, and the review poster reads it to learn whether
// an earlier head of the same pull request was already
// posted (the incremental update rule).
func (s *Store) ForPR(repoKey string, number int) []Record {
	repoKey = strings.ToLower(strings.TrimSpace(repoKey))
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make([]Record, 0)
	for _, rec := range s.byID {
		if rec.RepoKey == repoKey && rec.Number == number {
			out = append(out, rec)
		}
	}
	sortNewestFirst(out)
	return out
}

func sortNewestFirst(recs []Record) {
	sort.Slice(recs, func(i, j int) bool {
		if !recs[i].ReceivedAt.Equal(recs[j].ReceivedAt) {
			return recs[i].ReceivedAt.After(recs[j].ReceivedAt)
		}
		return recs[i].ID < recs[j].ID
	})
}

// MarkPosted stamps what the review poster created for one
// record: a nonzero review id or comment id replaces the
// stored value, zero leaves it. It reports whether the
// record exists.
func (s *Store) MarkPosted(id string, reviewID, commentID int64) (Record, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	rec, ok := s.byID[id]
	if !ok {
		return Record{}, false
	}
	if reviewID > 0 {
		rec.PostedReviewID = reviewID
	}
	if commentID > 0 {
		rec.PostedCommentID = commentID
	}
	rec.UpdatedAt = s.now()
	s.byID[id] = rec
	s.persistSave(rec)
	return rec, true
}

// NoteRunStarted stamps the newest diff run started for
// one record (see LastRunID on Record). It follows
// MarkPosted's discipline: one locked mutation, written
// through to the persister, and it replaces the previous
// stamp unconditionally, because a start is by definition
// newer than every start before it. It deliberately does
// not touch ReviewRunID: the review claim belongs to the
// posting tail, and a fresh start must not steal or clear
// a claim another run holds. It reports the record after
// the call and whether the record exists; an empty run id
// stamps nothing and reports false.
func (s *Store) NoteRunStarted(id, runID string) (Record, bool) {
	if runID == "" {
		return Record{}, false
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	rec, ok := s.byID[id]
	if !ok {
		return Record{}, false
	}
	rec.LastRunID = runID
	rec.UpdatedAt = s.now()
	s.byID[id] = rec
	s.persistSave(rec)
	return rec, true
}

// ClaimReview claims one record for one diff run's review
// post (TODO T-H.22 wave 5b), the claim-before-posting
// discipline: the claim is stamped (and persisted) BEFORE
// any GitHub call, so a crash between claiming and posting
// leaves the claim standing as the proof an attempt was
// made, and a duplicate completion tail for the same run
// reads its own claim instead of posting again. The claim
// is idempotent for the run that holds it. It reports the
// record as it stands after the call and whether THIS run
// holds the claim: false with another run's id in
// ReviewRunID means that run claimed first, and the caller
// decides from the returned record (and that run's state)
// whether the claim may be taken over. A missing record
// reports ok=false.
func (s *Store) ClaimReview(id, runID string) (Record, bool) {
	if runID == "" {
		return Record{}, false
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	rec, ok := s.byID[id]
	if !ok {
		return Record{}, false
	}
	if rec.ReviewRunID == runID {
		return rec, true
	}
	if rec.ReviewRunID != "" {
		return rec, false
	}
	rec.ReviewRunID = runID
	rec.UpdatedAt = s.now()
	s.byID[id] = rec
	s.persistSave(rec)
	return rec, true
}

// ReassignReviewClaim moves a record's review claim from
// one run to another, compare-and-swap: the move happens
// only when the stored claim is still fromRunID, so two
// tails racing a takeover cannot both win. The caller takes
// a claim over only when the holding run is finished (its
// one posting attempt already ran), which is what keeps a
// live run's in-flight post from being duplicated. It
// reports the record after the call and whether toRunID
// holds the claim now.
func (s *Store) ReassignReviewClaim(id, fromRunID, toRunID string) (Record, bool) {
	if fromRunID == "" || toRunID == "" || fromRunID == toRunID {
		return Record{}, false
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	rec, ok := s.byID[id]
	if !ok {
		return Record{}, false
	}
	if rec.ReviewRunID != fromRunID {
		return rec, false
	}
	rec.ReviewRunID = toRunID
	rec.UpdatedAt = s.now()
	s.byID[id] = rec
	s.persistSave(rec)
	return rec, true
}
