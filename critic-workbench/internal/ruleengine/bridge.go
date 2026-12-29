package ruleengine

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	"criticworkbench/internal/diag"
)

// Bridge runs engine prechecks: it takes the store's active
// rules and one snapshot, evaluates them in the wasm engine,
// and reports the result. Every spec 6.3 diagnostic for the
// eval path is emitted here or in LoadEngine:
// engine_sha256_mismatch (load), engine_eval_done,
// engine_eval_timeout, plus one engine_rule_refused line per
// refused rule so a refusal is never silent.
type Bridge struct {
	engine   *Engine
	store    *Store
	settings Settings
	log      *diag.Logger
}

// NewBridge wires an engine to a rule store.
func NewBridge(engine *Engine, store *Store, settings Settings, log *diag.Logger) *Bridge {
	if log == nil {
		log = diag.Discard("ruleengine")
	}
	return &Bridge{engine: engine, store: store, settings: settings, log: log}
}

// Engine returns the underlying engine (for its digest).
func (b *Bridge) Engine() *Engine { return b.engine }

// Store returns the rule store.
func (b *Bridge) Store() *Store { return b.store }

// Precheck evaluates the store's active rules against one
// snapshot. A snapshot with no active rules is a cheap no-op
// that still reports engine_eval_done with zero counts.
func (b *Bridge) Precheck(ctx context.Context, snap Snapshot) (EvalResult, error) {
	started := time.Now()
	rules := b.store.ActiveRules()
	req := EvalRequest{
		SchemaVersion: SchemaVersion,
		Snapshot:      snap,
		Rules:         rules,
		Config: &EngineConfig{
			RegexSizeLimitBytes: b.settings.RegexSizeLimitKB * 1024,
			MaxMatchesPerRule:   b.settings.MaxMatchesPerRule,
		},
	}
	reqJSON, err := json.Marshal(req)
	if err != nil {
		return EvalResult{}, fmt.Errorf("ruleengine: marshal eval request: %w", err)
	}
	if b.settings.MaxSnapshotBytes > 0 && len(reqJSON) > b.settings.MaxSnapshotBytes {
		b.log.Refuse("ruleengine", "engine_snapshot_too_large",
			"engine precheck refused: eval request exceeds the snapshot byte cap",
			"run_id", snap.RunID, "bytes", len(reqJSON), "cap", b.settings.MaxSnapshotBytes)
		return EvalResult{}, ErrSnapshotTooLarge
	}
	out, err := b.engine.Eval(ctx, reqJSON)
	if err != nil {
		if errors.Is(err, ErrTimeout) {
			b.log.Warn("ruleengine", "engine_eval_timeout",
				"engine eval exceeded the configured timeout; the run continues without engine findings",
				"run_id", snap.RunID, "timeout_ms", b.settings.TimeoutMS)
			return EvalResult{}, ErrTimeout
		}
		return EvalResult{}, err
	}
	var result EvalResult
	if err := json.Unmarshal(out, &result); err != nil {
		return EvalResult{}, fmt.Errorf("ruleengine: parse engine result: %w", err)
	}
	if result.Error != "" {
		b.log.Error("ruleengine", "engine_eval_error",
			"engine returned an error result", "run_id", snap.RunID, "error", result.Error)
		return EvalResult{}, fmt.Errorf("ruleengine: engine error: %s", result.Error)
	}
	for _, ref := range result.Refusals {
		b.log.Warn("ruleengine", "engine_rule_refused",
			"engine refused a rule", "run_id", snap.RunID,
			"rule_id", ref.RuleID, "primitive", ref.Primitive, "reason", ref.Reason)
	}
	b.log.Verdict("ruleengine", "engine_eval_done",
		"engine precheck complete",
		"run_id", snap.RunID,
		"rules_evaluated", result.Stats.RulesEvaluated,
		"rules_refused", result.Stats.RulesRefused,
		"files_scanned", result.Stats.FilesScanned,
		"findings", len(result.Findings),
		"elapsed_ms", time.Since(started).Milliseconds())
	return result, nil
}
