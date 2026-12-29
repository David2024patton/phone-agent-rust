package runexec

// Gate runner (PLAN S12, TODO Phase 8): the wiring that turns a
// submitted staged upload into a gated ingest decision. The pieces
// already existed; this file connects them:
//
//	staging.Service.Submit      the upload is gate_running
//	this runner                 runs the five critic panel over the
//	                            staged chunks, exactly as runs_api.go
//	                            runs an inspection panel, and
//	                            persists the run, its findings, and
//	                            its token logs through internal/store
//	ingest.Engine.Process       decides pass or blocked and, on a
//	                            pass, promotes through the Promoter
//	staging.RecordVerdict       the only path by which the upload
//	                            leaves gate_running (promoted or
//	                            blocked, with its finding count)
//
// The runner is launched by the uploads submit handler after a
// successful Submit. It is deliberately not an override surface:
// ingest.AttemptOverride stays impossible because nothing here
// calls it and nothing here promotes except Engine.Process on a
// pass verdict.

import (
	"context"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/export"
	"criticworkbench/internal/idgen"
	"criticworkbench/internal/ingest"
	"criticworkbench/internal/mimo"
	"criticworkbench/internal/panel"
	"criticworkbench/internal/progress"
	"criticworkbench/internal/staging"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surrealdb"
	"criticworkbench/internal/verify"
)

// gateChunkID is the stable ID of one staged chunk inside its
// upload: the upload ID plus the chunk's index in GateInput order.
// Promotion and verify proofs key on it.
func gateChunkID(uploadID string, index int) string {
	return fmt.Sprintf("%s-chunk-%d", uploadID, index)
}

// gateStagingSource adapts staging.Service to ingest.StagingSource:
// the staging GateInput contract returns a GatePackage, the ingest
// engine consumes a flat chunk slice, and the conversion below is
// the whole adapter. Passport fields map one for one from the
// flatten passport the staging service stamped (Source becomes the
// ingest passport's Corpus; flatten passports carry no license, so
// License stays empty rather than inventing one).
type gateStagingSource struct {
	svc *staging.Service
}

func (s gateStagingSource) GateInput(uploadID string) ([]ingest.Chunk, error) {
	pkg, err := s.svc.GateInput(uploadID)
	if err != nil {
		return nil, err
	}
	return gateChunks(pkg), nil
}

// gateChunks converts one staging GatePackage into ingest chunks.
func gateChunks(pkg staging.GatePackage) []ingest.Chunk {
	out := make([]ingest.Chunk, 0, len(pkg.Chunks))
	for _, sc := range pkg.Chunks {
		out = append(out, ingest.Chunk{
			ID:       gateChunkID(pkg.UploadID, sc.Index),
			UploadID: pkg.UploadID,
			Owner:    pkg.Owner,
			Title:    pkg.Title,
			Text:     sc.Text,
			Passport: ingest.Passport{
				Corpus:   sc.Passport.Source,
				Path:     sc.Passport.Path,
				URL:      sc.Passport.URL,
				PulledAt: sc.Passport.PulledAt,
			},
			Tags: sc.Tags,
		})
	}
	return out
}

// staticRunSource is the ingest.RunSource for a gate run this
// runner already executed and persisted: it hands the engine the
// recorded outcome. A gate run always creates its run record first,
// so ErrNoPanelRun never legitimately occurs here.
type staticRunSource struct {
	outcome ingest.RunOutcome
}

func (s staticRunSource) RunForUpload(owner, uploadID string) (ingest.RunOutcome, error) {
	return s.outcome, nil
}

// verdictSink is the ingest.StatusSink over the staging service.
// RecordVerdict is the only path to promoted or blocked in the
// staging lifecycle, so both sink methods end there. The finding
// count recorded on the upload is the decision's surviving finding
// count (the findings the evidence gate let through), which is what
// the Cortex Upload tab reports.
type verdictSink struct {
	svc *staging.Service
}

func (s verdictSink) MarkPromoted(owner, uploadID string, d ingest.Decision, chunks int) error {
	_, err := s.svc.RecordVerdict(uploadID, true, len(d.Findings))
	return err
}

func (s verdictSink) MarkBlocked(owner, uploadID string, d ingest.Decision) error {
	_, err := s.svc.RecordVerdict(uploadID, false, len(d.Findings))
	return err
}

// gateProofSource resolves verify module execution proofs for the
// chunks of one gate run. Only a chunk that carries code can earn a
// proof: its passport path ends in one of the extensions the verify
// module can run (.sh, .bash, .py, .go). Such a chunk is written to
// a scratch file and really executed; the recorded proof, pass or
// fail, is what comes back. Every other chunk has no proof, and
// the ingest engine's trust resolution then leaves its trust
// exactly as staged. Results are cached per chunk so a chunk is
// executed at most once per gate run.
//
// Execution is opt-in per upload (audit 2026-10-29, finding N1):
// staged material is untrusted by definition, so nothing runs
// unless the submitter set the proofs flag on this upload's submit
// (GatePackage.ProofsRequested). With the flag off, ProofFor never
// executes anything. With it on, execution goes through
// verify.RunScriptEnv with a minimal scrubbed environment (see
// gateProofEnv), never the server's inherited environment, so no
// server credential can reach the child.
type gateProofSource struct {
	chunks  map[string]staging.Chunk
	enabled bool
	timeout time.Duration
	mu      sync.Mutex
	cache   map[string]ingest.Proof
	ran     map[string]bool
}

func newGateProofSource(pkg staging.GatePackage, timeout time.Duration) *gateProofSource {
	chunks := make(map[string]staging.Chunk, len(pkg.Chunks))
	for _, sc := range pkg.Chunks {
		chunks[gateChunkID(pkg.UploadID, sc.Index)] = sc
	}
	return &gateProofSource{
		chunks:  chunks,
		enabled: pkg.ProofsRequested,
		timeout: timeout,
		cache:   make(map[string]ingest.Proof),
		ran:     make(map[string]bool),
	}
}

// gateProofEnv is the complete environment a gate proof execution
// receives: a plain system PATH so the interpreters resolve, HOME
// set to the scratch directory the script runs from, and a fixed
// locale. Nothing else. In particular nothing is inherited from
// the server process, whose environment carries MIMO_API_KEY, the
// SurrealDB credentials, and the bootstrap passwords (finding N1).
func gateProofEnv(home string) []string {
	return []string{
		"PATH=/usr/local/bin:/usr/bin:/bin",
		"HOME=" + home,
		"LANG=C.UTF-8",
	}
}

// scriptExt reports whether a passport path names a script the
// verify module can execute.
func scriptExt(p string) (string, bool) {
	switch strings.ToLower(filepath.Ext(p)) {
	case ".sh", ".bash", ".py", ".go":
		return strings.ToLower(filepath.Ext(p)), true
	}
	return "", false
}

func (s *gateProofSource) ProofFor(owner, chunkID string) (ingest.Proof, bool) {
	if !s.enabled {
		// Proofs were not requested for this upload: staged code
		// is never executed, so no proof exists and no chunk can
		// be raised to proven_working by this gate run.
		return ingest.Proof{}, false
	}
	sc, ok := s.chunks[chunkID]
	if !ok {
		return ingest.Proof{}, false
	}
	if _, isScript := scriptExt(sc.Passport.Path); !isScript {
		return ingest.Proof{}, false
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.ran[chunkID] {
		p, has := s.cache[chunkID]
		return p, has
	}
	s.ran[chunkID] = true

	dir, err := os.MkdirTemp("", "ccw-gate-proof-")
	if err != nil {
		return ingest.Proof{}, false
	}
	defer os.RemoveAll(dir)
	name := filepath.Base(sc.Passport.Path)
	if name == "" || name == "." || name == string(filepath.Separator) {
		name = "chunk" + filepath.Ext(sc.Passport.Path)
	}
	path := filepath.Join(dir, name)
	if err := os.WriteFile(path, []byte(sc.Text), 0o600); err != nil {
		return ingest.Proof{}, false
	}
	vp, err := verify.RunScriptEnv(context.Background(), path, s.timeout, gateProofEnv(dir))
	if err != nil && vp.OutputSHA256 == "" {
		// A runner failure (missing interpreter, spawn error) means
		// no execution happened, so there is no proof to record.
		return ingest.Proof{}, false
	}
	proof := ingest.Proof{
		FormatVersion: vp.FormatVersion,
		Target:        sc.Passport.Path,
		RanAt:         vp.RanAt,
		ExitCode:      vp.ExitCode,
		Passed:        vp.Passed,
		OutputSHA256:  vp.OutputSHA256,
		DurationMS:    vp.DurationMS,
	}
	s.cache[chunkID] = proof
	return proof, true
}

// buildGatePromoter builds the Promoter a gate run promotes
// through. It is a package variable so tests can substitute a
// promoter over a recording fake RecordPutter. The production
// builder writes into the workbench's own SurrealDB through the
// shipped ingest.SurrealPromoter (table ccw_cortex_chunk), building
// a client from config per gate run; surrealdb.New does not dial,
// so this costs a struct, not a connection.
// BuildGatePromoter is the gate promoter construction seam.
var BuildGatePromoter = func(e *Engine) (ingest.Promoter, error) {
	if e.cfg.SurrealURL == "" || e.cfg.SurrealUser == "" {
		return nil, errors.New("gate: no workbench database configured for promotion")
	}
	client, err := surrealdb.New(e.cfg.SurrealURL, e.cfg.SurrealNS, e.cfg.SurrealDB, e.cfg.SurrealUser, e.cfg.SurrealPass, e.log)
	if err != nil {
		return nil, err
	}
	return ingest.NewSurrealPromoter(client)
}

// errPromoter is a Promoter that always fails. When no real promoter
// can be built, the gate still runs and a blocked verdict still
// records through the sink; only a pass cannot complete, and then it
// fails loudly through Process instead of promoting into the void.
type errPromoter struct{ err error }

func (p errPromoter) Promote(context.Context, string, []ingest.Chunk) error { return p.err }

// consensusFor derives the ingest engine's overall Consensus from
// what panel.RunPanel actually returns: per-critic results whose
// findings already survived the panel evidence gate. The mapping is
// mechanical and uses panel.ConsensusSortSized, whose groups count
// DISTINCT critics (a critic repeating itself cannot inflate the
// band):
//
//	reject  any finding group is unanimous (every seated
//	        critic independently raised the same defect), or any
//	        majority group contains a critical finding, or
//	        no critic succeeded at all, so nothing was actually
//	        judged and the gate fails closed;
//	accept  zero surviving findings across the whole panel;
//	mixed   anything else: surviving findings exist but only as
//	        lone-wolf groups (1 to 2 critics), or as majority
//	        groups carrying nothing critical.
//
// ingest.Decide then applies its own verdict rule on top: the run
// must have completed, zero findings of any severity may survive,
// and the consensus must be accept (the clean pass rule).
func consensusFor(results []panel.CriticResult) ingest.Consensus {
	anySuccess := false
	perCritic := make([][]panel.Finding, 0, len(results))
	total := 0
	for _, r := range results {
		if r.Err == nil {
			anySuccess = true
		}
		perCritic = append(perCritic, r.Findings)
		total += len(r.Findings)
	}
	if !anySuccess {
		return ingest.ConsensusReject
	}
	if total == 0 {
		return ingest.ConsensusAccept
	}
	for _, g := range panel.ConsensusSortSized(perCritic, len(results)) {
		switch g.Band {
		case panel.BandUnanimous:
			return ingest.ConsensusReject
		case panel.BandMajority:
			for _, f := range g.Findings {
				if strings.EqualFold(strings.TrimSpace(f.Severity), "critical") {
					return ingest.ConsensusReject
				}
			}
		}
	}
	return ingest.ConsensusMixed
}

// isGateRun reports whether a run record is a gate run.
// Gate runs are created here, in RunGate, from a staged
// upload's text: the record carries no SourceType and no
// Source, because the material was an upload, never a
// fetchable source. Every other creation door validates
// SourceType to url, repo, or text, so the empty pair is
// the gate identity the record actually carries; the
// finish-panel door keys its gate refusal on it (gate fix
// round 2, 2026-12-04).
func isGateRun(run store.Run) bool {
	return run.SourceType == "" && run.Source == ""
}

// gateRunStore is the slice of the run store the gate
// runner's landing writes through (gate fix round 7,
// 2026-12-05): the coverage receipts and their gap count,
// the finding-store settle, the critic states, the drop
// settle, and the partial landing's failure writes. It
// exists so a test can refuse exactly one of those writes
// and watch its gate_* emission fire: the concrete store
// refuses a write only when the record is missing, and
// RunGate creates the record itself moments earlier, so
// no drive could reach those branches before this seam.
// *store.Memory satisfies it; the app field of the same
// shape stands in during tests.
type gateRunStore interface {
	GetRun(owner, id string) (store.Run, error)
	SetRunCoverage(owner, id string, entries []store.CoverageEntry) (store.Run, error)
	SetRunDropCount(owner, id, reason string, n int) (store.Run, error)
	SetRunFindingStoreFailures(owner, id string, shares map[int]int) (store.Run, error)
	SetRunDropRecordFailures(owner, id string, shares map[int]int) (store.Run, error)
	UpdateRunCritics(owner, id string, states []store.CriticState, progress int) (store.Run, error)
	SetRunFailureKind(owner, id, kind string) (store.Run, error)
	SetRunFailure(owner, id, reason string) (store.Run, error)
	UpdateRun(owner, id, status string, progress int) (store.Run, error)
}

// gateRuns returns the store the gate landing writes
// through: the seam when a test installed one, the app's
// own run store otherwise.
func (e *Engine) gateRuns() gateRunStore {
	if e.gateStore != nil {
		return e.gateStore
	}
	return e.runs
}

// RunGate executes the whole gate for one submitted upload: panel
// over the staged chunks, run and findings persisted through the
// store, ingest decision, promotion or block, verdict recorded back
// onto the upload. It runs in its own goroutine from the submit
// handler and always leaves the upload in a terminal gate state
// (promoted or blocked) unless the wiring itself is broken, in
// which case the diag channel says exactly where it stopped.
func (e *Engine) RunGate(ctx context.Context, owner, uploadID string) {
	defer func() {
		if rec := recover(); rec != nil {
			e.log.Error("uploads", "gate_panic", "gate run panicked; upload left gate_running for inspection", "owner", owner, "upload_id", uploadID, "panic", fmt.Sprint(rec))
		}
	}()

	if !PanelConfigured(e.cfg) {
		// Defensive: the submit handler refuses to submit at all in
		// this state, so a gate run here means the key vanished
		// between submit and execution. Nothing is judged, no
		// verdict is recorded, and the diag event names it.
		e.log.Refuse("uploads", "gate_panel_offline", "gate run aborted: the panel is not configured on this server (no MiMo key); nothing was judged", "owner", owner, "upload_id", uploadID)
		return
	}
	pkg, err := e.h().Uploads().GateInput(uploadID)
	if err != nil {
		e.log.Refuse("uploads", "gate_input_failed", "gate run could not read the staged upload", "owner", owner, "upload_id", uploadID, "error", err.Error())
		return
	}

	var assembled strings.Builder
	for _, sc := range pkg.Chunks {
		assembled.WriteString(sc.Text)
		assembled.WriteString("\n")
	}
	title := pkg.Title
	if title == "" {
		title = uploadID
	}
	// Gate runs carry the same creation stamps as panel runs
	// (data integrity lane item 1, Critic 3, 2026-12-06): the
	// server route they judge under, its switch position, and
	// its resolved model, from birth.
	provName, provRoute, provModel := e.creationStamps(ctx, "", e.cfg.MiMoModel)
	run, err := e.runs.CreateRun(store.Run{
		ID: idgen.NewPrefixedID("run"), Owner: owner,
		Title: "Gate run: " + title, Status: store.StatusQueued,
		Provider: provName, JudgeRoute: provRoute, Model: provModel,
		PanelSize: e.cfg.PanelSize,
	})
	if err != nil {
		e.log.Refuse("uploads", "gate_run_create_failed", "gate run record was not created; upload left gate_running", "owner", owner, "upload_id", uploadID, "error", err.Error())
		return
	}
	runID := run.ID
	// Stamp the run id on the upload record at creation (API
	// contracts lane item 34, Critic 5, 2026-12-07): the MCP
	// upload door reads it back from the upload instead of
	// hunting the run store by title. A stamp failure is
	// logged and the gate carries on; the run exists either
	// way, and the door's bounded wait reports the miss.
	if _, serr := e.h().Uploads().SetGateRunID(owner, uploadID, runID); serr != nil {
		e.log.Refuse("uploads", "gate_run_stamp_failed", "gate run id was not stamped on the upload record", "owner", owner, "upload_id", uploadID, "run_id", runID, "error", serr.Error())
	}
	e.setRunState(owner, runID, store.StatusIngesting, 10, "ingesting")

	var results []panel.CriticResult
	completed := false
	if len(pkg.Chunks) == 0 {
		// Nothing was staged (every file failed to parse): there is
		// no material for the panel to see, so the run fails plainly
		// and the decision below blocks the upload on both counts.
		e.failRun(owner, runID, "gate", errors.New("upload has no staged chunks"), "text", "")
	} else {
		// The landing's writes go through the gate store
		// seam (gate fix round 7, 2026-12-05): the app's
		// own run store in production, a refusing double in
		// the emission pins.
		gs := e.gateRuns()
		e.setRunState(owner, runID, store.StatusRunning, 30, "running")
		// Stamp the rulebook the panel is about to judge against
		// (PLAN S13, TODO T-E.3), same as the runs API: gate runs
		// carry the stamp too, and a gate run the panel never
		// judged keeps the empty hash.
		if e.h().Rulebook() != nil {
			if _, err := e.runs.SetRunRulebookHash(owner, runID, e.h().Rulebook().Stamp().RegistryHash); err != nil {
				e.log.Refuse("uploads", "gate_rulebook_stamp_failed", "rulebook stamp was not stored on the gate run", "owner", owner, "run_id", runID, "error", err.Error())
			}
		}
		// Chunked dispatch, same as the runs API: the panel splits
		// the assembled text into sections and lens passes and
		// runs the five critics per (section, pass), so a
		// corpus-scale upload is gated in full instead of
		// truncating into nonsense. The factory builds one runner
		// per unit (RunPanelChunked calls it sequentially, so the
		// recorder collection needs no lock) and every critic call
		// lands its own token log entry.
		material := assembled.String()
		var recorders []*TokenRecorder
		factory := func(sec panel.Section, pass panel.Pass) (panel.Runner, error) {
			// Gate runs own no attempt: their runners build
			// under attempt zero explicitly (gate fix round
			// 2, 2026-12-05), and the clear after the panel
			// owns attempt zero to match.
			runner, recorder := BuildPanelRunner(e, 0, owner, runID, pass.MaterialFor(sec), panel.ProfileGate, pass)
			recorders = append(recorders, recorder)
			return runner, nil
		}
		// Panel budget, not the per-request timeout (see
		// executeRun): a sectioned gate run outlives
		// RequestTimeout by design. RunGate is launched on a
		// background context, so this stays fully detached.
		runCtx, cancel := context.WithTimeout(ctx, e.cfg.PanelTimeout())
		// Coverage receipts, like the main dispatch (gate fix
		// round 2, 2026-12-04): without a Coverage set in the
		// Options no coverage_gap could ever be recorded for
		// a gate run, so a panel that died between sections
		// left a record reading complete and the landing
		// below promoted an upload whole sections of which
		// were never judged.
		coverage := panel.NewCoverageSet()
		var panelErr error
		results, panelErr = panel.RunPanelChunked(runCtx, factory, panel.Options{
			Material: material, Log: e.log, Concurrency: e.cfg.PanelConcurrency,
			PanelSize: e.cfg.PanelSize,
			Rulebook:  e.h().Rulebook(),
			Coverage:  coverage,
			// Gate 3 (TODO T-H.16): the gate judges under the
			// gate profile (the document lenses plus security),
			// the same profile the factory above frames every
			// unit runner with, so the profile gate enforces
			// the boundary the prompt declares and drops
			// out-of-profile findings as
			// category_outside_profile. Security is in the set
			// on purpose: a planted credential in an upload is
			// exactly what this gate exists to block, and a
			// gate that cannot see security findings waves it
			// through.
			Profile:         panel.ProfileGate,
			MaxSectionChars: e.panelSectionChars(),
			FileSections:    e.panelFileSections(),
			RequireScenario: true,
			CallTimeout:     e.cfg.PanelCallTimeout(),
			UnitTimeout:     e.cfg.PanelUnitTimeout(),
		})
		cancel()
		// The speed guard's latch dies with the gate
		// execution (gate fix round 1, 2026-12-05): gate
		// runs never pass through executeRunCriticsOpts, so
		// no deferred clear owns their marks; without this,
		// a gate run whose panel latched the guard would
		// hold its mark for the process life. Gate runners
		// build under attempt zero explicitly, so the mark
		// owns attempt zero and this clear matches it.
		e.clearLocalJudgeThrash(runID, 0)

		for _, recorder := range recorders {
			for _, entry := range recorder.all() {
				if entry.Model == "" || entry.Model == "unknown" {
					entry.Model = e.cfg.MiMoModel
				}
				if err := e.runs.AddTokenLog(entry); err != nil {
					e.log.Refuse("uploads", "gate_token_log_failed", "gate token log was not stored", "owner", owner, "run_id", runID, "error", err.Error())
				}
			}
		}

		// Coverage receipts and the gap count land on the
		// gate record before the landing reads it, mirroring
		// the main dispatch's recount (gate fix round 2,
		// 2026-12-04): the material is split the same way the
		// run split it, the passes are the gate profile's,
		// and the seated set is the full panel at the
		// configured size (e.cfg.PanelSize, the size stamped
		// on the gate record at creation).
		{
			receipts := coverage.Receipts()
			entries := make([]store.CoverageEntry, 0, len(receipts))
			for _, r := range receipts {
				entries = append(entries, store.CoverageEntry{
					Section: r.Section, Pass: r.Pass, Critic: r.Critic,
					Findings: r.Findings, FormatVersion: r.FormatVersion,
				})
			}
			if _, err := gs.SetRunCoverage(owner, runID, entries); err != nil {
				e.log.Refuse("uploads", "gate_coverage_failed", "gate coverage receipts were not stored on the run", "owner", owner, "run_id", runID, "error", err.Error())
			}
			plan := panel.PlanPasses(panel.ProfileGate)
			passNames := make([]string, 0, len(plan.Passes))
			for _, p := range plan.Passes {
				passNames = append(passNames, p.Name)
			}
			var sections []panel.Section
			if e.panelFileSections() {
				sections = panel.SplitSectionsByFile(material, e.panelSectionChars())
			} else {
				sections = panel.SplitSections(material, e.panelSectionChars())
			}
			seated := make([]int, 0, e.cfg.PanelSize)
			for id := 1; id <= e.cfg.PanelSize; id++ {
				seated = append(seated, id)
			}
			gaps := coverage.Gaps(len(sections), passNames, seated)
			if len(gaps) > 0 {
				e.log.Warn("uploads", "gate_coverage_gap_flag", "gate coverage receipts have gaps: some material was never judged by every seated critic", "owner", owner, "run_id", runID, "gaps", len(gaps))
			}
			if _, err := gs.SetRunDropCount(owner, runID, "coverage_gap", len(gaps)); err != nil {
				e.log.Refuse("uploads", "gate_coverage_gap_failed", "gate coverage gap count was not recorded on the run", "owner", owner, "run_id", runID, "error", err.Error())
			}
		}

		anySuccess := false
		storeFailedByCritic := map[int]int{}
		for _, result := range results {
			status := "done"
			if result.Err != nil {
				status = "failed"
			} else {
				anySuccess = true
			}
			e.hub.Publish(progress.Event{RunID: runID, CriticID: result.Critic.ID, Percent: 100, Status: status})
			for i, f := range result.Findings {
				file, line := export.SplitLocation(f.Location)
				if _, err := e.runs.AddFinding(store.Finding{
					ID:          idgen.NewPrefixedID(fmt.Sprintf("finding-%d", result.Critic.ID)),
					RunID:       runID,
					Owner:       owner,
					Critic:      result.Critic.ID,
					Severity:    panel.NormalizeSeverity(f.Severity),
					Title:       f.Title,
					Evidence:    f.Evidence,
					File:        file,
					Line:        line,
					Confidence:  f.Confidence,
					Category:    f.Category,
					ChecklistID: f.ChecklistID,
				}); err != nil {
					e.log.Refuse("uploads", "gate_finding_store_failed", "gate finding was not stored", "owner", owner, "run_id", runID, "critic", result.Critic.ID, "index", i, "error", err.Error())
					storeFailedByCritic[result.Critic.ID]++
				}
			}
		}
		// Gate store failures feed the same finding_store_failed
		// count every other dispatch settles (gate fix round 2,
		// 2026-12-04), settled from this execution's per-critic
		// shares (gate fix round 4, 2026-12-05) like the main
		// dispatch's: a gate run whose finding the store refused
		// must not read complete and mint its decision from the
		// surviving subset.
		if _, err := gs.SetRunFindingStoreFailures(owner, runID, storeFailedByCritic); err != nil {
			e.log.Refuse("uploads", "gate_finding_store_count_failed", "gate finding store failure count was not recorded on the run", "owner", owner, "run_id", runID, "error", err.Error())
		}
		// Record the per-critic states like a normal run
		// (gate fix round, 2026-12-04): gate runs used to
		// record no critic states at all, so the record could
		// not even show the panel was incomplete, and the
		// landing below marked a partial panel done. With the
		// states on the record, the completeness predicate
		// judges a gate panel by the same definition as every
		// other panel.
		states := make([]store.CriticState, 0, len(results))
		doneCount := 0
		for _, result := range results {
			st := store.CriticState{ID: result.Critic.ID, Status: store.CriticDone, Percent: 100}
			if result.Err != nil {
				st.Status = store.CriticFailed
				st.Percent = 0
			} else {
				doneCount++
			}
			states = append(states, st)
		}
		progressNow := 95
		if cur, gerr := gs.GetRun(owner, runID); gerr == nil {
			progressNow = cur.Progress
		}
		if _, err := gs.UpdateRunCritics(owner, runID, states, progressNow); err != nil {
			e.log.Refuse("uploads", "gate_critic_states_failed", "gate critic states were not stored on the run", "owner", owner, "run_id", runID, "error", err.Error())
		}
		// Record the gate drops on the run (TODO T-E.3), same as
		// the runs API, so the gate run's report carries the same
		// unproven bucket. The write routes through the
		// recordDrops seam per critic (gate fix round 4,
		// 2026-12-05), and a recording failure settles directly
		// under drop_record_failed: gate runs have no flush
		// machinery to park into, so the settle is immediate.
		for _, result := range results {
			if len(result.Drops) == 0 {
				continue
			}
			dmap := make(map[string]int, len(result.Drops))
			loss := 0
			for reason, n := range result.Drops {
				dmap[string(reason)] += n
				loss += n
			}
			if len(dmap) == 0 {
				continue
			}
			if err := e.recordDrops(owner, runID, dmap); err != nil {
				e.log.Refuse("uploads", "gate_run_drops_failed", "gate drop counts were not stored on the run; the loss settles under drop_record_failed", "owner", owner, "run_id", runID, "critic", result.Critic.ID, "error", err.Error())
				if loss > 0 {
					e.settleGateDropLoss(owner, runID, result.Critic.ID, loss)
				}
			}
		}
		// The landing consults the completeness predicate
		// (gate fix round, 2026-12-04): only a complete gate
		// panel lands done and lets the decision below see
		// Completed. A partial gate panel lands failed,
		// never done, so an incomplete panel can never
		// promote an upload no matter how clean the surviving
		// critics' findings are. The zero-success shape keeps
		// the failRun path it always had.
		//
		// The panel error itself is part of the landing
		// question (gate fix round 2, 2026-12-04): when the
		// run context died between sections, the chunked
		// runner's merged results are preallocated clean
		// (every critic that judged an earlier section keeps
		// Err == nil) while panelErr is non-nil, so a landing
		// that consulted only the record could still see five
		// done states and land done. A panel-level error with
		// any success now takes the partial branch, mirroring
		// the main dispatch's treatment of the identical
		// shape; the coverage receipts recorded above name
		// the unjudged units on the record as well.
		rec, rerr := gs.GetRun(owner, runID)
		complete := rerr == nil && panelErr == nil && rec.PanelComplete()
		switch {
		case panelErr != nil && !anySuccess:
			e.failRun(owner, runID, "panel", panelErr, "text", "")
		case complete:
			// Stored verdict (data integrity lane item 6,
			// Critic 3, 2026-12-06): gate runs store the
			// verdict their completion computed, in the same
			// landing that marks them done.
			e.storeRunVerdict(owner, runID)
			e.setRunState(owner, runID, store.StatusDone, 100, "done")
			completed = true
		default:
			if mimo.IsTimeout(panelErr) {
				if _, kerr := gs.SetRunFailureKind(owner, runID, store.FailureKindTimeout); kerr != nil {
					e.log.Refuse("uploads", "gate_failure_kind_failed", "gate timeout failure kind was not stored", "owner", owner, "run_id", runID, "error", kerr.Error())
				}
			}
			reason := fmt.Sprintf("The gate panel finished incomplete: %d of %d critics reported, so this upload cannot be promoted. The finished critics' findings are saved on the gate run. A gate run cannot be finished from the run page: its material was an upload and is not stored as a run source. Submit the material as a new upload to run the gate again.", doneCount, len(results))
			if _, ferr := gs.SetRunFailure(owner, runID, reason); ferr != nil {
				e.log.Refuse("uploads", "gate_failure_reason_failed", "gate failure reason was not stored", "owner", owner, "run_id", runID, "error", ferr.Error())
			}
			if _, uerr := gs.UpdateRun(owner, runID, store.StatusFailed, progressNow); uerr != nil {
				e.log.Refuse("uploads", "gate_run_update_failed", "partial gate run state was not stored", "owner", owner, "run_id", runID, "error", uerr.Error())
			}
			e.log.Refuse("uploads", "gate_panel_incomplete", "gate panel finished incomplete; the gate run lands failed and the upload is blocked, never promoted (a gate run has no finish-panel door: its remedy is a new upload)", "owner", owner, "run_id", runID, "critics_done", doneCount, "critics_total", len(results))
		}
	}

	outcome := ingest.RunOutcome{
		RunID:     runID,
		Owner:     owner,
		Completed: completed,
		Consensus: consensusFor(results),
	}
	for _, f := range e.runs.ListFindings(owner, runID) {
		outcome.Findings = append(outcome.Findings, ingest.Finding{
			ID: f.ID, RunID: f.RunID, Owner: f.Owner, Critic: f.Critic,
			Severity: f.Severity, Title: f.Title, Evidence: f.Evidence,
			File: f.File, Line: f.Line, Confidence: f.Confidence,
			Category: f.Category, ChecklistID: f.ChecklistID,
			CreatedAt: f.CreatedAt,
		})
	}

	promoter, perr := BuildGatePromoter(e)
	if perr != nil {
		e.log.Error("uploads", "gate_promoter_unavailable", "no promoter could be built; a pass verdict cannot complete until promotion is wired", "owner", owner, "upload_id", uploadID, "error", perr.Error())
		promoter = errPromoter{err: perr}
	}
	engine, err := ingest.New(ingest.Deps{
		Staging:  gateStagingSource{svc: e.h().Uploads()},
		Runs:     staticRunSource{outcome: outcome},
		Proofs:   newGateProofSource(pkg, e.cfg.RequestTimeout()),
		Promoter: promoter,
		Status:   verdictSink{svc: e.h().Uploads()},
		Log:      e.log,
	})
	if err != nil {
		e.log.Error("uploads", "gate_engine_failed", "gate engine could not be built; upload left gate_running", "owner", owner, "upload_id", uploadID, "error", err.Error())
		return
	}
	res, err := engine.Process(ctx, owner, uploadID)
	if err != nil {
		e.log.Error("uploads", "gate_process_failed", "gate processing failed; see the ingest events above for the stage", "owner", owner, "upload_id", uploadID, "run_id", runID, "error", err.Error())
		return
	}
	e.log.Verdict("uploads", "gate_complete", "gate run complete", "owner", owner, "upload_id", uploadID, "run_id", runID,
		"verdict", string(res.Decision.Verdict), "promoted_chunks", res.Promoted, "surviving_findings", len(res.Decision.Findings))
}

// settleGateDropLoss settles one critic's unrecorded gate
// drop counts under drop_record_failed (gate fix round 4,
// 2026-12-05): gate runs have no flush machinery to park a
// failed recording into, so the settle is direct. The
// critic's share is replaced by this execution's loss for
// it (a gate execution judges its whole panel, so its loss
// IS the critic's current share); every other share on the
// record, including the unattributed share 0, stands. The
// store writer maintains the bare total as the shares' sum,
// the same total every reader reads.
func (e *Engine) settleGateDropLoss(owner, runID string, critic, loss int) {
	gs := e.gateRuns()
	rec, gerr := gs.GetRun(owner, runID)
	if gerr != nil {
		e.log.Refuse("uploads", "gate_drop_settle_read_failed", "the gate run could not be read to settle its unrecorded drop counts", "owner", owner, "run_id", runID, "critic", critic, "error", gerr.Error())
		return
	}
	shares, unattributed := rec.DropRecordFailedShares()
	if unattributed > 0 {
		shares[0] += unattributed
	}
	shares[critic] = loss
	if _, err := gs.SetRunDropRecordFailures(owner, runID, shares); err != nil {
		e.log.Refuse("uploads", "gate_drop_settle_failed", "the gate run's unrecorded drop count was not settled under drop_record_failed", "owner", owner, "run_id", runID, "critic", critic, "error", err.Error())
	}
}
