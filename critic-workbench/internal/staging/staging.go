// Package staging is the staging half of gated ingest (PLAN S12).
//
// Nothing reaches Cortex directly. Files uploaded to the workbench
// land here first, owner scoped, parsed, chunked, and stamped with
// S11 provenance (server clock ingest dates, owner tag, source kind,
// trust). From staging an upload is submitted to the five critic
// gate; only a PASS promotes it into Cortex, and that promotion half
// lives in the ingest package, which consumes staged material
// through Service.GateInput.
//
// A file that fails to parse is never dropped silently: the failure
// is recorded on the staged item as a per-file error and the upload
// still exists, visible and fixable, with zero chunks from that
// file.
//
// Module: staging
package staging

import (
	"crypto/rand"
	"encoding/hex"
	"errors"
	"fmt"
	"sort"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/flatten"
	"criticworkbench/internal/parse"
	"criticworkbench/internal/tagging"
)

// FormatVersion is the version of the Upload, FileRecord, and Chunk
// data formats. Records carry it so future versions can read old
// data.
const FormatVersion = 1

// Status is where a staged upload sits in the gate lifecycle.
type Status string

// Upload lifecycle states (PLAN S12). An upload starts staged, moves
// to gate_running when its owner submits it to the panel, and ends
// blocked (findings survive the evidence gate; stays staged, fixable
// and re-runnable) or promoted (full pass; the ingest package wrote
// it into Cortex). There is no override path in v1.
const (
	StatusStaged      Status = "staged"
	StatusGateRunning Status = "gate_running"
	StatusBlocked     Status = "blocked"
	StatusPromoted    Status = "promoted"
)

// Per-file parse error kinds recorded on FileRecord.ErrorKind.
const (
	ErrKindNeedsExtractor = "needs_extractor"
	ErrKindUnsupported    = "unsupported"
	ErrKindOversize       = "oversize"
	ErrKindEmpty          = "empty"
	ErrKindParse          = "parse"
)

// Sentinel errors. Callers should test these with errors.Is.
var (
	ErrNotFound     = errors.New("staging: not found")
	ErrInvalidOwner = errors.New("staging: invalid owner")
	ErrInvalidInput = errors.New("staging: invalid input")
	ErrInvalidState = errors.New("staging: invalid state for this operation")
	ErrNotSubmitted = errors.New("staging: upload has not been submitted to the gate")
	ErrDuplicate    = errors.New("staging: duplicate id")
)

// Chunk is one parsed, stamped unit of staged material. This is the
// contract the ingest package builds against: GateInput returns
// these, and promotion writes them to Cortex carrying Tags.
//
// Tags is the S11 provenance stamp (owner, source kind, server clock
// ingest timestamp in UTC plus the America/New_York ingest date,
// source date when known, and the trust level). Passport is the
// flatten provenance record (source name, path inside the source,
// URL when the source is remote, and the pull instant, set to the
// same server stamp as Tags.IngestedAt). Trust at staging time is
// always unverified, or ai_generated_unverified when the caller
// declares the source is AI text; proven_working can only arrive
// later through a verify proof, never at staging.
type Chunk struct {
	FormatVersion int              `json:"format_version"`
	Index         int              `json:"index"`
	Text          string           `json:"text"`
	Tags          tagging.Tags     `json:"tags"`
	Passport      flatten.Passport `json:"passport"`
}

// FileRecord is one file inside a staged upload. When Parsed is
// false, Error and ErrorKind say exactly why the file produced no
// chunks; the record is kept on the upload so the failure is visible
// on the item, never dropped.
type FileRecord struct {
	Filename  string `json:"filename"`
	SizeBytes int    `json:"size_bytes"`
	Parsed    bool   `json:"parsed"`
	Error     string `json:"error,omitempty"`
	ErrorKind string `json:"error_kind,omitempty"`
	Chunks    int    `json:"chunks"`
}

// Upload is one staged submission: a set of files from one owner,
// held for the gate. Chunk text is not carried on the Upload itself;
// it is served through GateInput so list and detail views stay
// small.
//
// CreatedAt is the server clock instant of staging, in UTC.
// IngestDate is that same instant rendered as a calendar day in
// America/New_York (David's day), matching the per-chunk stamps.
// Trust is the trust level every chunk of this upload was stamped
// with at staging time (unverified, or ai_generated_unverified when
// the caller declared AI text); it is recorded on the upload itself
// so it is reportable even when no file produced chunks.
// GateRunID is the run record the gate created for this upload,
// stamped by the gate runner at creation (API contracts lane
// item 34, Critic 5, 2026-12-07). Callers that submit an upload
// read the run id back from here instead of hunting for the run
// by title.
// FindingCount is the number of findings the gate last reported for
// this upload; it is set by RecordVerdict.
// ProofsRequested records the submitter's explicit opt-in to
// verify module execution proofs for this upload's gate run. It is
// set by SubmitWithOptions and defaults to false: submitting alone
// never executes staged code (audit 2026-10-29, finding N1). Even
// when true, proof execution runs env scrubbed in the verify
// module; the flag only decides whether execution happens at all.
type Upload struct {
	FormatVersion   int           `json:"format_version"`
	ID              string        `json:"id"`
	Owner           string        `json:"owner"`
	Title           string        `json:"title,omitempty"`
	Status          Status        `json:"status"`
	CreatedAt       time.Time     `json:"created_at"`
	IngestDate      string        `json:"ingest_date"`
	Trust           tagging.Trust `json:"trust"`
	SubmittedAt     time.Time     `json:"submitted_at,omitempty"`
	GateRunID       string        `json:"gate_run_id,omitempty"`
	ProofsRequested bool          `json:"proofs_requested,omitempty"`
	Files           []FileRecord  `json:"files"`
	ChunkCount      int           `json:"chunk_count"`
	FindingCount    int           `json:"finding_count"`
}

// GatePackage is the linkage the ingest package consumes after an
// upload is submitted: everything the gate and the promotion step
// need, nothing else. Chunks are in file order, then block order
// inside each file. A chunk's stable ID, when a consumer needs one,
// is UploadID plus its Index.
type GatePackage struct {
	UploadID string  `json:"upload_id"`
	Owner    string  `json:"owner"`
	Title    string  `json:"title,omitempty"`
	Chunks   []Chunk `json:"chunks"`
	// ProofsRequested is the submit time opt-in from the Upload,
	// carried here so the gate runner's proof source can honor it
	// without a second lookup.
	ProofsRequested bool `json:"proofs_requested,omitempty"`
}

// IncomingFile is one file handed to Stage: a name and its bytes.
type IncomingFile struct {
	Name string
	Data []byte
}

// StageOptions controls one Stage call.
type StageOptions struct {
	// Title is an optional human name for the upload.
	Title string
	// AIGenerated declares the source is AI written text. Every
	// chunk is then stamped ai_generated_unverified instead of
	// unverified (PLAN S11: AI writing is never presented as fact).
	AIGenerated bool
}

// Options configures a Service. Zero values take the defaults:
// a real-clock Tagger for America/New_York, the parse package size
// cap, and a discard diagnostic logger.
type Options struct {
	Tagger        *tagging.Tagger
	Log           *diag.Logger
	MaxParseBytes int
}

// Service is the staging store. It is safe for concurrent use. The
// in-memory maps are authoritative for the life of the process; a
// Persister (persist.go) can be attached for write-through
// durability, and persistence failures never fail an operation.
type Service struct {
	mu      sync.RWMutex
	uploads map[string]Upload
	chunks  map[string][]Chunk

	tagger        *tagging.Tagger
	log           *diag.Logger
	maxParseBytes int

	// persister and plog are set by SetPersister (persist.go). A nil
	// persister means persistence is off and staging is memory only.
	persister Persister
	plog      *diag.Logger
}

// NewService returns an empty staging service.
func NewService(opts Options) *Service {
	tagger := opts.Tagger
	if tagger == nil {
		tagger = tagging.NewTagger()
	}
	log := opts.Log
	if log == nil {
		log = diag.Discard("staging")
	}
	maxParse := opts.MaxParseBytes
	if maxParse <= 0 {
		maxParse = parse.DefaultMaxBytes
	}
	return &Service{
		uploads:       make(map[string]Upload),
		chunks:        make(map[string][]Chunk),
		tagger:        tagger,
		log:           log,
		maxParseBytes: maxParse,
	}
}

func (s *Service) now() time.Time {
	if s.tagger != nil && s.tagger.Now != nil {
		return s.tagger.Now()
	}
	return time.Now()
}

func (s *Service) loc() *time.Location {
	if s.tagger != nil && s.tagger.Loc != nil {
		return s.tagger.Loc
	}
	loc, err := time.LoadLocation("America/New_York")
	if err != nil {
		return time.UTC
	}
	return loc
}

func newUploadID() (string, error) {
	var b [8]byte
	if _, err := rand.Read(b[:]); err != nil {
		return "", fmt.Errorf("staging: generate upload id: %w", err)
	}
	return "upload-" + hex.EncodeToString(b[:]), nil
}

// classify maps a parse error onto a stable per-file error kind.
func classify(err error) string {
	switch {
	case errors.Is(err, parse.ErrNeedsExtractor):
		return ErrKindNeedsExtractor
	case errors.Is(err, parse.ErrUnsupported):
		return ErrKindUnsupported
	case errors.Is(err, parse.ErrOversize):
		return ErrKindOversize
	case errors.Is(err, parse.ErrEmpty):
		return ErrKindEmpty
	default:
		return ErrKindParse
	}
}

// Stage parses and stamps one batch of files for owner and holds
// the result for the gate. Per-file parse failures are recorded on
// the returned Upload and do not fail the call; Stage itself fails
// only when nothing can be staged at all (no files, or an owner the
// tagging rules refuse).
//
// Every chunk is stamped by the server clock through the Tagger:
// IngestedAt in UTC, IngestDate in America/New_York, source kind
// upload, no source date (an upload carries no date we trust), and
// trust unverified, or ai_generated_unverified when the caller
// declares AI text.
func (s *Service) Stage(owner string, files []IncomingFile, opts StageOptions) (Upload, error) {
	if len(files) == 0 {
		s.log.Refuse("staging", "stage_refused", "staging refused: no files", "owner", owner)
		return Upload{}, fmt.Errorf("%w: no files supplied", ErrInvalidInput)
	}
	trust := tagging.TrustUnverified
	if opts.AIGenerated {
		trust = tagging.TrustAIGenerated
	}
	// Fail closed on an owner the tagging rules refuse, before any
	// file is touched, so unstamped material can never stage behind
	// a run of parse failures.
	if _, err := s.tagger.Tag(owner, tagging.SourceKindUpload, nil, trust); err != nil {
		s.log.Refuse("staging", "stage_refused", "staging refused: tagging failed",
			"owner", owner, "error", err.Error())
		return Upload{}, err
	}

	now := s.now().UTC()
	up := Upload{
		FormatVersion: FormatVersion,
		Owner:         owner,
		Title:         strings.TrimSpace(opts.Title),
		Status:        StatusStaged,
		CreatedAt:     now,
		IngestDate:    now.In(s.loc()).Format(tagging.DateLayout),
		Trust:         trust,
	}

	var chunks []Chunk
	for _, f := range files {
		rec := FileRecord{Filename: f.Name, SizeBytes: len(f.Data)}
		text, err := parse.Parse(f.Name, f.Data, s.maxParseBytes)
		if err != nil {
			rec.Error = err.Error()
			rec.ErrorKind = classify(err)
			s.log.Refuse("staging", "file_not_parsed", "file staged with a parse error attached",
				"owner", owner, "file", f.Name, "kind", rec.ErrorKind, "error", err.Error())
			up.Files = append(up.Files, rec)
			continue
		}
		blocks, err := flatten.FlattenText(f.Name, text, len(text))
		if err != nil {
			rec.Error = err.Error()
			rec.ErrorKind = ErrKindParse
			s.log.Refuse("staging", "file_not_chunked", "file staged with a chunking error attached",
				"owner", owner, "file", f.Name, "error", err.Error())
			up.Files = append(up.Files, rec)
			continue
		}
		for _, b := range blocks {
			tags, err := s.tagger.Tag(owner, tagging.SourceKindUpload, nil, trust)
			if err != nil {
				// The tagging rules refuse this owner or stamp. Fail
				// the whole Stage closed rather than staging
				// unstamped material.
				s.log.Refuse("staging", "stage_refused", "staging refused: tagging failed",
					"owner", owner, "file", f.Name, "error", err.Error())
				return Upload{}, err
			}
			passport := b.Passport
			passport.PulledAt = tags.IngestedAt
			chunks = append(chunks, Chunk{
				FormatVersion: FormatVersion,
				Index:         len(chunks),
				Text:          b.Text,
				Tags:          tags,
				Passport:      passport,
			})
			rec.Chunks++
		}
		rec.Parsed = true
		up.Files = append(up.Files, rec)
	}
	up.ChunkCount = len(chunks)

	s.mu.Lock()
	for {
		id, err := newUploadID()
		if err != nil {
			s.mu.Unlock()
			return Upload{}, err
		}
		if _, exists := s.uploads[id]; !exists {
			up.ID = id
			break
		}
	}
	s.uploads[up.ID] = up
	s.chunks[up.ID] = chunks
	s.mu.Unlock()

	s.log.Info("staging", "staged", "upload staged",
		"owner", owner, "upload_id", up.ID, "files", len(up.Files), "chunks", up.ChunkCount)
	s.persistUpload(up.ID)
	return up, nil
}

// List returns owner's staged uploads only, oldest first.
func (s *Service) List(owner string) []Upload {
	if owner == "" {
		return nil
	}
	s.mu.RLock()
	defer s.mu.RUnlock()
	var out []Upload
	for _, up := range s.uploads {
		if up.Owner == owner {
			out = append(out, up)
		}
	}
	sort.Slice(out, func(i, j int) bool {
		if !out[i].CreatedAt.Equal(out[j].CreatedAt) {
			return out[i].CreatedAt.Before(out[j].CreatedAt)
		}
		return out[i].ID < out[j].ID
	})
	return out
}

// Get returns one upload only when it belongs to owner. An upload
// owned by someone else returns ErrNotFound, exactly like a missing
// upload, so existence never leaks across owners.
func (s *Service) Get(owner, id string) (Upload, error) {
	if owner == "" {
		return Upload{}, ErrInvalidOwner
	}
	s.mu.RLock()
	defer s.mu.RUnlock()
	up, ok := s.uploads[id]
	if !ok || up.Owner != owner {
		return Upload{}, ErrNotFound
	}
	return up, nil
}

// SubmitOptions controls one submit to the gate.
type SubmitOptions struct {
	// Proofs is the explicit per-upload opt-in to verify module
	// execution proofs during the gate run. The zero value is
	// false and false is the product default: staged code is
	// untrusted by definition, so it is executed only when the
	// submitter asked for proofs on this submit (audit 2026-10-29,
	// finding N1). When false, no staged chunk is executed at
	// all and no chunk can be raised to proven_working by the
	// run. When true, execution still runs env scrubbed through
	// verify.RunScriptEnv.
	Proofs bool
}

// Submit marks owner's upload ready for the gate and moves it to
// gate_running, with no proof execution requested. Submitting is
// allowed from staged (first run) and from blocked (re-run after a
// fix, PLAN S12). The ingest package picks the upload up through
// GateInput.
func (s *Service) Submit(owner, id string) (Upload, error) {
	return s.SubmitWithOptions(owner, id, SubmitOptions{})
}

// SubmitWithOptions is Submit with explicit options: the proofs
// opt-in is recorded on the upload (and so persists and hydrates
// with it) and travels to the gate through GateInput.
func (s *Service) SubmitWithOptions(owner, id string, opts SubmitOptions) (Upload, error) {
	if owner == "" {
		return Upload{}, ErrInvalidOwner
	}
	s.mu.Lock()
	up, ok := s.uploads[id]
	if !ok || up.Owner != owner {
		s.mu.Unlock()
		return Upload{}, ErrNotFound
	}
	if up.Status != StatusStaged && up.Status != StatusBlocked {
		s.mu.Unlock()
		s.log.Refuse("staging", "submit_refused", "submit refused: upload is not staged or blocked",
			"owner", owner, "upload_id", id, "status", string(up.Status))
		return Upload{}, fmt.Errorf("%w: cannot submit from status %q", ErrInvalidState, up.Status)
	}
	up.Status = StatusGateRunning
	up.SubmittedAt = s.now().UTC()
	up.ProofsRequested = opts.Proofs
	s.uploads[id] = up
	s.mu.Unlock()
	s.log.Verdict("staging", "submitted", "upload submitted to the gate",
		"owner", owner, "upload_id", id, "chunks", up.ChunkCount, "proofs_requested", opts.Proofs)
	s.persistUpload(id)
	return up, nil
}

// GateInput returns the staged chunks and passports for a submitted
// upload. This is the contract the ingest package consumes: it is
// called server-side, after Submit, and is deliberately not owner
// checked (the caller is the workbench's own gate runner, not a
// user request); the owning owner is carried on the returned
// GatePackage so the ingest side can keep its own writes scoped.
//
// An upload that has not been submitted returns ErrNotSubmitted; a
// missing upload returns ErrNotFound.
func (s *Service) GateInput(uploadID string) (GatePackage, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	up, ok := s.uploads[uploadID]
	if !ok {
		return GatePackage{}, ErrNotFound
	}
	if up.Status == StatusStaged {
		s.log.Refuse("staging", "gate_input_refused", "gate input refused: upload not submitted",
			"upload_id", uploadID)
		return GatePackage{}, ErrNotSubmitted
	}
	chunks := make([]Chunk, len(s.chunks[uploadID]))
	copy(chunks, s.chunks[uploadID])
	return GatePackage{UploadID: up.ID, Owner: up.Owner, Title: up.Title, Chunks: chunks, ProofsRequested: up.ProofsRequested}, nil
}

// SetGateRunID stamps the gate run's record id on an upload at
// the moment the gate creates the run (API contracts lane item
// 34, Critic 5, 2026-12-07). The stamp is the only link callers
// use to find the run afterwards: the MCP upload door reads it
// back instead of matching run titles, which two uploads sharing
// a title could cross. Owner-checked like every read: a stamp
// for another owner's upload is a not-found.
func (s *Service) SetGateRunID(owner, uploadID, runID string) (Upload, error) {
	if runID == "" {
		return Upload{}, fmt.Errorf("%w: gate run id cannot be empty", ErrInvalidInput)
	}
	s.mu.Lock()
	up, ok := s.uploads[uploadID]
	if !ok || up.Owner != owner {
		s.mu.Unlock()
		return Upload{}, ErrNotFound
	}
	up.GateRunID = runID
	s.uploads[uploadID] = up
	s.mu.Unlock()
	s.persistUpload(uploadID)
	return up, nil
}

// RecordVerdict records the gate outcome for an upload that is
// gate_running: passed true promotes it, passed false blocks it and
// keeps it staged with its finding count attached (PLAN S12: blocked
// material stays visible, fixable, re-runnable, never ingested).
// There is no override path: nothing else moves an upload to
// promoted.
func (s *Service) RecordVerdict(uploadID string, passed bool, findingCount int) (Upload, error) {
	if findingCount < 0 {
		return Upload{}, fmt.Errorf("%w: finding count cannot be negative", ErrInvalidInput)
	}
	s.mu.Lock()
	up, ok := s.uploads[uploadID]
	if !ok {
		s.mu.Unlock()
		return Upload{}, ErrNotFound
	}
	if up.Status != StatusGateRunning {
		s.mu.Unlock()
		s.log.Refuse("staging", "verdict_refused", "verdict refused: upload is not gate running",
			"upload_id", uploadID, "status", string(up.Status))
		return Upload{}, fmt.Errorf("%w: cannot record a verdict from status %q", ErrInvalidState, up.Status)
	}
	up.FindingCount = findingCount
	if passed {
		up.Status = StatusPromoted
	} else {
		up.Status = StatusBlocked
	}
	s.uploads[uploadID] = up
	s.mu.Unlock()
	s.log.Verdict("staging", "gate_verdict", "gate verdict recorded",
		"upload_id", uploadID, "status", string(up.Status), "findings", findingCount)
	s.persistUpload(uploadID)
	return up, nil
}
