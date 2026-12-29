package runexec

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"strconv"
	"strings"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/idgen"
	"criticworkbench/internal/ruleengine"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surrealdb"
	"criticworkbench/internal/walk"
)

// This file is the pipeline wiring for the deterministic
// rule engine (spec section 6, TODO T-I.6 and T-I.9): boot
// attach (load the wasm, hydrate ccw_engine_rule, seed the
// Pack A rules) and the per-run precheck that promotes
// engine findings onto the run before the panel, at zero
// LLM tokens, and hands the panel a suppression list so the
// critics do not re-report what the engine already caught.

const tableEngineRule = "ccw_engine_rule"

// engineRuleRecord is the stored shape of a
// ruleengine.Record in ccw_engine_rule; same shadow
// discipline as findingRecord (the injected record id gets
// a defined, ignored home in SurrealID).
type engineRuleRecord struct {
	SurrealID     string          `json:"id,omitempty"`
	ID            string          `json:"rule_id"`
	OwnerID       string          `json:"owner_id"`
	SchemaVersion string          `json:"schema_version"`
	RuleJSON      json.RawMessage `json:"rule_json"`
	Origin        string          `json:"origin"`
	Status        string          `json:"status"`
	HitsTotal     int             `json:"hits_total"`
	DisputesTotal int             `json:"disputes_total"`
	VerifiedRunID string          `json:"verified_run_id,omitempty"`
	Deleted       bool            `json:"deleted,omitempty"`
	CreatedAt     time.Time       `json:"created_at"`
	UpdatedAt     time.Time       `json:"updated_at"`
	LastHitAt     time.Time       `json:"last_hit_at,omitempty"`
	FormatVersion int             `json:"format_version"`
}

func engineRuleToRecord(r ruleengine.Record) engineRuleRecord {
	return engineRuleRecord{
		ID: r.ID, OwnerID: r.OwnerID, SchemaVersion: r.SchemaVersion,
		RuleJSON: r.RuleJSON, Origin: r.Origin, Status: r.Status,
		HitsTotal: r.HitsTotal, DisputesTotal: r.DisputesTotal,
		VerifiedRunID: r.VerifiedRunID, Deleted: r.Deleted, CreatedAt: r.CreatedAt,
		UpdatedAt: r.UpdatedAt, LastHitAt: r.LastHitAt,
		FormatVersion: r.FormatVersion,
	}
}

func (r engineRuleRecord) toRecord() ruleengine.Record {
	return ruleengine.Record{
		ID: r.ID, OwnerID: r.OwnerID, SchemaVersion: r.SchemaVersion,
		RuleJSON: r.RuleJSON, Origin: r.Origin, Status: r.Status,
		HitsTotal: r.HitsTotal, DisputesTotal: r.DisputesTotal,
		VerifiedRunID: r.VerifiedRunID, Deleted: r.Deleted, CreatedAt: r.CreatedAt,
		UpdatedAt: r.UpdatedAt, LastHitAt: r.LastHitAt,
		FormatVersion: r.FormatVersion,
	}
}

func engineSettings(cfg config.Config) ruleengine.Settings {
	return ruleengine.Settings{
		WasmPath:              cfg.EngineWasmPath,
		WasmSHA256:            cfg.EngineWasmSHA256,
		MaxSnapshotBytes:      cfg.EngineMaxSnapshotBytes,
		MaxMemoryMB:           cfg.EngineMaxMemoryMB,
		TimeoutMS:             cfg.EngineTimeoutMS,
		MaxMatchesPerRule:     cfg.EngineMaxMatchesPerRule,
		RegexSizeLimitKB:      cfg.EngineRegexSizeLimitKB,
		MaxTotalMatches:       cfg.EngineMaxTotalMatches,
		QuarantineMinDisputes: cfg.EngineQuarantineMinDisputes,
		QuarantineRate:        cfg.EngineQuarantineRate,
	}
}

// attachEngine loads the rule engine and its rule store at
// boot. Every failure mode degrades to "no engine": the
// bridge comes back nil, runs proceed without engine
// findings, and the diag log says exactly why (the load
// refusal for a hash mismatch is emitted inside LoadEngine
// per spec 6.3). A missing wasm file is a Warn, not an
// error: development machines legitimately have no artifact.
func AttachEngine(cfg config.Config, log *diag.Logger) *ruleengine.Bridge {
	settings := engineSettings(cfg)
	st := ruleengine.NewStore(log)
	if cfg.SurrealURL != "" && cfg.SurrealUser != "" {
		client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
		if err != nil {
			log.Error("ruleengine", "engine_rule_persistence_unavailable", "workbench database configured but client could not be built; engine rules live in memory only", "error", err.Error())
		} else {
			rows, err := client.GetAll(context.Background(), tableEngineRule)
			if err != nil {
				log.Warn("ruleengine", "engine_rule_hydration_failed", "could not hydrate engine rules from the workbench database", "error", err.Error())
			} else {
				loaded := 0
				for _, raw := range rows {
					var rec engineRuleRecord
					if json.Unmarshal(raw, &rec) == nil && rec.ID != "" {
						st.LoadRecord(rec.toRecord())
						loaded++
					}
				}
				log.Verdict("ruleengine", "engine_rule_persistence_on", "engine rules persist in the workbench database", "loaded", loaded)
			}
			st.OnPut = func(rec ruleengine.Record) error {
				return client.Put(context.Background(), tableEngineRule, rec.ID, engineRuleToRecord(rec))
			}
			st.OnDelete = func(id string) error {
				return client.Delete(context.Background(), tableEngineRule, id)
			}
		}
	} else {
		log.Warn("ruleengine", "engine_rule_persistence_off", "no workbench database configured; engine rules live in memory only")
	}

	engine, err := ruleengine.LoadEngine(context.Background(), settings, log)
	if err != nil {
		switch {
		case errors.Is(err, ruleengine.ErrSHAMismatch):
			log.Warn("ruleengine", "engine_unavailable", "rule engine disabled: the wasm failed its SHA-256 pin")
		case errors.Is(err, fs.ErrNotExist):
			log.Warn("ruleengine", "engine_unavailable", "rule engine disabled: no wasm artifact at the configured path", "path", settings.WasmPath)
		default:
			log.Warn("ruleengine", "engine_unavailable", "rule engine disabled: load failed", "error", err.Error())
		}
		return nil
	}
	seedJSON, err := engine.SeedRules(context.Background())
	if err != nil {
		log.Warn("ruleengine", "engine_unavailable", "rule engine disabled: seed export failed", "error", err.Error())
		return nil
	}
	seeds, err := ruleengine.SeedRecords(seedJSON, time.Now().UTC())
	if err != nil {
		log.Warn("ruleengine", "engine_unavailable", "rule engine disabled: seed pack does not parse", "error", err.Error())
		return nil
	}
	inserted := st.Seed(seeds)
	log.Verdict("ruleengine", "engine_loaded", "rule engine loaded and hash verified",
		"sha256", engine.SHA256(), "active_rules", len(st.ActiveRules()),
		"seed_rules", len(seeds), "seeds_inserted", inserted)
	return ruleengine.NewBridge(engine, st, settings, log)
}

// e.engineHTTPCaptures carries one URL run's captured target
// response from the site crawl to the engine precheck. The
// crawl (doWalk) runs during the fetch stage and the
// precheck during the panel stage, both inside
// executeRunCritics, so a run keyed map is the hand-off; the
// precheck consumes its entry with LoadAndDelete. A run that
// never reaches the precheck leaves at most one small entry,
// the same bounded shape as e.panelRunRelMaps.

// stashEngineHTTPCapture picks the crawl capture of the
// run's target page (the first of targetURLs, in order, that
// the crawl recorded) and holds it for the precheck in
// snapshot shape. It returns the held capture, or nil when
// the crawl recorded none of the target URLs: the precheck
// then builds a snapshot with no http block, and header
// rules evaluate to nothing for that run. For a pair run the
// primary URL's walk runs after the companion's, so the
// primary target's capture is the one the precheck sees.
// Every capture's dual-viewport diff (T-I.17) rides on the
// held capture's WalkerDiffs, whichever page the target is.
func (e *Engine) stashEngineHTTPCapture(runID string, captures []walk.PageCapture, targetURLs ...string) *ruleengine.HTTPCapture {
	for _, target := range targetURLs {
		for _, pc := range captures {
			if pc.URL == target {
				held := httpCaptureFromWalk(pc)
				// The dual-viewport diffs ride with the
				// held capture: money routes are usually
				// subpages, so every capture's diff is
				// collected, not only the target page's.
				for _, c := range captures {
					if c.WalkerDiff != nil {
						held.WalkerDiffs = append(held.WalkerDiffs, walkerDiffFromWalk(c.WalkerDiff))
					}
				}
				e.engineHTTPCaptures.Store(runID, held)
				return held
			}
		}
	}
	return nil
}

// walkerDiffFromWalk converts one crawl capture's
// dual-viewport diff into the snapshot shape, copying every
// value so the snapshot never aliases the crawl result.
func walkerDiffFromWalk(wd *walk.WalkerDiff) ruleengine.WalkerDiff {
	out := ruleengine.WalkerDiff{
		URL:          wd.URL,
		DesktopItems: wd.DesktopItems,
		MobileItems:  wd.MobileItems,
	}
	for _, it := range wd.MobileOnly {
		out.MobileOnly = append(out.MobileOnly, ruleengine.WalkerDiffItem{
			Kind: it.Kind, Key: it.Key, Quote: it.Quote,
		})
	}
	return out
}

// httpCaptureFromWalk converts one crawled page capture into
// the snapshot http block shape, copying every value so the
// snapshot never aliases the crawl result.
func httpCaptureFromWalk(pc walk.PageCapture) *ruleengine.HTTPCapture {
	out := &ruleengine.HTTPCapture{
		FinalURL:   pc.URL,
		StatusCode: pc.StatusCode,
		Headers:    make(map[string][]string, len(pc.Headers)),
		SetCookies: append([]string(nil), pc.SetCookies...),
	}
	for name, values := range pc.Headers {
		out.Headers[name] = append([]string(nil), values...)
	}
	return out
}

// runEnginePrecheck runs the engine over one run's snapshot
// source, promotes the findings onto the run, and returns
// the suppression section to append to the panel material
// (empty when nothing was caught or the engine is off), the
// number of promoted findings the store refused, and
// whether the engine actually EVALUATED the snapshot. The
// count is the caller's to fold into the run's settled
// finding_store_failed total (gate fix round 3,
// 2026-12-04): the refusal used to be logged here and
// skipped, so a run could land done and complete with a
// promoted engine finding absent. A precheck failure never
// fails the run: the panel judges without it, exactly like
// the mechanical precheck.
//
// The evaluated flag exists because the other two returns
// cannot express "did not evaluate" (gate fix round 6,
// 2026-12-05): a nil engine and an eval error both used to
// return the same ("", 0) as a clean pass, and the caller
// treated any call as a clean re-run, so a repair resume
// whose engine was down discharged the standing engine
// share without re-promoting anything, and the run landed
// complete missing the lost findings. A precheck that did
// not evaluate reports false, and the caller carries the
// standing share untouched, exactly like a plain resume.
//
// stillCurrent is the caller's attempt-generation guard
// (gate fix round 4, 2026-12-05): the precheck used to run
// before the execution's first guard check on the
// post-fetch path, so a run reaped during its fetch or
// during the local-panel acquire wait still stored its
// promoted findings, and the successor's precheck then
// promoted every one of them a second time under fresh
// IDs. The guard is consulted before the store loop and
// before every store; a superseded precheck stores nothing
// further and reports no suppression (the execution stands
// down at its next guard point regardless). A nil guard
// means always current (direct test calls).
//
// The store loop also dedupes against the run's standing
// engine findings (same rule, file, and line): a from-start
// successor's clear spares engine findings (they belong to
// the engine pass, not to critic 1's judging pass), so
// without the dedupe the successor would promote a second
// copy of each. A deduped finding still joins the
// suppression list (it stands on the run; critics must not
// re-report it) but records no second hit.
func (e *Engine) runEnginePrecheck(ctx context.Context, owner, runID, sourceType, snapshotSource string, stillCurrent func() bool) (string, int, bool) {
	if e.h().RuleEngine() == nil {
		return "", 0, false
	}
	var httpCap *ruleengine.HTTPCapture
	if held, ok := e.engineHTTPCaptures.LoadAndDelete(runID); ok {
		httpCap, _ = held.(*ruleengine.HTTPCapture)
	}
	snap, truncated := ruleengine.BuildSnapshotWithHTTP(runID, sourceType, snapshotSource, e.cfg.EngineMaxSnapshotBytes, httpCap)
	// The learning loop (T-I.10) auto-verifies candidates
	// against this exact snapshot after the run completes,
	// so it is saved per run before the eval, whether or
	// not the engine catches anything this time.
	if e.h().EngineSnapshots() != nil {
		if err := e.h().EngineSnapshots().Save(owner, runID, snap); err != nil {
			e.log.Warn("ruleengine", "engine_snapshot_save_failed",
				"engine snapshot could not be saved; the learning loop will skip this run",
				"owner", owner, "run_id", runID, "error", err.Error())
		}
	}
	if truncated {
		e.log.Warn("ruleengine", "engine_snapshot_truncated",
			"engine snapshot hit the byte cap; later files were not scanned",
			"owner", owner, "run_id", runID, "cap", e.cfg.EngineMaxSnapshotBytes)
	}
	precheckStart := time.Now()
	res, err := e.h().RuleEngine().Precheck(ctx, snap)
	// The ROI dashboard's precheck time (T-I.16) is built
	// from this stamp and nothing else: every precheck
	// pass records its measured cost, success or failure.
	if _, serr := e.runs.SetRunEnginePrecheckMS(owner, runID, int(time.Since(precheckStart).Milliseconds())); serr != nil {
		e.log.Warn("ruleengine", "engine_precheck_stamp_failed",
			"engine precheck duration could not be stamped on the run",
			"owner", owner, "run_id", runID, "error", serr.Error())
	}
	if err != nil {
		e.log.Warn("ruleengine", "engine_precheck_failed",
			"engine precheck failed; the run continues without engine findings",
			"owner", owner, "run_id", runID, "error", err.Error())
		return "", 0, false
	}
	if len(res.Findings) == 0 {
		return "", 0, true
	}
	if stillCurrent != nil && !stillCurrent() {
		return "", 0, true
	}
	// The standing engine findings, keyed the way the
	// dedupe below matches: a successor's precheck must not
	// promote a second copy of a finding the clear spared.
	// The key carries the match's quote as well as its rule,
	// file, and line (gate fix round 5, 2026-12-05): two
	// distinct matches of one rule can land on one line
	// (two empty-alt images side by side, two different
	// tags), and under the old key a successor whose first
	// attempt stored only one of them met the stored twin's
	// key standing and skipped BOTH, so the never-stored
	// twin was never retried and its loss silently left the
	// accounting once the panel discharge cleared the share.
	// The stored finding's evidence carries its quote after
	// the "file:line: " prefix the store below writes.
	standing := map[string]bool{}
	for _, f := range e.runs.ListFindings(owner, runID) {
		if f.EngineRuleID != "" {
			standing[engineFindingKey(f.EngineRuleID, f.File, f.Line, engineQuoteOf(f))] = true
		}
	}
	stored := 0
	deduped := 0
	storeFailures := 0
	hitIDs := make([]string, 0, len(res.Findings))
	lines := make([]string, 0, len(res.Findings))
	for _, ef := range res.Findings {
		if stillCurrent != nil && !stillCurrent() {
			// Superseded mid-loop: the findings stored so
			// far were stored while this attempt was
			// current and stand; nothing further is stored,
			// and the store failures counted so far ride
			// back for the caller's (guarded) fold. The
			// evaluation itself DID happen, so the share
			// trade applies.
			return "", storeFailures, true
		}
		if standing[engineFindingKey(ef.RuleID, ef.Path, ef.Line, ef.Quote)] {
			deduped++
			lines = append(lines, fmt.Sprintf("- [%s] %s:%d: %s", ef.RuleID, ef.Path, ef.Line, ef.Title))
			continue
		}
		if _, err := e.runs.AddFinding(store.Finding{
			ID:           idgen.NewPrefixedID("finding-engine"),
			RunID:        runID,
			Owner:        owner,
			Critic:       1,
			Severity:     ef.Severity,
			Title:        ef.Title,
			Evidence:     fmt.Sprintf("%s:%d: %s", ef.Path, ef.Line, ef.Quote),
			File:         ef.Path,
			Line:         ef.Line,
			Confidence:   10,
			Category:     engineLensCategory(ef.Lens),
			ChecklistID:  ef.ChecklistID,
			Scenario:     ef.Message,
			EngineRuleID: ef.RuleID,
			CreatedAt:    time.Now().UTC(),
		}); err != nil {
			e.log.Refuse("ruleengine", "engine_finding_store_failed",
				"engine finding could not be stored on the run",
				"owner", owner, "run_id", runID, "rule_id", ef.RuleID, "error", err.Error())
			storeFailures++
			continue
		}
		stored++
		hitIDs = append(hitIDs, ef.RuleID)
		lines = append(lines, fmt.Sprintf("- [%s] %s:%d: %s", ef.RuleID, ef.Path, ef.Line, ef.Title))
	}
	if stored+deduped == 0 {
		return "", storeFailures, true
	}
	if len(hitIDs) > 0 {
		e.h().RuleEngine().Store().RecordHits(hitIDs, time.Now().UTC())
	}
	e.log.Verdict("ruleengine", "engine_findings_promoted",
		"engine findings promoted onto the run at zero LLM tokens",
		"owner", owner, "run_id", runID, "findings", stored, "already_standing", deduped)
	return "\n\n===== RULE ENGINE PRECHECK (deterministic, 0 LLM tokens) =====\n" +
		"The deterministic rule engine already caught the defects below and they are recorded on this run as findings. Do NOT re-report them; judge only what is not listed here.\n" +
		strings.Join(lines, "\n") + "\n", storeFailures, true
}

// engineFindingKey is the dedupe identity of one engine
// match: its rule, file, line, and quote. The quote is what
// separates two distinct matches of one rule on one line
// (gate fix round 5, 2026-12-05). A primitive whose quote
// is the whole line (the pattern primitive) produces
// matches whose stored records are identical in every
// field, so one key for them loses nothing distinguishable.
func engineFindingKey(ruleID, file string, line int, quote string) string {
	return ruleID + "|" + file + "|" + strconv.Itoa(line) + "|" + quote
}

// engineQuoteOf recovers a stored engine finding's match
// quote from its evidence, which the precheck's store
// writes as "file:line: quote". A stored shape without
// that prefix (none the precheck writes) falls back to the
// whole evidence as the quote component: the key stays
// deterministic, and such a finding simply never matches a
// fresh match's key.
func engineQuoteOf(f store.Finding) string {
	prefix := f.File + ":" + strconv.Itoa(f.Line) + ": "
	if strings.HasPrefix(f.Evidence, prefix) {
		return strings.TrimPrefix(f.Evidence, prefix)
	}
	return f.Evidence
}

// engineLensCategory maps a rule's lens onto the closed
// panel category set; anything outside it lands on code.
func engineLensCategory(lens string) string {
	switch strings.ToLower(strings.TrimSpace(lens)) {
	case "claims", "code", "compliance", "growth", "ux":
		return strings.ToLower(strings.TrimSpace(lens))
	default:
		return "code"
	}
}
