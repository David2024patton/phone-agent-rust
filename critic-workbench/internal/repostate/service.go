package repostate

import (
	"context"
	"fmt"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/packdispatch"
	"criticworkbench/internal/store"
)

// The service: the state seam the pack dispatch talks to
// (Lookup and Capture, satisfying packdispatch.RepoState)
// and the close path the run landing calls (OnRunClosed).
// The watermark discipline lives here: Capture records
// facts at prepare time and never moves the watermark;
// OnRunClosed is the only place the watermark advances,
// and only for a run that settled done.

// RunReader is the close path's read seam over the run
// store: the run record and its findings. The runexec
// engine's store satisfies it.
type RunReader interface {
	GetRun(owner, id string) (store.Run, error)
	ListFindings(owner, runID string) []store.Finding
}

// Service is the repo state service over the state store.
type Service struct {
	states  *StateStore
	cfg     config.Config
	runs    RunReader
	log     *diag.Logger
	observe func(kind string)
	now     func() time.Time
}

// NewService builds the service. A nil runs reader disables
// only the close path (Lookup and Capture still serve the
// dispatch); a nil observer drops the metrics events.
func NewService(states *StateStore, cfg config.Config, runs RunReader, log *diag.Logger, observe func(kind string)) *Service {
	if log == nil {
		log = diag.Discard(Module)
	}
	return &Service{
		states: states, cfg: cfg, runs: runs,
		log: log.WithModule(Module), observe: observe,
		now: func() time.Time { return time.Now().UTC() },
	}
}

// Configured reports whether the service can read and
// write state.
func (s *Service) Configured() bool {
	return s != nil && s.states != nil && s.states.Configured()
}

func (s *Service) observeKind(kind string) {
	if s != nil && s.observe != nil {
		s.observe(kind)
	}
}

// Lookup reads one repo's snapshot for the dispatch: its
// baseline, its watermark, and its current brief. The
// second result is false when the repo has no state record
// (its first run).
func (s *Service) Lookup(ctx context.Context, repoKey string) (packdispatch.RepoSnapshot, bool, error) {
	if !s.Configured() {
		return packdispatch.RepoSnapshot{}, false, ErrStoreUnconfigured
	}
	st, found, err := s.states.Load(ctx, repoKey)
	if err != nil {
		return packdispatch.RepoSnapshot{}, false, err
	}
	if !found {
		return packdispatch.RepoSnapshot{}, false, nil
	}
	return packdispatch.RepoSnapshot{
		BaselineCommit:  st.BaselineCommit,
		WatermarkCommit: st.WatermarkCommit,
		BriefText:       st.Brief,
		BriefVersion:    st.BriefVersion,
	}, true, nil
}

// Capture records one run's prepare-time capture and
// returns the brief the run's panel reads first. On a first
// or fallback capture with no brief yet, it seeds the brief
// from the checkout and saves the state record (baseline
// and watermark still empty: they land at close). The
// capture supersedes any older pending capture for the
// repo, so a run that never closes can never advance the
// watermark later.
func (s *Service) Capture(ctx context.Context, cap packdispatch.Capture) (packdispatch.BriefUse, error) {
	if !s.Configured() {
		return packdispatch.BriefUse{}, ErrStoreUnconfigured
	}
	now := s.now()
	st, found, err := s.states.Load(ctx, cap.RepoKey)
	if err != nil {
		return packdispatch.BriefUse{}, err
	}
	if !found {
		st = State{
			ID: StateID(cap.RepoKey), RepoKey: cap.RepoKey,
			CreatedAt: now, FormatVersion: FormatVersion,
		}
	}
	seeded := false
	if (cap.Decision == packdispatch.IncrementalFirst || cap.Decision == packdispatch.IncrementalFallbackFull) && st.Brief == "" {
		st.Brief = SeedBrief(cap.CheckoutDir, cap.RepoKey, s.cfg.RepoBriefPieceBytes, now)
		st.BriefVersion = 1
		seeded = true
	}
	if seeded {
		st.UpdatedAt = now
		if err := s.states.Save(ctx, st); err != nil {
			return packdispatch.BriefUse{}, err
		}
		s.log.Info(Module, "brief_seeded", "the project brief was seeded from the checkout's standing documents", "repo", cap.RepoKey, "brief_version", st.BriefVersion)
	}
	// Supersede: an older pending capture for this repo
	// belongs to a run that will never close into this
	// state (it was replaced, refused later, or died); it
	// must not advance the watermark after this run.
	if pendings, err := s.states.ListPending(ctx); err == nil {
		for _, old := range pendings {
			if old.RepoKey == cap.RepoKey && old.RunID != cap.RunID {
				if derr := s.states.DeletePending(ctx, old.RunID); derr != nil {
					s.log.Warn(Module, "pending_supersede_failed", "deleting a superseded pending capture failed; it stays until a later capture supersedes it again", "repo", cap.RepoKey, "run_id", old.RunID, "error", derr.Error())
				}
			}
		}
	} else {
		s.log.Warn(Module, "pending_list_failed", "listing pending captures for the supersede sweep failed; the new capture still records", "repo", cap.RepoKey, "error", err.Error())
	}
	pending := Pending{
		ID: cap.RunID, RepoKey: cap.RepoKey, RunID: cap.RunID,
		HeadCommit: cap.HeadCommit, Decision: cap.Decision, BaseCommit: cap.BaseCommit,
		Inventory: convertFacts(cap.Inventory), BriefVersionUsed: st.BriefVersion,
		CreatedAt: now, FormatVersion: FormatVersion,
	}
	if err := s.states.SavePending(ctx, pending); err != nil {
		return packdispatch.BriefUse{}, err
	}
	s.log.Info(Module, "capture_recorded", "a run's incremental capture was recorded", "repo", cap.RepoKey, "run_id", cap.RunID, "decision", cap.Decision, "head", cap.HeadCommit, "base", cap.BaseCommit, "brief_version", st.BriefVersion)
	return packdispatch.BriefUse{Text: st.Brief, Version: st.BriefVersion}, nil
}

// OnRunClosed applies one run's close to its repo's state:
// the watermark advances to the run's head, a first or
// fallback capture re-bases the baseline and inventory,
// and the brief gains the run's dated close entry, folded
// to its budget. It is called from the run landing beside
// Lane H's dataset trigger and never fails the landing: a
// run with no pending capture (the legacy path, another
// shape, an opted-out run) is a no-op, and a run that did
// not settle done leaves the watermark exactly where it
// was, its capture standing for a later close or a
// superseding capture.
func (s *Service) OnRunClosed(ctx context.Context, owner, runID string) {
	if !s.Configured() || s.runs == nil {
		return
	}
	pending, found, err := s.states.LoadPending(ctx, runID)
	if err != nil {
		s.log.Error(Module, "close_pending_read_failed", "reading the pending capture at run close failed; the watermark does not advance", "run_id", runID, "error", err.Error())
		s.observeKind("close_skipped")
		return
	}
	if !found {
		return
	}
	run, err := s.runs.GetRun(owner, runID)
	if err != nil {
		s.log.Error(Module, "close_run_read_failed", "reading the closed run failed; the watermark does not advance", "run_id", runID, "error", err.Error())
		s.observeKind("close_skipped")
		return
	}
	if run.Status != store.StatusDone {
		s.log.Info(Module, "close_skipped_not_done", "the run did not settle done; the watermark does not advance and the capture stands", "run_id", runID, "repo", pending.RepoKey, "status", run.Status)
		s.observeKind("close_skipped")
		return
	}
	findings := s.runs.ListFindings(owner, runID)
	counts := map[string]int{}
	for _, f := range findings {
		counts[f.Severity]++
	}
	now := s.now()
	st, found, err := s.states.Load(ctx, pending.RepoKey)
	if err != nil {
		s.log.Error(Module, "close_state_read_failed", "reading the repo state at run close failed; the watermark does not advance", "run_id", runID, "repo", pending.RepoKey, "error", err.Error())
		s.observeKind("close_skipped")
		return
	}
	if !found {
		st = State{
			ID: StateID(pending.RepoKey), RepoKey: pending.RepoKey,
			CreatedAt: now, FormatVersion: FormatVersion,
		}
	}
	rebased := pending.Decision == packdispatch.IncrementalFirst || pending.Decision == packdispatch.IncrementalFallbackFull
	if rebased {
		st.BaselineCommit = pending.HeadCommit
		st.Inventory = pending.Inventory
		st.InventoryAt = now
	}
	st.WatermarkCommit = pending.HeadCommit
	rangeText := "full"
	switch pending.Decision {
	case packdispatch.IncrementalDiff:
		rangeText = pending.BaseCommit + ".." + pending.HeadCommit
	case packdispatch.IncrementalEmptyDiff:
		rangeText = pending.BaseCommit + ".." + pending.HeadCommit + " (no changes)"
	}
	if st.Brief == "" {
		st.Brief = rebuildBriefShell(pending.RepoKey, now)
		st.BriefVersion = 1
	}
	st.PreviousBrief = st.Brief
	st.PreviousBriefVersion = st.BriefVersion
	entry := RenderCloseEntry(CloseEntry{
		RunID: runID, At: now, Range: rangeText,
		Verdict: run.Verdict, Basis: run.VerdictBasis,
		FindingsTotal: len(findings), SeverityCounts: counts,
	}, s.cfg.RepoBriefPieceBytes)
	brief := SetBriefCommits(st.Brief, st.BaselineCommit, st.WatermarkCommit)
	brief = AppendBriefEntry(brief, entry)
	st.Brief = FoldBrief(brief, s.cfg.RepoBriefBudgetBytes)
	st.BriefVersion++
	st.RunIDs = append(st.RunIDs, runID)
	if cap := s.cfg.RepoBriefLinkCap; cap > 0 && len(st.RunIDs) > cap {
		st.RunIDs = st.RunIDs[len(st.RunIDs)-cap:]
	}
	st.RunsAdvanced++
	st.UpdatedAt = now
	if err := s.states.Save(ctx, st); err != nil {
		s.log.Error(Module, "close_state_save_failed", "saving the repo state at run close failed; the watermark advance is lost and the capture stands for a retry", "run_id", runID, "repo", pending.RepoKey, "error", err.Error())
		s.observeKind("close_skipped")
		return
	}
	if err := s.states.DeletePending(ctx, runID); err != nil {
		s.log.Warn(Module, "close_pending_delete_failed", "the run closed and advanced the watermark, but its pending capture could not be deleted; a later capture supersedes it", "run_id", runID, "error", err.Error())
	}
	s.log.Verdict(Module, "watermark_advanced", "a closed run advanced its repo's watermark and appended its brief entry",
		"repo", pending.RepoKey, "run_id", runID, "decision", pending.Decision,
		"watermark", st.WatermarkCommit, "rebased", rebased, "brief_version", st.BriefVersion,
		"findings", len(findings))
	s.observeKind("watermark_advanced")
}

// rebuildBriefShell builds the minimal brief a close writes
// when the seeded brief is gone (the state record was lost
// between prepare and close). It invents no source content:
// it names the loss and leaves re-seeding to the next first
// or fallback capture.
func rebuildBriefShell(repoKey string, now time.Time) string {
	return fmt.Sprintf("# Project brief: %s\n\nRebuilt by the Critic Workbench at a run close (%s): the seeded brief was not on the state record when the run closed, so the standing sources are absent here rather than invented. They are re-seeded at the next first or fallback run.\n\n%s\n%s\n\n## Standing sources\n\n(absent: see the note above)\n\n%s\n\n",
		repoKey, now.UTC().Format(time.RFC3339),
		briefBaselinePrefix+"(set at this close)", briefWatermarkPrefix+"(set at this close)",
		briefHistoryHeading)
}

// convertFacts converts the dispatch seam's inventory facts
// into the stored record's facts.
func convertFacts(in []packdispatch.FileFact) []FileFact {
	if len(in) == 0 {
		return nil
	}
	out := make([]FileFact, len(in))
	for i, f := range in {
		out[i] = FileFact{Path: f.Path, Blob: f.Blob}
	}
	return out
}
