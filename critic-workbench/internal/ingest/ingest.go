// Package ingest is the gate between staging and Cortex (PLAN S12).
//
// Nothing reaches Cortex directly. Uploads land in staging, the five
// critic panel runs over the staged material, and this package alone
// decides what is promoted. The verdict rule is mechanical, never a
// judgment call:
//
//	An upload PASSES only when its panel run completed AND zero
//	findings of ANY severity survived the evidence gate AND the
//	panel consensus is in the accept band. The gate requires a
//	clean pass: a surviving medium or low finding blocks exactly
//	like a high or critical one. (Changed 2026-10-29, hardening
//	round 2: previously medium and low findings could survive a
//	pass and consensus "mixed" passed; David's rule is that
//	uploads enter Cortex only when the critics pass everything.)
//
// Anything else is BLOCKED: the upload stays staged with its findings
// attached, nothing is promoted, and a diagnostic verdict event
// records the counts. There is no override path and no admin bypass
// in v1, by design; AttemptOverride exists only so an attempt is
// answered with a refusal and a diagnostic record, never a promotion.
//
// Promotion trust follows PLAN S11: chunks keep the trust on their
// tagging.Tags, and the only way a chunk leaves this package as
// proven_working is a passing execution proof from the verify module,
// consumed here through the ProofSource interface. A staged chunk
// that merely CLAIMS proven_working without a backing proof is
// downgraded to unverified before promotion, with a diagnostic
// warning, because unverified material must never be presented as
// fact, and claimed proof is not proof.
//
// Cortex write path, stated plainly: the live Cortex service exposes
// search only (GET /api/search, see internal/cortexclient); its
// ingest seam refuses with ErrNotImplemented because Cortex has no
// write API yet, and its IngestChunk shape cannot even carry tags or
// passports. So Promoter here is an interface, and the shipped
// implementation (promote.go) writes into the workbench's own
// SurrealDB, table ccw_cortex_chunk, in the exact chunk plus
// passport shape /api/search returns. Promotion therefore lands in
// the workbench store until Cortex exposes a write API; this package
// never claims a live Cortex write it did not make.
//
// All dependencies are consumer side interfaces defined here, so the
// staging service, the run store, and the verify module are wired in
// by the caller and this package imports none of their unfinished
// halves.
//
// Module: ingest
package ingest

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/panel"
	"criticworkbench/internal/tagging"
)

// FormatVersion is the version stamped on every record this package
// produces: decisions, results, and promoted Cortex chunks.
const FormatVersion = 1

// module is the diagnostic module name for every event emitted here.
const module = "ingest"

// Owner scopes, mirrored from tagging so callers do not have to
// import two packages for the same names.
const (
	OwnerDavid  = tagging.OwnerDavid
	OwnerChris  = tagging.OwnerChris
	OwnerShared = tagging.OwnerShared
)

// Sentinel errors. Match with errors.Is, never by message text.
var (
	// ErrNoOverride is returned by AttemptOverride, always. A blocked
	// upload does not get in because someone clicked harder (PLAN S12).
	ErrNoOverride = errors.New("ingest: no override path exists in v1; a blocked upload stays blocked")
	// ErrNoPanelRun is returned by a RunSource when an upload has no
	// panel run at all. Process turns it into a BLOCKED decision, not
	// an operational error: no run, no pass, nothing promoted.
	ErrNoPanelRun = errors.New("ingest: upload has no panel run")
	// ErrNotConfigured is returned by New when a required dependency
	// is missing.
	ErrNotConfigured = errors.New("ingest: engine is missing a required dependency")
)

// Passport is the provenance record carried on every chunk, in the
// shape the Cortex /api/search chunks return (PLAN S11): corpus,
// path, URL, license, and the date the source was pulled.
type Passport struct {
	Corpus   string    `json:"corpus"`
	Path     string    `json:"path"`
	URL      string    `json:"url"`
	License  string    `json:"license"`
	PulledAt time.Time `json:"pulled_at"`
}

// Chunk is one staged chunk offered to the gate. It is the shape the
// staging service's GateInput returns (see StagingSource): the chunk
// content plus its passport and its full S11 tags.
type Chunk struct {
	ID       string       `json:"id"`
	UploadID string       `json:"upload_id"`
	Owner    string       `json:"owner"`
	Title    string       `json:"title"`
	Heading  string       `json:"heading"`
	Text     string       `json:"text"`
	Passport Passport     `json:"passport"`
	Tags     tagging.Tags `json:"tags"`
}

// Finding mirrors the store's finding shape (internal/store.Finding)
// for one finding attached to a panel run. Findings handed to the
// gate are RE-CHECKED against the panel evidence gate inside this
// package, so a finding only counts as surviving when it carries
// evidence and an in-range confidence, whatever the source claims.
// The quote-against-material half of the gate runs at panel time
// (panel.RunPanel), before a finding is ever stored; this re-check
// is the presence and range half, applied to stored findings.
type Finding struct {
	ID         string
	RunID      string
	Owner      string
	Critic     int // the identical full-spectrum panel slot (1 to the run's panel size)
	Severity   string
	Title      string
	Evidence   string
	File       string
	Line       int
	Confidence int // 1 to 10
	// Category and ChecklistID mirror the stored finding's
	// rulebook fields (PLAN S13, TODO T-E.3): the category the
	// panel gate derived, and the rulebook item the finding
	// cites. They ride through the gate so a verdict report can
	// group and cite exactly what the panel produced. The gate's
	// own checks do not read them; survival is still decided by
	// evidence and confidence alone.
	Category    string
	ChecklistID string
	CreatedAt   time.Time
}

// Consensus is the panel's overall consensus about the material in
// one run. Only ConsensusReject is the reject band; an empty or
// unknown consensus is treated as not reported and blocks the gate,
// because the gate fails closed on anything it cannot verify.
type Consensus string

const (
	ConsensusAccept Consensus = "accept"
	ConsensusMixed  Consensus = "mixed"
	ConsensusReject Consensus = "reject"
)

// RunOutcome is one upload's panel run, as the gate consumes it:
// whether the run completed, and the findings and consensus it
// produced. It mirrors the store's run and finding records without
// importing the store.
type RunOutcome struct {
	RunID     string
	Owner     string
	Completed bool // true only when the run reached store.StatusDone
	Findings  []Finding
	Consensus Consensus
}

// Proof mirrors the verify module's execution proof
// (internal/verify.Proof) field for field, so an adapter loses
// nothing: target, when it ran, how it exited, and the hash of the
// output it produced. Only a Proof with Passed true can raise a
// chunk to proven_working.
type Proof struct {
	FormatVersion int
	Target        string
	RanAt         time.Time
	ExitCode      int
	Passed        bool
	OutputSHA256  string
	DurationMS    int64
}

// StagingSource is the staging service seam. GateInput returns the
// staged chunks for one upload, with passports and tags, exactly as
// the staging agent's contract specifies.
type StagingSource interface {
	GateInput(uploadID string) ([]Chunk, error)
}

// RunSource resolves the panel run for one owner's upload. It
// returns ErrNoPanelRun when the upload was never run.
type RunSource interface {
	RunForUpload(owner, uploadID string) (RunOutcome, error)
}

// ProofSource resolves verify module execution proofs by chunk. The
// second return value is false when the chunk has no proof at all.
// A nil ProofSource on the engine means no chunk can be proven.
type ProofSource interface {
	ProofFor(owner, chunkID string) (Proof, bool)
}

// Promoter writes promoted chunks to their destination. The shipped
// implementation writes the workbench SurrealDB (see promote.go);
// when Cortex grows a write API, a new Promoter is the only change.
type Promoter interface {
	Promote(ctx context.Context, owner string, chunks []Chunk) error
}

// StatusSink records the gate outcome back onto the staged item, so
// the Cortex Upload tab can show staged, passed and ingested, or
// blocked with findings (TODO T-8.5). Optional: a nil sink means the
// caller uses the returned Result directly.
type StatusSink interface {
	MarkPromoted(owner, uploadID string, d Decision, chunks int) error
	MarkBlocked(owner, uploadID string, d Decision) error
}

// Verdict is the gate's decision for one upload.
type Verdict string

const (
	VerdictPass    Verdict = "pass"
	VerdictBlocked Verdict = "blocked"
)

// Decision is the gate's full verdict record for one upload. On a
// block, Findings carries every finding that survived the evidence
// gate (attached to the staged item, per PLAN S12) and Blocking the
// findings that forced the block, so the owner can read exactly what
// to fix. Under the clean pass rule every surviving finding blocks,
// so on a block for findings, Blocking and Findings are the same
// set. Reasons names every failed condition in plain words.
type Decision struct {
	FormatVersion int
	UploadID      string
	RunID         string
	Owner         string
	Verdict       Verdict
	Reasons       []string
	Findings      []Finding // all findings that survived the evidence gate
	Blocking      []Finding // every surviving finding: any one of them blocks
	Consensus     Consensus
	RunCompleted  bool
	ChunkCount    int
	DecidedAt     time.Time
}

// Result is what Process returns: the decision, and, on a pass, how
// many chunks were promoted and the exact chunks as written (with
// trust resolved). On a block Promoted is 0 and Chunks is empty.
type Result struct {
	Decision Decision
	Promoted int
	Chunks   []Chunk
}

// Deps wires an Engine. Staging, Runs, and Promoter are required.
// Proofs and Status are optional. Log may be nil (a discard logger
// is used). Now may be nil (the real clock is used).
type Deps struct {
	Staging  StagingSource
	Runs     RunSource
	Proofs   ProofSource
	Promoter Promoter
	Status   StatusSink
	Log      *diag.Logger
	Now      func() time.Time
}

// Engine is the gate and promotion engine. It is safe for concurrent
// use: it keeps no mutable state of its own.
type Engine struct {
	staging  StagingSource
	runs     RunSource
	proofs   ProofSource
	promoter Promoter
	status   StatusSink
	log      *diag.Logger
	now      func() time.Time
}

// New builds an Engine from Deps, refusing a half wired engine.
func New(deps Deps) (*Engine, error) {
	if deps.Staging == nil || deps.Runs == nil || deps.Promoter == nil {
		return nil, fmt.Errorf("%w: staging, runs, and promoter are all required", ErrNotConfigured)
	}
	log := deps.Log
	if log == nil {
		log = diag.Discard(module)
	}
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	return &Engine{
		staging:  deps.Staging,
		runs:     deps.Runs,
		proofs:   deps.Proofs,
		promoter: deps.Promoter,
		status:   deps.Status,
		log:      log,
		now:      now,
	}, nil
}

// knownSeverity reports whether a severity string is one the gate
// recognizes. Severity no longer decides blocking: under the clean
// pass rule every surviving finding blocks, whatever its severity.
// An unrecognized severity blocks too, and Decide says so in its
// reasons: the gate fails closed on anything it cannot classify.
func knownSeverity(severity string) bool {
	switch strings.ToLower(strings.TrimSpace(severity)) {
	case "critical", "high", "medium", "moderate", "low", "info", "informational", "minor":
		return true
	default:
		return false
	}
}

// survives re-runs the panel evidence gate over one finding, so only
// findings with real evidence and an in-range confidence count.
func survives(f Finding) bool {
	return panel.EvidenceGate(panel.Finding{
		Title:      f.Title,
		Severity:   f.Severity,
		Evidence:   f.Evidence,
		Confidence: f.Confidence,
	})
}

// Decide applies the verdict rule to one upload's chunks and run
// outcome. It is a pure function: no I/O, no clock (DecidedAt is
// stamped by the caller), so the verdict matrix is directly
// testable. The rule, exactly (PLAN S12, David's clean pass rule):
//
//	pass = run completed
//	     AND zero surviving findings of any severity
//	     AND consensus is in the accept band
//
// By the panel to consensus mapping (see the gate runner), the
// accept band is what a panel with zero surviving findings reports,
// so the findings condition and the consensus condition agree; both
// are checked anyway, because the gate fails closed on anything it
// cannot verify. A surviving medium or low finding blocks, with the
// reason saying the gate requires a clean pass.
//
// An empty chunk list can never pass: there is nothing to promote,
// and a pass that promotes nothing would lie to the upload tab.
func Decide(owner, uploadID string, chunks []Chunk, run RunOutcome) Decision {
	d := Decision{
		FormatVersion: FormatVersion,
		UploadID:      uploadID,
		RunID:         run.RunID,
		Owner:         owner,
		Consensus:     run.Consensus,
		RunCompleted:  run.Completed,
		ChunkCount:    len(chunks),
	}
	for _, f := range run.Findings {
		if !survives(f) {
			continue
		}
		d.Findings = append(d.Findings, f)
		d.Blocking = append(d.Blocking, f)
		if !knownSeverity(f.Severity) {
			d.Reasons = append(d.Reasons, fmt.Sprintf(
				"finding %q has unrecognized severity %q; the gate fails closed on severities it cannot classify",
				f.Title, f.Severity))
		}
	}
	if len(chunks) == 0 {
		d.Reasons = append(d.Reasons, "upload has no staged chunks; nothing can be promoted")
	}
	if !run.Completed {
		d.Reasons = append(d.Reasons, "panel run did not complete")
	}
	if len(d.Findings) > 0 {
		d.Reasons = append(d.Reasons, fmt.Sprintf(
			"%d finding(s) survived the evidence gate; the gate requires a clean pass, so any surviving finding blocks promotion",
			len(d.Findings)))
	}
	switch run.Consensus {
	case ConsensusAccept:
		// The accept band: this condition passes.
	case ConsensusMixed:
		d.Reasons = append(d.Reasons,
			"panel consensus is mixed, not accept; the gate requires a clean pass")
	case ConsensusReject:
		d.Reasons = append(d.Reasons, "panel consensus is in the reject band")
	default:
		d.Reasons = append(d.Reasons, fmt.Sprintf(
			"panel consensus %q was not reported as accept; gate fails closed", run.Consensus))
	}
	if len(d.Reasons) == 0 {
		d.Verdict = VerdictPass
	} else {
		d.Verdict = VerdictBlocked
	}
	return d
}

// Process runs the full gate for one owner's upload: pull the staged
// chunks, resolve the panel run, decide, then promote on a pass or
// leave everything staged on a block. A missing panel run is a
// BLOCKED decision, not an error. Operational failures (staging or
// promoter errors, cross-owner data, invalid tags) return an error
// and promote nothing.
func (e *Engine) Process(ctx context.Context, owner, uploadID string) (Result, error) {
	if strings.TrimSpace(owner) == "" {
		e.log.Refuse(module, "gate_refused", "gate refused: owner is empty", "upload", uploadID)
		return Result{}, errors.New("ingest: owner is required")
	}
	if strings.TrimSpace(uploadID) == "" {
		e.log.Refuse(module, "gate_refused", "gate refused: upload id is empty", "owner", owner)
		return Result{}, errors.New("ingest: upload id is required")
	}

	chunks, err := e.staging.GateInput(uploadID)
	if err != nil {
		e.log.Refuse(module, "gate_input_failed", "gate input could not be read",
			"owner", owner, "upload", uploadID)
		return Result{}, fmt.Errorf("ingest: read staged chunks for upload %s: %w", uploadID, err)
	}
	for _, ch := range chunks {
		if ch.Owner != "" && ch.Owner != owner {
			e.log.Refuse(module, "owner_mismatch", "staged chunk belongs to another owner",
				"owner", owner, "upload", uploadID, "chunk", ch.ID)
			return Result{}, fmt.Errorf(
				"ingest: staged chunk %s is owned by %q, not %q; refusing the whole upload",
				ch.ID, ch.Owner, owner)
		}
		if err := ch.Tags.Validate(); err != nil {
			e.log.Refuse(module, "invalid_tags", "staged chunk tags failed validation",
				"owner", owner, "upload", uploadID, "chunk", ch.ID)
			return Result{}, fmt.Errorf("ingest: staged chunk %s has invalid tags: %w", ch.ID, err)
		}
	}

	run, err := e.runs.RunForUpload(owner, uploadID)
	if err != nil && !errors.Is(err, ErrNoPanelRun) {
		e.log.Refuse(module, "run_lookup_failed", "panel run could not be resolved",
			"owner", owner, "upload", uploadID)
		return Result{}, fmt.Errorf("ingest: resolve panel run for upload %s: %w", uploadID, err)
	}
	if errors.Is(err, ErrNoPanelRun) {
		run = RunOutcome{Owner: owner, Completed: false}
	}

	decision := Decide(owner, uploadID, chunks, run)
	decision.DecidedAt = e.now().UTC()
	if errors.Is(err, ErrNoPanelRun) {
		decision.Reasons = append([]string{"upload has no panel run; the gate cannot pass material no critic has seen"},
			decision.Reasons...)
	}

	if decision.Verdict == VerdictBlocked {
		e.log.Verdict(module, "gate_blocked", "upload blocked at the gate; nothing promoted",
			"owner", owner, "upload", uploadID, "run", decision.RunID,
			"surviving_findings", len(decision.Findings),
			"blocking_findings", len(decision.Blocking),
			"consensus", string(decision.Consensus),
			"run_completed", decision.RunCompleted)
		if e.status != nil {
			if serr := e.status.MarkBlocked(owner, uploadID, decision); serr != nil {
				e.log.Error(module, "status_failed", "blocked status could not be recorded",
					"owner", owner, "upload", uploadID)
				return Result{Decision: decision}, fmt.Errorf("ingest: record blocked status: %w", serr)
			}
		}
		return Result{Decision: decision}, nil
	}

	promoted := e.resolveTrust(owner, chunks)
	if err := e.promoter.Promote(ctx, owner, promoted); err != nil {
		e.log.Error(module, "promotion_failed", "promotion write failed after a pass verdict",
			"owner", owner, "upload", uploadID, "chunks", len(promoted))
		return Result{Decision: decision}, fmt.Errorf("ingest: promote upload %s: %w", uploadID, err)
	}
	e.log.Verdict(module, "gate_passed", "upload passed the gate and was promoted",
		"owner", owner, "upload", uploadID, "run", decision.RunID,
		"chunks", len(promoted),
		"surviving_findings", len(decision.Findings),
		"consensus", string(decision.Consensus))
	if e.status != nil {
		if serr := e.status.MarkPromoted(owner, uploadID, decision, len(promoted)); serr != nil {
			e.log.Error(module, "status_failed", "promoted status could not be recorded",
				"owner", owner, "upload", uploadID)
			return Result{Decision: decision, Promoted: len(promoted), Chunks: promoted},
				fmt.Errorf("ingest: record promoted status: %w", serr)
		}
	}
	return Result{Decision: decision, Promoted: len(promoted), Chunks: promoted}, nil
}

// resolveTrust returns the chunks exactly as they may be promoted:
// content and passport untouched, trust resolved by S11. A chunk
// with a passing verify proof is raised (or confirmed) as
// proven_working with the proof named. A chunk that claims
// proven_working with no passing proof behind it is downgraded to
// unverified. Every other trust value passes through unchanged, so
// unverified and AI generated material is promoted AS unverified and
// AI generated, never dressed up as fact.
func (e *Engine) resolveTrust(owner string, chunks []Chunk) []Chunk {
	out := make([]Chunk, len(chunks))
	for i, ch := range chunks {
		out[i] = ch
		var proof Proof
		var hasProof bool
		if e.proofs != nil && ch.ID != "" {
			proof, hasProof = e.proofs.ProofFor(owner, ch.ID)
		}
		if hasProof && proof.Passed {
			ref := proofRef(proof)
			raised, err := ch.Tags.AttachProof(ref)
			if err == nil {
				out[i].Tags = raised
				continue
			}
			e.log.Warn(module, "proof_attach_failed", "verify proof could not be attached; trust left unchanged",
				"owner", owner, "chunk", ch.ID)
			continue
		}
		if ch.Tags.Trust == tagging.TrustProvenWorking {
			downgraded := ch.Tags
			downgraded.Trust = tagging.TrustUnverified
			downgraded.ProofRef = ""
			out[i].Tags = downgraded
			e.log.Warn(module, "trust_downgraded",
				"chunk claimed proven_working with no passing verify proof; downgraded to unverified",
				"owner", owner, "chunk", ch.ID, "upload", ch.UploadID)
		}
	}
	return out
}

// proofRef names a verify proof for a chunk's ProofRef field: the
// exit code, the output hash, and when it ran, so the claim can be
// recomputed and checked later.
func proofRef(p Proof) string {
	return fmt.Sprintf("verify:target=%s exit=%d sha256=%s ran=%s",
		p.Target, p.ExitCode, p.OutputSHA256, p.RanAt.UTC().Format(time.RFC3339))
}

// AttemptOverride answers an override attempt. In v1 there is no
// override: not for the owner, not for an admin, not for anyone
// (PLAN S12). The attempt is logged as a refusal with the owner and
// upload named, ErrNoOverride is returned, and nothing is promoted,
// ever, through this path.
func (e *Engine) AttemptOverride(ctx context.Context, owner, uploadID string) error {
	e.log.Refuse(module, "override_refused",
		"override attempt refused: no override path exists in v1; the upload stays blocked until a panel run passes it",
		"owner", owner, "upload", uploadID)
	return ErrNoOverride
}
