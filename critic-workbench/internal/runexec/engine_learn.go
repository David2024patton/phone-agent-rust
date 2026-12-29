package runexec

import (
	"context"
	"encoding/json"
	"fmt"
	"strings"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/outcomes"
	"criticworkbench/internal/ruleengine"
	"criticworkbench/internal/surrealdb"
)

// This file is the completion wiring for the rule engine's
// self-learning loop (spec section 6, TODO T-I.10 and
// T-I.11): boot attach for the per-run snapshot store
// (ccw_engine_snapshot), the post-completion learning pass
// that runs after a run's results are filed and emailed,
// and the dispute hook that feeds owner disputes on engine
// findings into the rule store's counters and the learned
// rule auto-quarantine.

const tableEngineSnapshot = "ccw_engine_snapshot"

// attachEngineSnapshots builds the snapshot store and
// hydrates it from ccw_engine_snapshot, following the
// outcomes attach pattern. Persistence failures degrade to
// memory-only with the reason in diag, never to a boot
// failure.
func AttachEngineSnapshots(cfg config.Config, log *diag.Logger) *ruleengine.SnapshotStore {
	st := ruleengine.NewSnapshotStore(log)
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("ruleengine", "engine_snapshot_persistence_off", "no workbench database configured; engine snapshots live in memory only")
		return st
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("ruleengine", "engine_snapshot_persistence_unavailable", "workbench database configured but client could not be built; engine snapshots live in memory only", "error", err.Error())
		return st
	}
	rows, err := client.GetAll(context.Background(), tableEngineSnapshot)
	if err != nil {
		log.Warn("ruleengine", "engine_snapshot_hydration_failed", "could not hydrate engine snapshots from the workbench database", "error", err.Error())
	} else {
		loaded := 0
		for _, raw := range rows {
			var rec ruleengine.SnapshotRecord
			if json.Unmarshal(raw, &rec) == nil && rec.RunID != "" {
				st.LoadRecord(rec)
				loaded++
			}
		}
		log.Verdict("ruleengine", "engine_snapshot_persistence_on", "engine snapshots persist in the workbench database", "loaded", loaded)
	}
	st.OnPut = func(rec ruleengine.SnapshotRecord) error {
		return client.Put(context.Background(), tableEngineSnapshot, rec.RunID, rec)
	}
	return st
}

// learnFromCompletedRun runs the self-learning loop over
// one completed run. It is called from the completion tail
// after the run is marked done, its results are filed, and
// its email has gone out, so it can never fail or delay
// the run's completion: every failure mode lands in diag
// with its reason and the function returns nothing.
func (e *Engine) learnFromCompletedRun(owner, runID string) {
	defer func() {
		if r := recover(); r != nil {
			e.log.Error("ruleengine", "engine_learn_failed",
				"learning loop panicked and was contained; the completed run is unaffected",
				"owner", owner, "run_id", runID, "panic", fmt.Sprint(r))
		}
	}()
	if e.h().RuleEngine() == nil {
		e.log.Info("ruleengine", "engine_learn_skipped",
			"learning loop skipped: the rule engine is unavailable",
			"owner", owner, "run_id", runID)
		return
	}
	if e.h().EngineSnapshots() == nil {
		e.log.Info("ruleengine", "engine_learn_skipped",
			"learning loop skipped: no engine snapshot store is attached",
			"owner", owner, "run_id", runID)
		return
	}
	snap, ok := e.h().EngineSnapshots().Get(runID)
	if !ok {
		e.log.Warn("ruleengine", "engine_learn_skipped",
			"learning loop skipped: no saved engine snapshot for this run (the precheck did not run, or the run resumed)",
			"owner", owner, "run_id", runID)
		return
	}
	stored := e.runs.ListFindings(owner, runID)
	findings := make([]ruleengine.LearnFinding, 0, len(stored))
	for _, f := range stored {
		lf := ruleengine.LearnFinding{
			ID:           f.ID,
			Title:        f.Title,
			Severity:     f.Severity,
			Lens:         f.Category,
			ChecklistID:  f.ChecklistID,
			File:         f.File,
			Line:         f.Line,
			Evidence:     f.Evidence,
			Scenario:     f.Scenario,
			EngineRuleID: f.EngineRuleID,
		}
		if f.EngineRuleID != "" {
			// Engine evidence was stamped "path:line: quote"
			// at promotion; the learner compares quotes, so
			// hand it the bare quote.
			lf.Evidence = strings.TrimPrefix(f.Evidence, fmt.Sprintf("%s:%d: ", f.File, f.Line))
		}
		findings = append(findings, lf)
	}
	results := e.h().RuleEngine().LearnFromRun(context.Background(), owner, runID, snap, findings)
	counts := map[string]int{}
	for _, o := range results {
		counts[o.Status]++
	}
	e.log.Verdict("ruleengine", "engine_learn_done",
		"learning loop finished for a completed run",
		"owner", owner, "run_id", runID,
		"candidates", len(results),
		"promoted", counts["promoted"], "covered", counts["covered"],
		"duplicates", counts["duplicate"], "rejected", counts["rejected"])
}

// NoteEngineDispute feeds one recorded owner dispute into
// the rule store: when the disputed finding was produced
// by an engine rule, the rule's dispute counter increments
// and a learned rule past the configured thresholds
// auto-quarantines (the transition and its diag line live
// in ruleengine.Store.RecordDispute). Anything else is a
// plain no-op: disputes on critic findings are telemetry
// only.
func (e *Engine) NoteEngineDispute(owner, runID string, rec outcomes.Record) {
	if rec.Kind != outcomes.KindDispute || rec.FindingID == "" || e.h().RuleEngine() == nil {
		return
	}
	f, err := e.runs.GetFinding(owner, rec.FindingID)
	if err != nil || f.EngineRuleID == "" {
		return
	}
	updated, found, quarantined := e.h().RuleEngine().Store().RecordDispute(
		f.EngineRuleID, e.cfg.EngineQuarantineMinDisputes, e.cfg.EngineQuarantineRate, time.Now().UTC())
	if !found {
		e.log.Warn("ruleengine", "engine_dispute_unknown_rule",
			"owner disputed an engine finding whose rule is not in the store",
			"owner", owner, "run_id", runID, "rule_id", f.EngineRuleID)
		return
	}
	e.log.Info("ruleengine", "engine_dispute_recorded",
		"owner dispute counted against an engine rule",
		"owner", owner, "run_id", runID, "rule_id", f.EngineRuleID,
		"disputes_total", updated.DisputesTotal, "hits_total", updated.HitsTotal,
		"quarantined", quarantined)
}
