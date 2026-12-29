package runexec

// verify_stage.go wires the findings verification stage
// (TODO T-H.26 pattern 2) into the run pipeline: after a
// panel's findings are stored and before the cross-check
// and verdict tail, a cheap-model verifier re-checks the
// stored findings in batches of at most eight, and the
// discipline's outcomes land back on the store (a landed
// reject deletes the finding, a downgrade rewrites its
// confidence; keeps and unanswered findings are untouched).
//
// The stage never fails a run: a verifier that errors, or
// a batch that fails, leaves those findings exactly as the
// panel filed them and says so on the diag channel. A run
// is only ever weakened by a verdict that passed the
// discipline in internal/findingverify.
//
// Resume discipline: a finish-panel resume verifies only
// the findings its rerun critics stored (opts.replace),
// because the first pass already verified its own; no
// finding is verified twice, so a downgrade can never
// stack across resumes. One exception (gate fix round 4,
// 2026-12-05): while a verify stand-down note stands on
// the run, the first pass verified NOTHING (it stood
// down), so the narrowing's premise is false and the
// resume's pass verifies the full set; see
// verifyRunFindings.

import (
	"context"
	"errors"
	"fmt"
	"net/http"
	"strings"
	"time"

	"criticworkbench/internal/depth"
	"criticworkbench/internal/findingverify"
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/mimo"
	"criticworkbench/internal/panel"
	"criticworkbench/internal/provider"
	"criticworkbench/internal/store"
)

// runFindingVerify is the stage's seam, a package variable
// in the same style as runCrosscheck so tests can
// substitute a fake verifier without a model server.
// errVerifyUnavailable marks the stage skipped, not
// failed: no verifier route is configured for the run (no
// account route and no server key), so there is nothing
// honest to verify with and the findings stand as filed.
var errVerifyUnavailable = errors.New("findingverify: no verifier route configured for this run")

// errVerifyStoodDown marks the pass stood down mid-stage
// (gate fix round 9, 2026-12-05): the execution's own
// attempt was recorded and the run closed while a batch
// was judging, so no outcome of this pass may land on
// the closed record. It is neither a stage failure nor
// a skip for lack of a route: the landing gate already
// named the stand-down on the diag ring, and the stage's
// callers end the pass in silence on it.
var errVerifyStoodDown = errors.New("findingverify: execution stood down; verification outcomes were not applied")

// RunFindingVerify is the finding verification seam.
var RunFindingVerify = func(e *Engine, owner, runID string, attempt int, material string, targets []store.Finding, guard func() bool) (findingverify.Report, error) {
	// Speed guard consult (gate fix round 1, 2026-12-05;
	// attempt-scoped, gate fix round 2, 2026-12-05): the
	// stage builds its own client, so the panel runner's
	// latch check never sees its calls. A run whose panel
	// latched the guard under the EXECUTING attempt
	// refuses here, before any verifier call is spent on
	// the thrashing judge; the refusal is the guard's
	// typed error, and the stage's callers treat it as a
	// stop already named on the diag channel (the
	// findings stand as filed), exactly the stage's
	// failure shape minus a second refusal line. The
	// attempt is threaded from the execution, the same
	// way the landing-gate closure travels: a superseded
	// execution's leftover mark must not stand down the
	// live attempt's verification.
	if _, stopped := e.thrashStopForStage(owner, runID, "verify", attempt); stopped {
		return findingverify.Report{FormatVersion: findingverify.FormatVersion}, errLocalJudgeThrash
	}
	key := e.cfg.MiMoAPIKey
	if stored, ok := e.h().MiMoKey(context.Background()); ok {
		key = stored
	}
	// The verifier is a cheap job and rides the cheap
	// route, exactly as the cross-check does: the account
	// route when the run resolved one, else the server's
	// grunt model.
	var client mimo.API
	model := e.cfg.MiMoGruntModel
	if settings, ok := e.panelSettingsFor(runID); ok && settings.route.name != "" && settings.route.name != provider.Server {
		route := settings.route
		if route.model != "" {
			model = route.model
		}
		if route.endpoint == "" && route.name == provider.MiMo {
			route.endpoint = e.cfg.MiMoBaseURL
		}
		client = newProviderClient(route, model, e.cfg.PanelCallTimeout(), e.log, guardLimitsFromConfig(e.cfg))
	} else if settings, ok := e.panelSettingsFor(runID); ok && settings.route.judgeRoute != "" {
		// Judge route switch (2026-11-14): a server-route
		// run's verifier rides the same switch position the
		// panel judged through: the grunt model on a MiMo
		// position, the local model itself on the local
		// position, which has no cheaper sibling.
		route := settings.route
		vmodel := model
		if route.judgeRoute == judgeroute.Local {
			vmodel = route.model
		}
		mc := mimo.NewClient(route.endpoint, route.apiKey, vmodel)
		mc.HTTPClient = &http.Client{Timeout: e.cfg.PanelCallTimeout()}
		client = mc
	} else {
		if key == "" {
			// No account route and no server key: the
			// stage has no model to call. Skip plainly
			// rather than dialing an endpoint that can
			// only refuse.
			return findingverify.Report{FormatVersion: findingverify.FormatVersion}, errVerifyUnavailable
		}
		mc := mimo.NewClient(e.cfg.MiMoBaseURL, key, model)
		mc.HTTPClient = &http.Client{Timeout: e.cfg.PanelCallTimeout()}
		client = mc
	}
	recorder := &TokenRecorder{}
	// The per-call diagnostic's route descriptor (Lane 6
	// item 3): the verifier's calls are judge calls too,
	// and each one leaves its panel_critic_call event.
	callRoute, callEndpoint := "", ""
	if settings, ok := e.panelSettingsFor(runID); ok {
		callRoute = settings.route.name
		callEndpoint = settings.route.endpoint
	}
	chat := func(ctx context.Context, system, user string) (string, error) {
		// The latch consult rides the call itself too,
		// under the same executing attempt: the head
		// consult above refuses a standing own-attempt
		// mark before the stage starts, and this per-call
		// consult keeps every batch behind the same scope,
		// so no path through the stage can spend past a
		// latch its own attempt set. An earlier execution's
		// mark is never this attempt's stop.
		if _, stopped := e.thrashStopForStage(owner, runID, "verify", attempt); stopped {
			return "", errLocalJudgeThrash
		}
		callStart := time.Now()
		res, err := client.Chat(ctx, []mimo.Message{
			{Role: "system", Content: system},
			{Role: "user", Content: user},
		})
		e.logPanelCriticCall(owner, runID, 0, "verify", callRoute, callEndpoint, model, client, res, err, time.Since(callStart))
		if err != nil {
			return "", err
		}
		recorder.add(owner, runID, res.Model, res.Usage)
		return res.Content, nil
	}
	ctx, cancel := context.WithTimeout(context.Background(), e.cfg.PanelTimeout())
	defer cancel()

	forms := make([]panel.Finding, 0, len(targets))
	for _, f := range targets {
		forms = append(forms, panel.Finding{
			Title: f.Title, Severity: f.Severity, Lens: f.Category,
			Category: f.Category, ChecklistID: f.ChecklistID,
			Evidence: f.Evidence, Confidence: f.Confidence,
			Scenario: f.Scenario,
			Location: fmt.Sprintf("%s:%d", f.File, f.Line),
		})
	}
	total := findingverify.Report{FormatVersion: findingverify.FormatVersion}
	var batchErrs []string
	offset := 0
	for bi, batch := range findingverify.Shard(forms, findingverify.MaxBatch) {
		verdicts, err := findingverify.VerifyBatch(ctx, chat, batch)
		if err != nil {
			if errors.Is(err, errLocalJudgeThrash) {
				// The guard stopped the stage mid-pass:
				// the stop is already named, and the
				// typed error reaches the caller as the
				// stage's outcome, not as a batch failure
				// among batch failures.
				return total, errLocalJudgeThrash
			}
			batchErrs = append(batchErrs, fmt.Sprintf("batch %d: %v", bi+1, err))
			total.Checked += len(batch)
			total.Unanswered += len(batch)
			total.Kept += len(batch)
			offset += len(batch)
			continue
		}
		outcomes, rep := findingverify.Outcomes(batch, verdicts, material)
		// Interior landing gate (gate fix round 9,
		// 2026-12-05): the outcomes loop below is the
		// stage's store section (a reject deletes the
		// finding, a downgrade rewrites its confidence),
		// and the batch call above ran on a context the
		// reap's cancel never reaches, so the watchdog
		// can close the run while this batch was judging.
		// A stood-down pass applies no outcome of this or
		// any later batch and stores no token logs.
		if guard != nil && !guard() {
			return total, errVerifyStoodDown
		}
		for i, oc := range outcomes {
			stored := targets[offset+i]
			switch oc.Effective {
			case findingverify.ActionReject:
				if derr := e.runs.DeleteFinding(owner, stored.ID); derr != nil {
					e.log.Refuse("runs", "verify_delete_failed", "a verified rejection could not remove the stored finding", "owner", owner, "run_id", runID, "finding_id", stored.ID, "error", derr.Error())
				}
			case findingverify.ActionDowngrade:
				if oc.Confidence != stored.Confidence {
					if _, uerr := e.runs.UpdateFindingConfidence(owner, stored.ID, oc.Confidence); uerr != nil {
						e.log.Refuse("runs", "verify_downgrade_failed", "a verified downgrade could not be stored", "owner", owner, "run_id", runID, "finding_id", stored.ID, "error", uerr.Error())
					}
				}
			}
		}
		total.Checked += rep.Checked
		total.Kept += rep.Kept
		total.Downgraded += rep.Downgraded
		total.Rejected += rep.Rejected
		total.RejectsDowngraded += rep.RejectsDowngraded
		total.Unanswered += rep.Unanswered
		offset += len(batch)
	}
	for _, entry := range recorder.all() {
		if entry.Model == "" || entry.Model == "unknown" {
			entry.Model = model
		}
		if lerr := e.runs.AddTokenLog(entry); lerr != nil {
			e.log.Refuse("runs", "token_log_failed", "verification token log was not stored", "owner", owner, "run_id", runID, "error", lerr.Error())
		}
	}
	if len(batchErrs) > 0 {
		return total, fmt.Errorf("findingverify: %d batch(es) failed: %v", len(batchErrs), batchErrs)
	}
	return total, nil
}

// verifyPartialNotePrefix opens the partial-verify note
// (noteVerifyPartial below); the stand-down note reads
// it to decide whether it may write at all (gate fix
// round 5).
const verifyPartialNotePrefix = "findings verification ran but did not complete:"

// noteVerifyThrashStop records a verify stand-down on
// the run record's stage board (gate fix round 2,
// 2026-12-05): a stand-down used to leave no trace on
// the record at all, so a reader could not tell the
// findings were never verified, let alone why. The note
// rides the existing stage machinery, on the evidence
// stage the verification belongs to, naming the speed
// guard as the cause; the diag ring keeps the measured
// detail. The failure email renders the record's stage
// lines verbatim, and since gate fix round 3 the run
// page's stage board honors this entry too: its evidence
// derivation reads a recorded skipped entry with a
// non-empty detail (stage_board.dart), so the stand-down
// shows on the run page as a skipped evidence box naming
// the guard.
//
// A standing PARTIAL note outranks this one (gate fix
// round 5, 2026-12-05): an earlier attempt's partial
// verify rewrote the note to the partial truth (some
// findings checked, the rest unverified), and a fresh
// stand-down restoring the never-ran wording would be
// false for the checked subset and would destroy the
// partial record. The partial note is left standing: it
// is the fuller truth and already names the unverified
// remainder, so a combined text would add length, not
// information. The adversarial pass's own partial
// restatement ranks the same way (gate fix round 12,
// 2026-12-05): it records high and critical findings
// actually checked by a pass that ran, and the never-ran
// wording would be just as false for that subset.
//
// The class check's read error direction is the other
// five writers' (gate fix round 20, 2026-12-06): a
// failed read returns WITHOUT writing. This writer used
// to fall through on error and write the never-ran
// wording over whatever note stood, so a transiently
// failed check read destroyed a standing partial or
// adversarial-partial note: the one unsafe error
// direction among the six writers. Silence loses no
// record: the stand-down is already named on the diag
// channel by the guard consult that produced the typed
// error this writer answers. The check read routes
// through the readRun seam under the same verify_note
// purpose as the ordinary pass's head read, so the
// direction is failable by name in a test.
func (e *Engine) noteVerifyThrashStop(owner, runID string) {
	run, err := e.readRunRecord(readPurposeVerifyNote, owner, runID)
	if err != nil || verifyNoteIsPartial(run) || verifyNoteIsAdversarialPartial(run) {
		return
	}
	e.MarkStage(owner, runID, store.StageEvidence, store.StageSkipped, "findings verification did not run: the local judge speed guard stopped this run; findings stand as filed, unverified")
}

// verifyNoteIsPartial reports whether the run's standing
// verify note is the partial one (factored out in gate
// fix round 6, 2026-12-05): the note recording a pass
// that RAN and checked a counted subset. The guard note
// and the unavailable note both say verification never
// ran; the partial note says it ran partway, which is
// the fuller truth and outranks any never-ran rewrite.
func verifyNoteIsPartial(run store.Run) bool {
	for _, st := range run.Stages {
		if st.ID == store.StageEvidence && strings.HasPrefix(st.Detail, verifyPartialNotePrefix) {
			return true
		}
	}
	return false
}

// verifyAdversarialPartialNotePrefix opens the note the
// adversarial pass leaves after its own partial pass
// (noteVerifyAdversarialPartial below). It is
// deliberately NOT the partial prefix: the note records
// a SUBSET pass (the high and critical findings), not
// the ordinary pass's counted subset, so
// verifyNoteIsPartial stays false for it. That keeps its
// lifecycle honest in both directions: the subset-clear
// restatement gives it its own count-free restatement
// when a clear destroys part of the subset it describes
// (gate fix round 13, 2026-12-05: round 12 exempted it
// for carrying no counts, but the set it describes goes
// stale exactly as a counted set does), and a later
// adversarial success still retires it under the round
// 11 rule: while such a note stands, the pass's resume
// narrowing is suppressed (gate fix round 13,
// 2026-12-05), so the retiring success covered the full
// high and critical set the note describes, unlike a
// true partial note, whose ordinary-pass record an
// adversarial subset success cannot speak for.
const verifyAdversarialPartialNotePrefix = "findings verification ran on the high and critical findings but did not complete:"

// verifyNoteIsAdversarialPartial reports whether the
// run's standing verify note is the adversarial pass's
// own partial restatement (gate fix round 12,
// 2026-12-05). The note is a ran-partway record like the
// partial note, so the never-ran writers preserve it the
// same way (noteVerifyThrashStop, noteVerifyUnavailable):
// a pass that checked nothing, or never ran, must not
// erase the record of findings actually checked.
func verifyNoteIsAdversarialPartial(run store.Run) bool {
	for _, st := range run.Stages {
		if st.ID == store.StageEvidence && strings.HasPrefix(st.Detail, verifyAdversarialPartialNotePrefix) {
			return true
		}
	}
	return false
}

// noteVerifyUnavailable records an unavailable verify
// pass over a standing GUARD note (gate fix round 6,
// 2026-12-05): the ordinary pass's unavailable branch
// used to return without touching the note, so when the
// final attempt's verification never ran for lack of a
// route, the record kept blaming the speed guard for a
// stop that was not that attempt's cause. The note is
// rewritten to the unavailable truth in the stand-down
// writer's shape: still a skipped evidence entry with a
// non-empty detail, so it still counts as standing
// (verifyNoteStands) for the narrowing suppression and
// the honest-retirement rule, and it does not carry the
// partial prefix, so nothing mistakes it for a counted
// partial pass. A standing PARTIAL note is left alone:
// it records findings actually checked, the fuller
// truth, while this pass checked nothing. The
// adversarial pass's own partial restatement is left
// alone for the same reason (gate fix round 12,
// 2026-12-05). With no note standing nothing is written:
// the unavailable pass's diag line already names the
// skip, and ordinary runs carry no recorded evidence
// entry.
func (e *Engine) noteVerifyUnavailable(owner, runID string) {
	run, err := e.runs.GetRun(owner, runID)
	if err != nil || !verifyNoteStands(run) || verifyNoteIsPartial(run) || verifyNoteIsAdversarialPartial(run) {
		return
	}
	e.MarkStage(owner, runID, store.StageEvidence, store.StageSkipped, "findings verification did not run: no verifier route is configured for this run; findings stand as filed, unverified")
}

// noteVerifyPartial updates a standing verify note after
// a pass that RAN but did not complete (gate fix round 4,
// 2026-12-05): the stand-down text ("did not run: the
// local judge speed guard stopped this run") goes stale
// the moment a later attempt's verification runs and ends
// partial on batch errors, and since the stage board
// honors the recorded note, the run page would keep
// blaming the guard for a pass that actually ran. The
// note is rewritten to the truthful state: verification
// ran, checked the subset it checked, and did not
// complete, with no speed-guard wording. The entry stays
// skipped, so the board keeps showing the evidence box
// skipped with the true detail. Only a standing note is
// updated: a partial pass on a run that never stood down
// writes no evidence entry (its partial state already
// rides the verify_stage_partial diag line, and ordinary
// runs carry no recorded evidence entry for the board to
// read, so there is nothing to reconcile or duplicate).
func (e *Engine) noteVerifyPartial(owner, runID string, checked, total int) {
	run, err := e.runs.GetRun(owner, runID)
	if err != nil || !verifyNoteStands(run) {
		return
	}
	e.MarkStage(owner, runID, store.StageEvidence, store.StageSkipped, fmt.Sprintf("%s %d of %d findings were checked; the rest stand as filed, unverified", verifyPartialNotePrefix, checked, total))
}

// noteVerifyAdversarialPartial restates a standing GUARD
// note after the adversarial pass ran and did not
// complete, in the shapes where that pass is the note's
// only owner (gate fix round 12, 2026-12-05): the guard
// note's claim (verification did not run, the speed
// guard stopped it) goes stale the moment the run's only
// verification pass runs and ends partial on batch
// errors, the adversarial sibling of the staleness round
// 4 fixed for the ordinary pass. The restatement is
// count-free and subset-honest, in the shape of
// noteVerifyPartialAfterSubsetClear's discipline: the
// counted noteVerifyPartial text would misstate the set
// (its counts describe an ordinary pass over the full
// finding set, and this pass judged only the high and
// critical findings), so the note says verification ran
// on exactly that subset and did not complete, with no
// counts and no never-ran claim. Only a guard note is
// restated: a standing PARTIAL note is never touched
// (it records findings an ordinary pass actually
// checked, the fuller truth), and a note already
// carrying this restatement already states this pass's
// truth. With no note standing nothing is written: the
// pass's own adversarial_verify_partial diag line is its
// record, exactly as the ordinary partial pass writes no
// entry on a noteless run.
func (e *Engine) noteVerifyAdversarialPartial(owner, runID string) {
	run, err := e.runs.GetRun(owner, runID)
	if err != nil || !verifyNoteStands(run) || verifyNoteIsPartial(run) || verifyNoteIsAdversarialPartial(run) {
		return
	}
	e.MarkStage(owner, runID, store.StageEvidence, store.StageSkipped, verifyAdversarialPartialNotePrefix+" the adversarial pass ended partway; the unverified remainder stands as filed, unverified")
}

// noteVerifyAdversarialPartialAfterSubsetClear restates
// a standing ADVERSARIAL PARTIAL note after a launch
// path cleared a SUBSET of the findings the note
// describes (gate fix round 13, 2026-12-05): the note
// carries no counts, so round 12 exempted it from the
// subset-clear restatement on the ground that it had
// nothing to go stale. Its text still describes a SET,
// the high and critical findings the adversarial pass
// checked, and that set goes stale exactly as a counted
// one does: when a subset clear destroys part of it
// (the resume starter clears the rerun critics'
// findings; the finish door's prep clears the failed
// critics'; the from-start starter clears every kept
// critic's) and the fresh attempt's verify then ends in
// a non-rewriting outcome (an unavailable pass preserves
// this note; a stand-down preserves it), the terminal
// record would claim a partway pass ran over the
// standing high and critical findings when the standing
// set's verification never ran, and the final attempt's
// actual cause would appear nowhere. The rewrite keeps
// the adversarial partial prefix, so the note keeps its
// class exactly (still not partial, still preserved by
// the never-ran writers, still retired by an
// adversarial success under the round 11 rule), but it
// carries the re-judging: a later attempt re-judged
// part of the set, so the findings the pass checked no
// longer all stand. removedSubset counts only the
// cleared findings inside the note's own subset (high
// or critical; engine findings are spared by every
// clear and are not counted), computed by the call
// sites from their pre-clear snapshots beside the
// counted set's. A clear that removed none of the
// subset does not call this (or calls it with zero):
// the note's account of its subset still stands exactly.
func (e *Engine) noteVerifyAdversarialPartialAfterSubsetClear(owner, runID string, removedSubset int) {
	if removedSubset <= 0 {
		return
	}
	run, err := e.runs.GetRun(owner, runID)
	if err != nil || !verifyNoteIsAdversarialPartial(run) {
		return
	}
	e.MarkStage(owner, runID, store.StageEvidence, store.StageSkipped, verifyAdversarialPartialNotePrefix+" a later attempt re-judged part of the set, so the findings this pass checked no longer all stand; the unverified remainder stands as filed, unverified")
}

// noteVerifyPartialAfterSubsetClear restates a standing
// PARTIAL note count-free after a launch path cleared a
// SUBSET of the set the note counted (gate fix round 8,
// 2026-12-05, for the resume paths; gate fix round 9,
// 2026-12-05, for the from-start starter's partial
// clear): every subset-clearing launch path destroys
// part of the counted set (the resume starter clears the
// rerun critics' findings; the finish door's prep clears
// the failed critics'; the from-start starter clears
// every kept critic's findings and excludes the rest),
// so the note's numbers describe findings that no longer
// stand, and when the new attempt's verify then ends in
// a non-rewriting outcome (an unavailable pass leaves a
// partial note standing; a stand-down preserves it) the
// stale counts would reach the terminal record and both
// its readers, the stage board and the failure email,
// verbatim. The rewrite keeps the partial prefix, so the
// note still counts as standing and as partial
// (verifyNoteStands and verifyNoteIsPartial behave
// exactly as before: the resume narrowing stays
// suppressed, and a later full-set success still retires
// it), but it carries no counts: verification ran and
// did not complete, and a later attempt re-judged part
// of the set. A clear that removed nothing does not
// call this (or calls it with zero): the note's counts
// still describe the standing set exactly and stand
// untouched.
func (e *Engine) noteVerifyPartialAfterSubsetClear(owner, runID string, removed int) {
	if removed <= 0 {
		return
	}
	run, err := e.runs.GetRun(owner, runID)
	if err != nil || !verifyNoteIsPartial(run) {
		return
	}
	e.MarkStage(owner, runID, store.StageEvidence, store.StageSkipped, verifyPartialNotePrefix+" a later attempt re-judged part of the set, so the counts the earlier pass recorded no longer describe the standing findings; the unverified remainder stands as filed, unverified")
}

// verifyNoteStands reports whether a verify outcome note
// stands on the run's recorded evidence stage (gate fix
// round 4, 2026-12-05): a skipped evidence entry with a
// non-empty detail. The note's only writers are this
// stage's own (noteVerifyThrashStop, noteVerifyPartial,
// noteVerifyUnavailable,
// noteVerifyPartialAfterSubsetClear,
// noteVerifyAdversarialPartial, and
// noteVerifyAdversarialPartialAfterSubsetClear), so the
// shape is exact:
// ordinary
// runs carry no recorded evidence entry at all, and no
// other stage writes this entry.
func verifyNoteStands(run store.Run) bool {
	for _, st := range run.Stages {
		if st.ID == store.StageEvidence && st.Status == store.StageSkipped && strings.TrimSpace(st.Detail) != "" {
			return true
		}
	}
	return false
}

// clearVerifyThrashNote retires a stand-down note an
// earlier attempt left on the recorded evidence stage
// (gate fix round 3, 2026-12-05): a verification pass
// that actually runs proves the note's claim ("did not
// run") false for the run's final state, and the stage
// board honors a standing skipped note (stage_board.dart
// reads it when it derives the evidence box), so leaving
// it would show a recovered run's evidence box as skipped
// forever. The entry is rewritten as done with no
// detail, which the board's derivation treats exactly
// like no entry. Only a standing note is touched:
// ordinary runs, which never carry the note, gain no
// recorded evidence entry from this.
// Retirement discipline (gate fix round 4, 2026-12-05):
// the round 3 shape retired the note on ANY successful
// pass, but a resume-narrowed pass verifies only the
// rerun critics' findings and the adversarial pass only
// high and critical ones, so either could erase the
// stand-down although the full set was never verified in
// any attempt. Retirement belongs to moments that cover
// the FULL finding set. The ordinary pass is one, and
// only when that pass covered the full set (see
// verifyRunFindings: a standing note suppresses the
// resume narrowing, so a resume's full-set success is
// exactly the honest retirement). The from-start retry
// starter is the other (gate fix round 6, 2026-12-05):
// at the moment it clears the full finding set, the
// note's counts describe a set that no longer exists,
// and the fresh attempt's verify writes the entry fresh
// under the noteless discipline. One more moment, of a
// different kind (gate fix round 11, 2026-12-05): on a
// run the ordinary pass can never serve (quick depth,
// or VerifyFindings off), the adversarial pass is the
// only verification the run gets, and its success
// retires a standing guard note there; see
// verifyHighCriticalAdversarial. The same ownership
// covers the empty finding set (gate fix round 15,
// 2026-12-05): where the adversarial pass owns the
// note and no findings stand at all, its empty-target
// return retires the note too, because zero findings
// leave nothing unverified for the note to describe.
func (e *Engine) clearVerifyThrashNote(owner, runID string) {
	run, err := e.runs.GetRun(owner, runID)
	if err != nil {
		return
	}
	if verifyNoteStands(run) {
		e.MarkStage(owner, runID, store.StageEvidence, store.StageDone, "")
	}
}

// verifyNoteLands reports whether a verify pass may
// still write its note (gate fix round 8, 2026-12-05):
// the pass's landing gate, the same guard the seam's
// interior consults after a successful batch. Every note
// write in both verify functions is gated on it: a pass
// whose execution no longer lands current (a watchdog
// reap closed its attempt and a successor is live)
// writes nothing and ends in silence, the stood-down
// discipline, instead of writing its note onto the
// closed record, possibly after the successor's starter
// retired the standing note. The interior gate alone
// could not promise this: it is consulted only after a
// SUCCESSFUL batch, so a pass ending on batch errors
// reached its note writes ungated. A nil guard is the
// direct-call shape (tests, the ingest gate): no
// execution can supersede it, so it lands.
func verifyNoteLands(guard func() bool) bool {
	return guard == nil || guard()
}

// verifyRunFindings runs the stage for one run about to
// enter its verdict tail. It reads the run's stored
// findings, narrows them on a resume to the rerun critics'
// findings (unless a verify note stands: gate fix round
// 4, see the body), and hands them to the stage seam.
// Every failure mode degrades to "findings stand as
// filed" plus a diag line; this function cannot fail a
// run.
func (e *Engine) verifyRunFindings(owner, runID, material string, opts runExecOpts, guard func() bool) {
	targets := e.runs.ListFindings(owner, runID)
	// The resume narrowing is suppressed while a verify
	// note stands (gate fix round 4, 2026-12-05): the
	// narrowing's premise is that the first pass verified
	// its own findings, and a standing note records that
	// the earlier pass stood down (or ended partial), so
	// its findings were never fully verified in any
	// attempt. A resume under a standing note verifies
	// the full set, which is also what makes the note's
	// retirement on success honest (below).
	//
	// A failed head read counts the note as standing
	// (gate fix round 20, 2026-12-06): the read used to
	// default noteStands to false on error, so a
	// transiently failed read on a resume narrowed the
	// pass to the rerun slice, and the partial branch
	// below then rewrote a standing counted note with
	// the slice as its denominator, silently dropping
	// the preserved critics' findings from the note's
	// accounting. Assuming the note stands can only
	// widen the pass to the full set: every downstream
	// writer and retirer re-reads the record and
	// re-tests the note on its own read (noteVerifyPartial
	// tests verifyNoteStands; the retirements go through
	// clearVerifyThrashNote, which re-tests it too), so
	// the assumption can never retire or overwrite a
	// note that is not there. The head read routes
	// through the readRun seam (purpose verify_note) so
	// a test can fail exactly this read and pin the
	// degradation; its failure carries no emission, it
	// only widens, the adversarial_note discipline.
	noteStands := false
	if run, rerr := e.readRunRecord(readPurposeVerifyNote, owner, runID); rerr == nil {
		noteStands = verifyNoteStands(run)
	} else {
		noteStands = true
	}
	narrowed := opts.resume && !noteStands
	if narrowed {
		kept := targets[:0]
		for _, f := range targets {
			if opts.replace[f.Critic] {
				kept = append(kept, f)
			}
		}
		targets = kept
	}
	if len(targets) == 0 {
		// An empty target set under a standing note is
		// the empty finding set (gate fix round 5,
		// 2026-12-05): the narrowing is suppressed while
		// a note stands, so targets can only be empty
		// here when the run holds no findings at all.
		// Retire the note before returning: the full set,
		// all zero of it, has nothing unverified, and the
		// early return used to strand the note forever,
		// blaming the speed guard on a run with nothing
		// to verify.
		if noteStands && verifyNoteLands(guard) {
			e.clearVerifyThrashNote(owner, runID)
		}
		return
	}
	rep, err := RunFindingVerify(e, owner, runID, opts.attempt, material, targets, guard)
	if errors.Is(err, errVerifyStoodDown) {
		// Stood down mid-pass (gate fix round 9,
		// 2026-12-05): the landing gate named it on the
		// ring; the findings stand exactly as the panel
		// filed them and the stage claims nothing.
		return
	}
	if errors.Is(err, errLocalJudgeThrash) {
		// The speed guard stopped the run's judge during
		// its panel (gate fix round 1, 2026-12-05): the
		// consult named the stop on the diag channel, the
		// findings stand exactly as filed, and the stage
		// claims nothing. The stand-down is also noted on
		// the run's stage board (gate fix round 2,
		// 2026-12-05), so the record itself says the
		// findings were never verified, and why.
		if verifyNoteLands(guard) {
			e.noteVerifyThrashStop(owner, runID)
		}
		return
	}
	if errors.Is(err, errVerifyUnavailable) {
		e.log.Info("runs", "verify_stage_skipped", "findings verification stage skipped: no verifier route is configured for this run; findings stand as filed", "owner", owner, "run_id", runID, "checked", rep.Checked)
		// A standing guard note is rewritten to this
		// pass's truth (gate fix round 6, 2026-12-05):
		// the guard did not stop THIS attempt, the
		// missing route did. A partial note stands
		// untouched; the helper owns the distinction.
		if verifyNoteLands(guard) {
			e.noteVerifyUnavailable(owner, runID)
		}
		return
	}
	if err != nil {
		e.log.Warn("runs", "verify_stage_partial", "the findings verification stage did not complete; unverified findings stand as filed", "owner", owner, "run_id", runID, "checked", rep.Checked, "error", err.Error())
		// A standing note from an earlier stand-down is
		// stale now (gate fix round 4, 2026-12-05): this
		// pass ran, so the note is updated to the partial
		// truth instead of still claiming the guard
		// stopped verification before it started. The
		// note's numerator is the findings that actually
		// received a verdict (gate fix round 5,
		// 2026-12-05): the report's Checked counts a
		// failed batch's full length alongside its
		// Unanswered (runFindingVerify's accounting, and
		// findingverify.Outcomes does the same), so
		// passing Checked raw let the note claim every
		// finding was checked on a pass that failed
		// partway, with "the rest" empty.
		answered := rep.Checked - rep.Unanswered
		if answered < 0 {
			answered = 0
		}
		if verifyNoteLands(guard) {
			e.noteVerifyPartial(owner, runID, answered, len(targets))
		}
		return
	}
	// Retirement (gate fix round 4, 2026-12-05): only a
	// pass over the FULL finding set retires the note. A
	// narrowed pass (a resume with no note standing, the
	// only narrowing left) has no note to retire; the
	// guard states the rule rather than relying on that.
	if !narrowed && verifyNoteLands(guard) {
		e.clearVerifyThrashNote(owner, runID)
	}
	e.log.Info("runs", "findings_verified", "findings verification stage completed", "owner", owner, "run_id", runID,
		"checked", rep.Checked, "kept", rep.Kept, "downgraded", rep.Downgraded,
		"rejected", rep.Rejected, "rejects_downgraded", rep.RejectsDowngraded, "unanswered", rep.Unanswered)
}

// ordinaryVerifyRetires reports whether the ordinary
// verify pass can maintain this run's note (gate fix
// round 11, 2026-12-05): the stretch runs it only when
// VerifyFindings is on and the run's tier is Verified.
// Where it cannot run, the adversarial pass is the
// note's only owner: its success retires a guard note
// (round 11), its unavailable outcome rewrites one, and
// its partial outcome restates one (gate fix round 12,
// 2026-12-05).
func (e *Engine) ordinaryVerifyRetires(run store.Run) bool {
	return e.cfg.VerifyFindings && depth.Of(run.Depth).Verified()
}

// adversarialOwnsVerifyNote reports whether the
// adversarial pass is the verify note's only owner for
// this run: the ordinary pass cannot serve it, so no
// other writer will maintain the note this attempt.
func (e *Engine) adversarialOwnsVerifyNote(owner, runID string) bool {
	run, err := e.runs.GetRun(owner, runID)
	return err == nil && !e.ordinaryVerifyRetires(run)
}

// verifyHighCriticalAdversarial runs a second adversarial verification pass
// over surviving high and critical findings for medium-lane runs (TODO T-H.41).
func (e *Engine) verifyHighCriticalAdversarial(owner, runID, material string, opts runExecOpts, guard func() bool) {
	all := e.runs.ListFindings(owner, runID)
	// The resume narrowing is suppressed while a note
	// this pass owns stands (gate fix round 13,
	// 2026-12-05), the mirror of the ordinary pass's
	// round 4 rule: the narrowing's premise is that the
	// earlier pass verified its own findings, and a
	// standing guard or adversarial-partial note records
	// that the run's only verification stood down or
	// ended partway, so the preserved critics' high and
	// critical findings were verified in NO attempt.
	// Rounds 11 and 12 gave this pass the note's
	// retirement and maintenance in exactly the shapes
	// where the ordinary pass never runs (quick depth,
	// VerifyFindings off), but left its narrowing
	// unconditional, so a narrowed resume success (the
	// tail's resume starter, the finish door) retired
	// the note although part of the set it describes was
	// never verified by any pass. Suppression makes the
	// retiring success honest: it covered the full high
	// and critical set. A counted PARTIAL note does not
	// suppress: this pass never retires one (its record
	// belongs to an ordinary pass), so its narrowing is
	// not load-bearing for any claim the note makes.
	// Where no note stands, or the ordinary pass owns
	// the note, the narrowing applies exactly as before.
	//
	// narrowed is decided from THIS head read alone
	// (gate fix round 14, 2026-12-05), the ordinary
	// pass's round 4 convention: the success retirement
	// at the bottom of this function re-reads the record
	// for its own tests, and the two snapshots can
	// disagree. Round 13 derived the retirement from the
	// retirement's own read, so a transiently failed head
	// read (suppression off, the pass narrowed) followed
	// by a healthy retirement read retired the note over
	// the rerun slice alone. A failed head read therefore
	// counts a resume as narrowed here, and the narrowed
	// guard at the retirement blocks it, exactly as the
	// ordinary pass's single-read derivation blocks its
	// own. The head read routes through the readRun seam
	// (purpose adversarial_note) so a test can fail
	// exactly this read and pin the degradation; its
	// failure carries no emission, it only narrows.
	suppressNarrowing := false
	if run, rerr := e.readRunRecord(readPurposeAdversarialNote, owner, runID); rerr == nil {
		suppressNarrowing = !e.ordinaryVerifyRetires(run) && verifyNoteStands(run) && !verifyNoteIsPartial(run)
	}
	narrowed := opts.resume && !suppressNarrowing
	var targets []store.Finding
	for _, f := range all {
		if narrowed && !opts.replace[f.Critic] {
			continue
		}
		sev := f.Severity
		if sev == "high" || sev == "critical" {
			targets = append(targets, f)
		}
	}
	if len(targets) == 0 {
		// An empty TARGET set is routine: findings
		// stand, none of them high or critical, so this
		// pass has nothing to judge and a standing note
		// still describes them. An empty FINDING set is
		// a different cell (gate fix round 15,
		// 2026-12-05): where this pass owns the note
		// (quick depth, or VerifyFindings off, where
		// the ordinary pass never runs), a standing
		// guard note claims the speed guard stopped
		// the run and findings stand as filed,
		// unverified, both false of a record holding
		// no findings at all. The shape is reachable:
		// the finish door's prep or a from-start
		// partial clear destroyed the findings (both
		// restate only partial-class notes, so a guard
		// note stands through them) and the re-judged
		// panel filed nothing. Round 5 fixed this
		// exact cell for the ordinary pass and scoped
		// this pass out on the ground that its target
		// set is a severity subset, where empty is
		// routine; that ground covers targets-empty,
		// not all-empty, which this site can test
		// because it holds all. Retire the note here,
		// mirroring the ordinary pass's empty-set
		// branch: the full set, all zero of it, has
		// nothing unverified. The ownership tests are
		// the success retirement's own, on a fresh
		// read; a counted partial note is never
		// retired by this pass, here or anywhere.
		if len(all) == 0 && verifyNoteLands(guard) {
			if run, rerr := e.runs.GetRun(owner, runID); rerr == nil &&
				!e.ordinaryVerifyRetires(run) && verifyNoteStands(run) && !verifyNoteIsPartial(run) {
				e.clearVerifyThrashNote(owner, runID)
			}
		}
		return
	}
	rep, err := RunFindingVerify(e, owner, runID, opts.attempt, material, targets, guard)
	if errors.Is(err, errVerifyStoodDown) {
		// Stood down mid-pass (gate fix round 9,
		// 2026-12-05): the landing gate named it on the
		// ring; the findings stand exactly as filed and
		// the pass claims nothing.
		return
	}
	if errors.Is(err, errLocalJudgeThrash) {
		// The speed guard stopped the run's judge (gate
		// fix round 1, 2026-12-05): the consult named the
		// stop; the findings stand as filed. The stand-down
		// is noted on the run's stage board like the main
		// pass's (gate fix round 2, 2026-12-05).
		if verifyNoteLands(guard) {
			e.noteVerifyThrashStop(owner, runID)
		}
		return
	}
	if errors.Is(err, errVerifyUnavailable) {
		e.log.Info("runs", "adversarial_verify_skipped", "adversarial medium-lane verification skipped: no verifier route configured", "owner", owner, "run_id", runID)
		// Where this pass owns the note (gate fix round
		// 12, 2026-12-05), a standing guard note is
		// rewritten to this pass's truth, exactly as the
		// ordinary pass's unavailable branch rewrites it
		// where THAT pass owns the note (gate fix round
		// 6): the guard did not stop this attempt, the
		// missing route did. Round 6's fix scoped itself
		// to the ordinary branch on the premise that the
		// ordinary pass owns the note; in the shapes
		// round 11 named (quick depth, VerifyFindings
		// off) it never runs, and the stale guard wording
		// survived through this branch. The helper owns
		// the note-shape distinctions (a partial note and
		// this pass's own partial restatement stand
		// untouched; nothing is written when no note
		// stands). Where the ordinary pass owns the note,
		// its branch already wrote, and this one writes
		// nothing.
		if verifyNoteLands(guard) && e.adversarialOwnsVerifyNote(owner, runID) {
			e.noteVerifyUnavailable(owner, runID)
		}
		return
	}
	if err != nil {
		e.log.Warn("runs", "adversarial_verify_partial", "adversarial medium-lane verification did not complete", "owner", owner, "run_id", runID, "checked", rep.Checked, "error", err.Error())
		// Where this pass owns the note (gate fix round
		// 12, 2026-12-05), a standing guard note is
		// restated to this pass's truth: the run's only
		// verification ran, on the high and critical
		// findings, and did not complete. Round 4's fix
		// scoped itself to the ordinary branch on the
		// same ownership premise round 11 falsified in
		// these shapes. The helper owns the shape
		// distinctions (a partial note is never touched;
		// nothing is written when no note stands). Where
		// the ordinary pass owns the note, its branch
		// maintains it and this one writes nothing.
		if verifyNoteLands(guard) && e.adversarialOwnsVerifyNote(owner, runID) {
			e.noteVerifyAdversarialPartial(owner, runID)
		}
		return
	}
	// Note retirement (gate fix round 4, 2026-12-05;
	// widened in gate fix round 11, 2026-12-05): where
	// the ordinary pass runs, it is the note's only
	// retirement path from this pass's side: this pass
	// verifies only the high and critical findings, so
	// its success says nothing about the full set, and
	// retiring the stand-down note on it would claim a
	// verification that never happened. But the ordinary
	// pass does not run on every run this pass serves:
	// it is gated on VerifyFindings and a Verified tier,
	// while this pass runs on the risk lane's flag alone,
	// so at quick depth or with VerifyFindings off a
	// guard note this pass's own stand-down wrote had no
	// retirement path at all, and a later door
	// completion's adversarial success left the completed
	// run's evidence box claiming verification did not
	// run. In exactly those shapes this pass is the only
	// verification the run ever gets, so its success
	// retires a standing GUARD note (never a partial
	// note: a partial note records findings an ordinary
	// pass actually checked, the fuller truth, and an
	// ordinary pass that ran is precisely the shape this
	// branch excludes). The branch also retires this
	// pass's own partial restatement of a guard note
	// (gate fix round 12, 2026-12-05): that note is not
	// a partial note (it carries no counts, and
	// verifyNoteIsPartial stays false for it). The
	// retirement is honest in the resume shape because
	// of the suppression at this function's head (gate
	// fix round 13, 2026-12-05): while such a note
	// stands and the head read saw it, this pass is
	// never narrowed, so the success that retires it
	// covered the FULL high and critical set the note
	// describes. Round 12's wording claimed the pass's
	// completion completes exactly the subset the note
	// describes; that was false for a narrowed resume,
	// whose success covered only the rerun critics'
	// slice while the preserved critics' findings stood
	// verified in no attempt. The !narrowed guard below
	// (gate fix round 14, 2026-12-05) states the other
	// half of the condition: the suppression holds only
	// when the head read succeeded, and this block's own
	// fresh read cannot substitute for it. When the head
	// read failed transiently the pass ran narrowed, and
	// narrowed blocks the retirement even though this
	// read sees the note standing; the note then stands
	// for a later attempt whose head read succeeds, the
	// conservative direction. Where no note stands the
	// pass narrows as usual, and there is nothing here
	// to retire.
	if run, rerr := e.runs.GetRun(owner, runID); rerr == nil {
		if !narrowed && !e.ordinaryVerifyRetires(run) && verifyNoteStands(run) && !verifyNoteIsPartial(run) && verifyNoteLands(guard) {
			e.clearVerifyThrashNote(owner, runID)
		}
	}
	e.log.Info("runs", "adversarial_verify_done", "adversarial medium-lane verification completed on high/critical findings",
		"owner", owner, "run_id", runID,
		"checked", rep.Checked, "kept", rep.Kept, "downgraded", rep.Downgraded, "rejected", rep.Rejected)
}
