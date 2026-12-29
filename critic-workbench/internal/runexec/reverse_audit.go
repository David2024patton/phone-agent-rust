package runexec

// Reverse-audit loop (TODO T-H.26 pattern 9): after a
// complete panel on a full-depth run, extra passes hunt
// only for gaps. Each round re-judges the material with
// one critic seat, with an appendix naming every finding
// already on the record and instructing the hunt to skip
// them; a round's findings count only when their
// evidence quote is new. The loop stops after two
// consecutive rounds adding nothing new (converged) or
// at the hard round cap, which shrinks as the material
// grows; the cap is recorded as a cap, never as
// convergence. The outcome lands on the run record
// (store.GapAuditRecord) either way.
//
// Replay safety: the stage runs only on a first,
// complete panel execution, never on a finish-panel
// resume, and its panel calls carry no checkpoint
// callback, so a round can never rewrite the panel's
// stored checkpoints. Findings it adds ride the exact
// panel path: the same chunked dispatcher, the same
// Options (RequireScenario armed, as for the panel), the
// same wire parser inside the runner, and the same
// finding store call.

import (
	"context"
	"fmt"
	"strings"

	"criticworkbench/internal/export"
	"criticworkbench/internal/gapaudit"
	"criticworkbench/internal/idgen"
	"criticworkbench/internal/panel"
	"criticworkbench/internal/store"
)

// gapAppendix renders the already-found list a gap round
// judges against. Titles and quotes only: the appendix
// is an index, not a second copy of the material.
func gapAppendix(round int, findings []store.Finding) string {
	var b strings.Builder
	fmt.Fprintf(&b, "\n\n===== GAP AUDIT (round %d) =====\n", round)
	b.WriteString("The panel has already filed the findings listed below. Hunt ONLY for problems NOT already covered by that list. Do not repeat a listed finding, even in different words. Every finding still needs its failure scenario and a verbatim evidence quote from the material above.\n")
	if len(findings) == 0 {
		b.WriteString("Already found: none.\n")
		return b.String()
	}
	b.WriteString("Already found:\n")
	for _, f := range findings {
		fmt.Fprintf(&b, "- %s [%s] evidence: %s\n", f.Title, f.ChecklistID, f.Evidence)
	}
	return b.String()
}

// auditRunGaps runs the loop for one completed run. It
// never fails the run: a round that errors ends the loop
// with the round_error stop reason and whatever was
// already added stands. It returns the number of accepted
// findings the store refused (gate fix round 2,
// 2026-12-04): the caller folds that count into the run's
// finding_store_failed drops before the run's completeness
// is read anywhere, and rec.Added below counts only the
// findings actually stored, so a refused finding is
// visible in both places instead of vanishing into a log
// line while Added claimed it.
//
// The guard is the caller's landing gate (gate fix round
// 9, 2026-12-05): the stretch-head check alone left the
// reap-inside-the-stage window open, because a round
// judges on a fresh full panel-timeout context the
// reap's cancel never reaches and later rounds run past
// the watchdog's attempt-age budget by design. The gate
// is re-checked between rounds, after each round's
// judging and before any of its stores, and once more
// before the audit record is written. A stood-down audit
// stores nothing further, writes no audit record, and
// emits no gap_audit_done: the record it would write
// belongs to a run that is already closed. A nil guard
// means no execution owns this call (direct stage tests)
// and every check passes.
func (e *Engine) auditRunGaps(owner, runID, material string, profile panel.Profile, attempt int, guard func() bool) int {
	current := func() bool {
		return guard == nil || guard()
	}
	capRounds := gapaudit.RoundCap(len(material), e.cfg.GapAuditMaxRounds, e.cfg.GapAuditShrinkBytes)
	known := map[string]bool{}
	for _, f := range e.runs.ListFindings(owner, runID) {
		known[gapaudit.Key(f.Evidence)] = true
	}
	rec := store.GapAuditRecord{StopReason: gapaudit.StopRoundCap, FormatVersion: gapaudit.FormatVersion}
	storeFailures := 0
	emptyStreak := 0
	for round := 1; round <= capRounds; round++ {
		if !current() {
			return storeFailures
		}
		rec.Rounds = round
		roundMaterial := material + gapAppendix(round, e.runs.ListFindings(owner, runID))
		var recorders []*TokenRecorder
		// The factory captures the executing attempt at
		// creation (gate fix round 2, 2026-12-05): a round
		// builds its runners late, on a fresh context a
		// reap's cancel never reaches, and every runner it
		// builds must act under THIS execution's attempt
		// for the speed guard, never under a successor that
		// launched while the round was judging.
		factory := func(sec panel.Section, pass panel.Pass) (panel.Runner, error) {
			runner, recorder := BuildPanelRunner(e, attempt, owner, runID, pass.MaterialFor(sec), profile, pass)
			recorders = append(recorders, recorder)
			return runner, nil
		}
		ctx, cancel := context.WithTimeout(context.Background(), e.cfg.PanelTimeout())
		results, err := panel.RunPanelChunked(ctx, factory, panel.Options{
			Material: roundMaterial, Log: e.log, Concurrency: 1,
			Rulebook: e.h().Rulebook(), Profile: profile,
			MaxSectionChars: e.panelSectionChars(),
			FileSections:    e.panelFileSections(),
			CriticIDs:       []int{1},
			RequireScenario: true,
			CallTimeout:     e.cfg.PanelCallTimeout(),
			UnitTimeout:     e.cfg.PanelUnitTimeout(),
		})
		cancel()
		// The round judged on a context the reap's cancel
		// never reaches: the gate is re-checked before
		// this round's token logs and findings store, so
		// a reap that landed while the round was judging
		// leaves the round's results unstored (gate fix
		// round 9, 2026-12-05).
		if !current() {
			return storeFailures
		}
		for _, recorder := range recorders {
			for _, entry := range recorder.all() {
				if entry.Model == "" || entry.Model == "unknown" {
					entry.Model = e.cfg.MiMoModel
				}
				if lerr := e.runs.AddTokenLog(entry); lerr != nil {
					e.log.Refuse("runs", "token_log_failed", "gap audit token log was not stored", "owner", owner, "run_id", runID, "error", lerr.Error())
				}
			}
		}
		if err != nil && len(results) == 0 {
			e.log.Warn("runs", "gap_audit_round_failed", "a gap audit round failed; the loop stops with what it already added", "owner", owner, "run_id", runID, "round", round, "error", err.Error())
			rec.StopReason = gapaudit.StopError
			break
		}
		// Dedupe against the cumulative record, keeping
		// each survivor's producing critic for storage.
		accepted := make([]panel.Finding, 0)
		acceptedCritics := make([]int, 0)
		seenThisRound := map[string]bool{}
		for _, res := range results {
			for _, f := range res.Findings {
				k := gapaudit.Key(f.Evidence)
				if k == "" || known[k] || seenThisRound[k] {
					continue
				}
				seenThisRound[k] = true
				accepted = append(accepted, f)
				acceptedCritics = append(acceptedCritics, res.Critic.ID)
			}
		}
		storedThisRound := 0
		for i, f := range accepted {
			known[gapaudit.Key(f.Evidence)] = true
			file, line := export.SplitLocation(f.Location)
			if _, serr := e.runs.AddFinding(store.Finding{
				ID:          idgen.NewPrefixedID(fmt.Sprintf("finding-%d", acceptedCritics[i])),
				RunID:       runID,
				Owner:       owner,
				Critic:      acceptedCritics[i],
				Severity:    panel.NormalizeSeverity(f.Severity),
				Title:       f.Title,
				Evidence:    f.Evidence,
				File:        file,
				Line:        line,
				Confidence:  f.Confidence,
				Category:    f.Category,
				ChecklistID: f.ChecklistID,
				Scenario:    f.Scenario,
			}); serr != nil {
				e.log.Refuse("runs", "finding_store_failed", "gap audit finding was not stored", "owner", owner, "run_id", runID, "error", serr.Error())
				storeFailures++
			} else {
				storedThisRound++
			}
		}
		rec.Added += storedThisRound
		if len(accepted) == 0 {
			emptyStreak++
			if emptyStreak >= gapaudit.EmptyRoundsToConverge {
				rec.StopReason = gapaudit.StopConverged
				break
			}
		} else {
			emptyStreak = 0
		}
	}
	// The last store of the loop takes the gate too
	// (gate fix round 9, 2026-12-05): a reap that landed
	// after the final round's stores still leaves the
	// audit record unwritten on the closed run.
	if !current() {
		return storeFailures
	}
	if _, err := e.runs.SetRunGapAudit(owner, runID, rec); err != nil {
		e.log.Refuse("runs", "gap_audit_record_failed", "the gap audit outcome was not stored on the run", "owner", owner, "run_id", runID, "error", err.Error())
	}
	// The cap stopping the audit gets its own line (release
	// 1.13.0): gap_audit_done carries the stop reason, but
	// the moment the configured cap is what ended the hunt
	// is the fact an operator tuning run cost looks for, so
	// it is named on its own event with the knob that
	// raises it.
	if rec.StopReason == gapaudit.StopRoundCap {
		e.log.Info("runs", "gap_audit_round_cap", "the gap audit stopped at its configured round cap; raise CRITIC_GAP_AUDIT_MAX_ROUNDS to let it hunt longer", "owner", owner, "run_id", runID, "rounds", rec.Rounds, "round_cap", capRounds, "added", rec.Added)
	}
	e.log.Info("runs", "gap_audit_done", "reverse-audit loop finished", "owner", owner, "run_id", runID, "rounds", rec.Rounds, "added", rec.Added, "stop_reason", rec.StopReason, "round_cap", capRounds)
	return storeFailures
}
