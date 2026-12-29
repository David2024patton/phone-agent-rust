package mcp

// report_meta.go is the MCP package's one builder for a
// run's export report (Critic 1 fix, 2026-12-04), the twin
// of the workbench's report_meta.go. assembleFor and the
// export_run tool previously assembled their own export.Meta
// copies, and both had drifted from the REST export and from
// each other: neither carried Depth, so a quick-depth run
// could receive a verdict word here that the report refused,
// and neither carried completeness, so the verdict tool
// certified panels its own record showed unfinished. One
// builder ends the drift: every field rides every MCP
// surface, and completeness comes from the run record's own
// predicate (store.Run.PanelComplete).

import (
	"fmt"
	"strings"
	"time"

	"criticworkbench/internal/export"
	"criticworkbench/internal/store"
)

// exportFindings converts a run's stored findings to the
// export package's shape: the one conversion for this
// package, matching the workbench's field for field.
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
// live-walk section is the one exception: the export_run
// tool attaches Meta.Walk itself after building through
// here, because the walk facts come from a ToolDeps hook.
func metaForRun(run store.Run) export.Meta {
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
		PanelSize: run.PanelSeats(),
		Model:     run.Model, Thinking: run.Thinking,
		SourceType: run.SourceType, Source: run.Source,
		CompanionType: run.CompanionType, CompanionSource: run.CompanionSource,
		VerificationDrops: run.VerificationDrops,
		Diagram:           run.Diagram,
		DurationSec:       run.ElapsedSeconds(time.Now().UTC()),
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
		meta.DropDetails = make([]export.DropDetail, 0, len(run.DropDetails))
		for _, d := range run.DropDetails {
			meta.DropDetails = append(meta.DropDetails, export.DropDetail{
				Critic: d.Critic, Reason: d.Reason, Title: d.Title,
				File: d.File, Line: d.Line, Quote: d.Quote, Section: d.Section,
			})
		}
	}
	meta.Pack = packFactsForExport(run.Pack)
	return meta
}

// packFactsForExport converts the run record's pack stamp
// to the export package's shape (Lane D, 2026-12-09), the
// twin of the workbench builder's helper. A nil stamp
// stays nil.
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
