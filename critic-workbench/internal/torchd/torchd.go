// Package torchd is the drop-in rule engine adapter for a
// torch-style inference daemon (spec 2.4, TODO T-I.20): the
// same critic_engine.wasm the workbench hosts, loaded
// through the same hash pinned wazero bridge, screening
// text on its way into and out of generation.
//
// ScreenPrompt is the pre-prefill firewall: it runs before
// a prompt reaches the model and blocks indirect prompt
// injections, exposed keys, and anything else the rule set
// names. ScreenOutput is the post-generation verifier: it
// runs before generated text is released, and a block is
// the trigger point where the host daemon runs its one
// shot self-correction (regenerate once with the findings
// fed back) before it would rather withhold the output.
// The adapter never touches the generation path itself;
// policy lives in the rules, not in the token loop.
//
// The rules come from a bundle file in the exact shape the
// workbench's GET /api/admin/engine/bundle.json door serves
// (spec 2.5), so every rule the Critic learns protects the
// daemon as soon as a fresh bundle lands on disk. The
// adapter watches the file: every screen first checks
// whether the file changed and hot-reloads it when it did,
// with no restart and no dropped calls. Watch adds a
// background poll for daemons that would rather reload
// before the next call than on it.
//
// Fail closed throughout: a bundle that does not verify
// never loads, an engine error blocks the text it was
// screening, and a bad bundle edit keeps the last good rule
// set in force while the failure is reported through diag
// and LastReloadError, never silently swallowed.
package torchd

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"os"
	"sync"
	"sync/atomic"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/ruleengine"
)

// Config wires one adapter. Engine carries the wasm
// location, its SHA-256 pin, and every eval limit; no
// engine limit is compiled into this package.
type Config struct {
	Engine     ruleengine.Settings
	BundlePath string
	// PollInterval is Watch's bundle check cadence. Zero
	// selects the default of 2 seconds. The on-use check
	// before every screen runs regardless.
	PollInterval time.Duration
	Log          *diag.Logger
}

// Verdict is one screen's outcome. Allow is the whole
// decision; Findings names the rules that decided a block,
// so the host can log them, show them, or feed them into a
// self-correction retry. BundleSHA256 is the rule set that
// decided, which makes a verdict reproducible against the
// bundle that produced it.
type Verdict struct {
	Allow          bool
	Findings       []ruleengine.Finding
	Refusals       []ruleengine.Refusal
	BundleSHA256   string
	RulesEvaluated int
}

// Adapter screens prompts and outputs against a hot
// reloaded rule bundle. It is safe for concurrent use.
type Adapter struct {
	cfg    Config
	log    *diag.Logger
	engine *ruleengine.Engine

	mu        sync.RWMutex
	bridge    *ruleengine.Bridge
	fileHash  string // SHA-256 of the bundle file bytes in force
	bundleSHA string // the bundle's own declared and verified digest
	ruleCount int
	lastErr   error

	seq atomic.Uint64
}

// New loads the engine, verifies its pin, loads the bundle
// at cfg.BundlePath, and verifies the bundle before the
// first screen. Any failure is returned and no adapter
// exists: a daemon that cannot verify its rule set does
// not get to run without one by accident.
func New(ctx context.Context, cfg Config) (*Adapter, error) {
	log := cfg.Log
	if log == nil {
		log = diag.Discard("torchd")
	}
	if cfg.BundlePath == "" {
		return nil, fmt.Errorf("torchd: Config.BundlePath is required")
	}
	engine, err := ruleengine.LoadEngine(ctx, cfg.Engine, log)
	if err != nil {
		return nil, err
	}
	a := &Adapter{cfg: cfg, log: log, engine: engine}
	data, err := os.ReadFile(cfg.BundlePath)
	if err != nil {
		_ = engine.Close(ctx)
		return nil, fmt.Errorf("torchd: read rule bundle: %w", err)
	}
	bridge, bundleSHA, count, err := a.buildBridge(data)
	if err != nil {
		_ = engine.Close(ctx)
		return nil, err
	}
	a.bridge = bridge
	a.fileHash = fileDigest(data)
	a.bundleSHA = bundleSHA
	a.ruleCount = count
	log.Verdict("torchd", "torchd_bundle_loaded",
		"rule bundle loaded and verified",
		"path", cfg.BundlePath, "bundle_sha256", bundleSHA, "rules", count)
	return a, nil
}

// Close releases the engine runtime.
func (a *Adapter) Close(ctx context.Context) error {
	return a.engine.Close(ctx)
}

// BundleSHA256 returns the verified digest of the rule set
// currently in force.
func (a *Adapter) BundleSHA256() string {
	a.mu.RLock()
	defer a.mu.RUnlock()
	return a.bundleSHA
}

// RuleCount returns how many rule records the bundle in
// force carries.
func (a *Adapter) RuleCount() int {
	a.mu.RLock()
	defer a.mu.RUnlock()
	return a.ruleCount
}

// LastReloadError returns the most recent hot reload
// failure, or nil when the bundle in force loaded cleanly.
// A failed reload never swaps the rule set: the last good
// bundle keeps screening while this reports the problem.
func (a *Adapter) LastReloadError() error {
	a.mu.RLock()
	defer a.mu.RUnlock()
	return a.lastErr
}

// Reload checks the bundle file now and swaps the rule set
// if it changed. It returns the reload failure, if any;
// the previous rule set stays in force on failure.
func (a *Adapter) Reload() error {
	a.maybeReload()
	return a.LastReloadError()
}

// Watch polls the bundle file on the configured cadence
// and hot-reloads on change, until ctx ends. Screens also
// check on use, so Watch is an optimization for daemons
// that want the swap to land before the next call, not a
// requirement.
func (a *Adapter) Watch(ctx context.Context) {
	interval := a.cfg.PollInterval
	if interval <= 0 {
		interval = 2 * time.Second
	}
	ticker := time.NewTicker(interval)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			a.maybeReload()
		}
	}
}

// ScreenPrompt is the pre-prefill firewall: it screens one
// incoming prompt before generation. Allow false means the
// prompt must not reach the model as-is.
func (a *Adapter) ScreenPrompt(ctx context.Context, prompt string) (Verdict, error) {
	return a.screen(ctx, "prefill", "torchd_prompt", "torchd/prompt.txt", prompt)
}

// ScreenOutput is the post-generation verifier: it screens
// one generated text before release. Allow false is the
// host's trigger for its one shot self-correction, and for
// withholding the output if the retry still blocks.
func (a *Adapter) ScreenOutput(ctx context.Context, output string) (Verdict, error) {
	return a.screen(ctx, "verify", "torchd_output", "torchd/output.txt", output)
}

// screen presents the text to the engine as a one file
// snapshot, the shape every primitive already reads, and
// folds the result into a verdict. An engine error returns
// a blocking verdict alongside the error: unscreened text
// is never waved through.
func (a *Adapter) screen(ctx context.Context, stage, targetKind, path, text string) (Verdict, error) {
	a.maybeReload()
	a.mu.RLock()
	bridge := a.bridge
	bundleSHA := a.bundleSHA
	a.mu.RUnlock()

	snap := ruleengine.Snapshot{
		SchemaVersion: ruleengine.SchemaVersion,
		RunID:         fmt.Sprintf("torchd-%s-%d", stage, a.seq.Add(1)),
		TargetKind:    targetKind,
		Files: []ruleengine.SnapFile{
			{Path: path, Language: "text", SizeBytes: len(text), Content: text},
		},
	}
	res, err := bridge.Precheck(ctx, snap)
	if err != nil {
		a.log.Refuse("torchd", "torchd_screen_failed",
			"engine screen failed; the text is blocked, not waved through",
			"stage", stage, "error", err.Error())
		return Verdict{Allow: false, BundleSHA256: bundleSHA}, err
	}
	v := Verdict{
		Allow:          len(res.Findings) == 0,
		Findings:       res.Findings,
		Refusals:       res.Refusals,
		BundleSHA256:   bundleSHA,
		RulesEvaluated: res.Stats.RulesEvaluated,
	}
	if !v.Allow {
		ids := make([]string, 0, len(v.Findings))
		for _, f := range v.Findings {
			ids = append(ids, f.RuleID)
		}
		a.log.Warn("torchd", "torchd_blocked",
			"rule engine blocked screened text",
			"stage", stage, "rules", ids, "bundle_sha256", bundleSHA)
	}
	return v, nil
}

// maybeReload swaps the rule set when the bundle file's
// bytes have changed since the load in force. The check is
// a hash of the file, so an edit that lands between screens
// is picked up by the very next screen.
func (a *Adapter) maybeReload() {
	data, err := os.ReadFile(a.cfg.BundlePath)
	if err != nil {
		a.noteReloadError(fmt.Errorf("torchd: read rule bundle: %w", err))
		return
	}
	digest := fileDigest(data)
	a.mu.Lock()
	defer a.mu.Unlock()
	if digest == a.fileHash {
		return
	}
	bridge, bundleSHA, count, err := a.buildBridge(data)
	if err != nil {
		a.lastErr = err
		a.log.Refuse("torchd", "torchd_bundle_reload_failed",
			"rule bundle edit did not verify; the last good rule set stays in force",
			"path", a.cfg.BundlePath, "error", err.Error())
		return
	}
	a.bridge = bridge
	a.fileHash = digest
	a.bundleSHA = bundleSHA
	a.ruleCount = count
	a.lastErr = nil
	a.log.Verdict("torchd", "torchd_bundle_reloaded",
		"rule bundle hot reloaded",
		"path", a.cfg.BundlePath, "bundle_sha256", bundleSHA, "rules", count)
}

// noteReloadError records a bundle read failure under the
// write lock, keeping the last good rule set in force.
func (a *Adapter) noteReloadError(err error) {
	a.mu.Lock()
	defer a.mu.Unlock()
	if a.lastErr == nil || a.lastErr.Error() != err.Error() {
		a.log.Refuse("torchd", "torchd_bundle_read_failed",
			"rule bundle could not be read; the last good rule set stays in force",
			"path", a.cfg.BundlePath, "error", err.Error())
	}
	a.lastErr = err
}

// buildBridge parses and verifies bundle bytes and wires a
// fresh store and bridge over the shared engine. The old
// bridge keeps serving until the new one is fully built,
// so a swap never leaves the adapter without a rule set.
func (a *Adapter) buildBridge(data []byte) (*ruleengine.Bridge, string, int, error) {
	records, bundleSHA, err := parseBundle(data)
	if err != nil {
		return nil, "", 0, err
	}
	store := ruleengine.NewStore(a.log)
	for _, rec := range records {
		store.LoadRecord(rec)
	}
	return ruleengine.NewBridge(a.engine, store, a.cfg.Engine, a.log), bundleSHA, len(records), nil
}

// fileDigest hashes bundle file bytes for change
// detection; it is not the bundle's own integrity digest
// (that is bundle_sha256, verified in parseBundle).
func fileDigest(data []byte) string {
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:])
}
