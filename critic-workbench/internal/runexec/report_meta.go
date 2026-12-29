package runexec

// report_meta.go is the ONE builder for a run's export
// report (Critic 1 fix, 2026-12-04). Before this file, every
// surface that turned a run into a report assembled its own
// export.Meta by hand, and the copies had drifted: the REST
// export carried drops, profile, and sources but no Depth,
// so a quick-depth run could receive a verdict word its tier
// never earned; the baseline stamp carried Depth but the
// results email carried neither Depth nor completeness, so
// it printed verdict words for panels that never finished.
// One builder ends the drift: every field the report format
// knows rides on every surface, including Depth and the
// panel completeness state the verdict gate reads.
//
// Completeness comes from the run record's own predicate
// (store.Run.PanelComplete, internal/store/completeness.go):
// the builder translates it into export.Meta.Completeness
// and the plain gap sentence, and export.VerdictFor refuses
// a verdict word for an incomplete panel. A surface that
// needs a verdict for a run goes through ReportForRun (or
// metaForRun) here, never through a hand-built Meta.

import (
	"fmt"
	"strings"
	"time"

	"criticworkbench/internal/export"
	"criticworkbench/internal/store"
)

// exportFindings converts a run's stored findings to the
// export package's shape. It is the one conversion: the
// detail page's grouping, the report export, the results
// email, the filing, and the baseline stamp all convert
// through here so they can never disagree about a finding.
func exportFindings(findings []store.Finding) []export.ExportFinding {
	out := make([]export.ExportFinding, 0, len(findings))
	for _, f := range findings {
		out = append(out, export.ExportFinding{
			Title: f.Title, Critic: fmt.Sprintf("Critic %d", f.Critic), CriticID: f.Critic,
			Severity: f.Severity, Confidence: f.Confidence,
			Evidence: f.Evidence, File: f.File, Line: f.Line,
			Category: f.Category, ChecklistID: f.ChecklistID, EngineRuleID: f.EngineRuleID,
			PackBundleID: f.PackBundleID, PackSlices: f.PackSlices,
			PackSourceCommit: f.PackSourceCommit, JudgeFitID: f.JudgeFitID,
			CalibrationVerdict: f.CalibrationVerdict,
			CalibrationFactor:  f.CalibrationFactor,
			CountingLabel:      f.CountingLabel,
		})
	}
	return out
}

// metaForRun builds the complete export.Meta for a run
// record: every field, from the record, every time. The
// live-walk section is the one exception: it needs store
// reads beyond the record, so the export handler attaches
// Meta.Walk itself after building through here.
func (e *Engine) MetaForRun(run store.Run) export.Meta {
	meta := export.Meta{
		Title: run.Title, RunID: run.ID, Owner: run.Owner,
		Date:         run.CreatedAt.UTC().Format("2006-01-02"),
		RulebookHash: run.RulebookHash,
		Depth:        run.Depth,
		Dropped:      run.Drops,
		Profile:      run.Profile,
		Mode:         run.ModeOrPanel(),
		Fallback:     run.FallbackStamp(), JudgeRoute: run.JudgeRoute,
		StoredVerdict: run.Verdict, StoredVerdictBasis: run.VerdictBasis,
		Model: run.Model, Thinking: run.Thinking,
		SourceType: run.SourceType, Source: run.Source,
		CompanionType: run.CompanionType, CompanionSource: run.CompanionSource,
		VerificationDrops: run.VerificationDrops,
		Diagram:           run.Diagram,
		DurationSec:       run.ElapsedSeconds(time.Now().UTC()),
		PanelSize:         run.PanelSeats(),
	}
	if run.PanelComplete() {
		meta.Completeness = export.CompletenessComplete
	} else {
		meta.Completeness = export.CompletenessIncomplete
		meta.PanelGap = strings.Join(run.PanelGaps(), "; ")
	}
	if run.Verification != nil {
		meta.Verification = make([]export.VerificationEntry, 0, len(run.Verification))
		for _, v := range run.Verification {
			meta.Verification = append(meta.Verification, export.VerificationEntry{
				Claim: v.Claim, Status: v.Status, FaceQuote: v.FaceQuote, CodeQuote: v.CodeQuote, Note: v.Note,
			})
		}
	}
	if len(run.DropDetails) > 0 {
		meta.DropDetails = dropDetailsForExport(run.DropDetails)
	}
	meta.Pack = packFactsForExport(run.Pack)
	return meta
}

// packFactsForExport converts the run record's pack stamp
// to the export package's shape (Lane D, 2026-12-09). A nil
// stamp stays nil: the report carries no pack block for a
// run the pipeline never evaluated.
func packFactsForExport(rec *store.PackRecord) *export.PackFacts {
	if rec == nil {
		return nil
	}
	return &export.PackFacts{
		Path: rec.Path, Reason: rec.Reason, Mode: rec.Mode,
		BundleID: rec.BundleID, SourceCommit: rec.SourceCommit,
		SourceStamp: rec.SourceStamp, SliceIDs: rec.SliceIDs,
		SliceBudget: rec.SliceBudget, JudgeFitID: rec.JudgeFitID,
		CalibrationVerdict: rec.CalibrationVerdict,
		CalibrationFactor:  rec.CalibrationFactor,
		CountingLabel:      rec.CountingLabel,
		SandboxGateRunID:   rec.SandboxGateRunID,
		SandboxState:       rec.SandboxState,
		SandboxOutcome:     rec.SandboxOutcome,
	}
}

// ReportForRun assembles the run's full export report
// through the shared builder: the findings conversion, the
// complete Meta, and the loaded rulebook.
func (e *Engine) ReportForRun(run store.Run) export.Report {
	return export.Assemble(e.MetaForRun(run), exportFindings(e.runs.ListFindings(run.Owner, run.ID)), e.h().Rulebook())
}

// storeRunVerdict computes the run's verdict through the
// one verdict path and stores it on the record (data
// integrity lane item 6, Critic 3, 2026-12-06). The
// completion paths call it in the same tail that marks the
// run done, so the verdict the run completed under becomes a
// stored fact: every later read (exports, the results email,
// the MCP doors, the queue) returns it verbatim through
// VerdictFor's stored branch instead of re-deriving it from
// whatever the record looks like after a restart. A read or
// store failure is refused on the diag channel and never
// blocks the landing: the run still completes, and its
// surfaces derive the verdict exactly as they did before the
// lane.
//
// The computation runs over a copy of the record with the
// previously stored pair cleared (gate round 2, Critic 4,
// 2026-12-06): on a re-completion (a finish-panel resume
// landing done again) the record still carries the FIRST
// completion's pair, and VerdictFor's stored branch would
// return that pair verbatim, ahead of the completeness gate
// and of any computation over the panel as it now stands,
// so the resume could never replace a stored NO VERDICT with
// the verdict its own completion earned (and a still-
// incomplete re-completion would re-store the first
// landing's gap sentence instead of its own). Clearing the
// pair on the working copy makes every completion store the
// verdict IT computed, which is the contract
// internal/store.SetRunVerdict documents. The read-side
// preference is untouched: surfaces reading a completed run
// still get its stored pair verbatim.
func (e *Engine) storeRunVerdict(owner, runID string) {
	run, err := e.runs.GetRun(owner, runID)
	if err != nil {
		e.log.Refuse("runs", "run_verdict_read_failed", "the run record could not be read to store its verdict; the run completes with a derived verdict", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	run.Verdict = ""
	run.VerdictBasis = ""
	word, basis := export.VerdictFor(e.ReportForRun(run))
	if _, err := e.runs.SetRunVerdict(owner, runID, string(word), basis); err != nil {
		e.log.Refuse("runs", "run_verdict_store_failed", "the run's verdict was not stored; its surfaces derive the verdict as before", "owner", owner, "run_id", runID, "error", err.Error())
	}
}
