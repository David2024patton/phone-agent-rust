// Command critic-engine runs the Critic rule engine locally
// (TODO T-I.15, spec v3: universal wasm execution). It loads
// the exact same critic_engine.wasm the server hosts, through
// the same ruleengine.LoadEngine wazero host the server's
// Bridge wraps, and evaluates the same TargetSnapshot and
// rule shapes, so a local catch is the catch the server
// precheck would have made at zero LLM tokens.
//
// Rules come from a bundle file in the shape the admin door
// GET /api/admin/engine/bundle.json serves (schema
// ccw-engine-rules), or, with no bundle, from the module's
// own seed_rules export: the seed pack the server hydrates
// its store from.
//
// Exit status: 0 when no finding reaches the -fail-on
// severity, 1 when one does, 2 for usage and load errors.
// The Git pre-commit hook (scripts/critic-engine-pre-commit.sh)
// drives this binary with -fail-on from its own config.
package main

import (
	"context"
	"crypto/sha256"
	"encoding/json"
	"flag"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"sort"
	"strings"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/ruleengine"
)

// severityRank orders the engine's severity vocabulary for
// the -fail-on threshold. An unknown severity ranks lowest,
// so a threshold never fails a run on a word it does not know.
func severityRank(s string) int {
	switch strings.ToLower(strings.TrimSpace(s)) {
	case "critical":
		return 4
	case "high":
		return 3
	case "medium":
		return 2
	case "low":
		return 1
	default:
		return 0
	}
}

type options struct {
	wasmPath    string
	wasmSHA     string
	bundlePath  string
	requestPath string
	format      string
	runID       string
	kind        string
	failOn      string
	maxBytes    int
	timeoutMS   int
	maxMatches  int
	regexKB     int
}

func main() {
	os.Exit(run(os.Args[1:], os.Stdout, os.Stderr))
}

func run(args []string, stdout, stderr io.Writer) int {
	var o options
	fs := flag.NewFlagSet("critic-engine", flag.ContinueOnError)
	fs.SetOutput(stderr)
	fs.StringVar(&o.wasmPath, "wasm", envOr("CRITIC_ENGINE_WASM_PATH", ""),
		"path to critic_engine.wasm (default: engine/dist/critic_engine.wasm beside the repo root, then ./critic_engine.wasm)")
	fs.StringVar(&o.wasmSHA, "wasm-sha256", os.Getenv("CRITIC_ENGINE_WASM_SHA256"),
		"expected SHA-256 of the wasm; a mismatch refuses to run (fail closed)")
	fs.StringVar(&o.bundlePath, "bundle", os.Getenv("CRITIC_ENGINE_BUNDLE"),
		"rules bundle JSON (the /api/admin/engine/bundle.json shape); empty means the module's seed rules")
	fs.StringVar(&o.requestPath, "request", "",
		"evaluate this EvalRequest JSON document verbatim instead of scanning paths (the parity and debugging door)")
	fs.StringVar(&o.format, "format", "text", "output format: text or json (json prints the engine's raw result document)")
	fs.StringVar(&o.runID, "run-id", "cli", "run id stamped into the snapshot")
	fs.StringVar(&o.kind, "kind", "repo", "target kind stamped into the snapshot (repo, text, url)")
	fs.StringVar(&o.failOn, "fail-on", "high",
		"exit 1 when a finding reaches this severity (critical, high, medium, low, never)")
	fs.IntVar(&o.maxBytes, "max-bytes", 16777216, "snapshot byte cap, summed file contents")
	fs.IntVar(&o.timeoutMS, "timeout-ms", 60000, "engine eval timeout in milliseconds (local default is patient: the interpreter host on a loaded machine is slower than the server's configured budget)")
	fs.IntVar(&o.maxMatches, "max-matches-per-rule", 20, "per rule match cap handed to the engine")
	fs.IntVar(&o.regexKB, "regex-limit-kb", 64, "regex AST size limit handed to the engine, in KiB")
	fs.Usage = func() {
		fmt.Fprintf(stderr, "usage: critic-engine [flags] [file-or-dir ...]\n\nWith no paths, material is read from stdin as one file.\n\n")
		fs.PrintDefaults()
	}
	if err := fs.Parse(args); err != nil {
		return 2
	}
	if o.format != "text" && o.format != "json" {
		fmt.Fprintf(stderr, "critic-engine: -format must be text or json, got %q\n", o.format)
		return 2
	}
	wasm, err := resolveWasm(o.wasmPath)
	if err != nil {
		fmt.Fprintf(stderr, "critic-engine: %v\n", err)
		return 2
	}

	ctx := context.Background()
	log := diag.Discard("critic-engine")
	settings := ruleengine.Settings{
		WasmPath:          wasm,
		WasmSHA256:        o.wasmSHA,
		MaxSnapshotBytes:  o.maxBytes,
		MaxMemoryMB:       64,
		TimeoutMS:         o.timeoutMS,
		MaxMatchesPerRule: o.maxMatches,
		RegexSizeLimitKB:  o.regexKB,
	}
	eng, err := ruleengine.LoadEngine(ctx, settings, log)
	if err != nil {
		fmt.Fprintf(stderr, "critic-engine: load engine: %v\n", err)
		return 2
	}
	defer func() { _ = eng.Close(ctx) }()

	var reqJSON []byte
	if o.requestPath != "" {
		reqJSON, err = os.ReadFile(o.requestPath)
		if err != nil {
			fmt.Fprintf(stderr, "critic-engine: read request: %v\n", err)
			return 2
		}
	} else {
		reqJSON, err = buildRequest(ctx, eng, o, fs.Args(), stderr)
		if err != nil {
			fmt.Fprintf(stderr, "critic-engine: %v\n", err)
			return 2
		}
	}

	out, err := eng.Eval(ctx, reqJSON)
	if err != nil {
		fmt.Fprintf(stderr, "critic-engine: eval: %v\n", err)
		return 2
	}
	var result ruleengine.EvalResult
	if err := json.Unmarshal(out, &result); err != nil {
		fmt.Fprintf(stderr, "critic-engine: parse engine result: %v\n", err)
		return 2
	}
	if result.Error != "" {
		fmt.Fprintf(stderr, "critic-engine: engine error: %s\n", result.Error)
		return 2
	}

	if o.format == "json" {
		// The engine's own serialization, byte for byte: the
		// parity contract across the three hosts.
		_, _ = stdout.Write(append(out, '\n'))
	} else {
		renderText(stdout, result)
	}
	for _, ref := range result.Refusals {
		fmt.Fprintf(stderr, "critic-engine: rule %s refused (%s): %s\n", ref.RuleID, ref.Primitive, ref.Reason)
	}

	threshold := severityRank(o.failOn)
	if o.failOn == "never" {
		threshold = -1
	}
	for _, f := range result.Findings {
		if threshold >= 0 && severityRank(f.Severity) >= threshold {
			return 1
		}
	}
	return 0
}

func envOr(key, fallback string) string {
	if v := os.Getenv(key); v != "" {
		return v
	}
	return fallback
}

// resolveWasm finds the engine artifact: the flag value when
// given, else the repo layout default relative to the
// working directory, else a bare critic_engine.wasm.
func resolveWasm(flagValue string) (string, error) {
	if flagValue != "" {
		if _, err := os.Stat(flagValue); err != nil {
			return "", fmt.Errorf("wasm %q: %w", flagValue, err)
		}
		return flagValue, nil
	}
	for _, cand := range []string{
		filepath.Join("engine", "dist", "critic_engine.wasm"),
		"critic_engine.wasm",
	} {
		if _, err := os.Stat(cand); err == nil {
			return cand, nil
		}
	}
	return "", fmt.Errorf("no critic_engine.wasm found; pass -wasm or set CRITIC_ENGINE_WASM_PATH (build it with engine/build-wasm.sh)")
}

// buildRequest scans the argument paths (or stdin) into a
// TargetSnapshot through the server's own builder and pairs
// it with the bundle or seed rules.
func buildRequest(ctx context.Context, eng *ruleengine.Engine, o options, paths []string, stderr io.Writer) ([]byte, error) {
	material, err := scanMaterial(paths, o.maxBytes, stderr)
	if err != nil {
		return nil, err
	}
	snap, truncated := ruleengine.BuildSnapshot(o.runID, o.kind, material, o.maxBytes)
	if truncated {
		fmt.Fprintf(stderr, "critic-engine: snapshot truncated at the %d byte cap; later files were not scanned\n", o.maxBytes)
	}
	rules, err := loadRules(ctx, eng, o.bundlePath)
	if err != nil {
		return nil, err
	}
	req := ruleengine.EvalRequest{
		SchemaVersion: ruleengine.SchemaVersion,
		Snapshot:      snap,
		Rules:         rules,
		Config: &ruleengine.EngineConfig{
			RegexSizeLimitBytes: o.regexKB * 1024,
			MaxMatchesPerRule:   o.maxMatches,
		},
	}
	return json.Marshal(req)
}

// scanMaterial flattens the argument paths into the seam
// format the snapshot builder splits on, the same seams the
// server's flatten package writes. Directories are walked in
// sorted path order so the snapshot is deterministic; .git
// internals are never scanned. With no paths, stdin becomes
// one file named by the target kind's head name.
func scanMaterial(paths []string, maxBytes int, stderr io.Writer) (string, error) {
	if len(paths) == 0 {
		data, err := io.ReadAll(os.Stdin)
		if err != nil {
			return "", fmt.Errorf("read stdin: %w", err)
		}
		return string(data), nil
	}
	var files []string
	for _, p := range paths {
		info, err := os.Stat(p)
		if err != nil {
			return "", fmt.Errorf("path %q: %w", p, err)
		}
		if !info.IsDir() {
			files = append(files, p)
			continue
		}
		root := filepath.Clean(p)
		err = filepath.WalkDir(root, func(path string, d os.DirEntry, err error) error {
			if err != nil {
				return err
			}
			if d.IsDir() {
				if d.Name() == ".git" && path != root {
					return filepath.SkipDir
				}
				return nil
			}
			files = append(files, path)
			return nil
		})
		if err != nil {
			return "", fmt.Errorf("walk %q: %w", p, err)
		}
	}
	sort.Strings(files)
	var b strings.Builder
	for _, f := range files {
		data, err := os.ReadFile(f)
		if err != nil {
			fmt.Fprintf(stderr, "critic-engine: skip %s: %v\n", f, err)
			continue
		}
		if maxBytes > 0 && len(data) > maxBytes {
			fmt.Fprintf(stderr, "critic-engine: %s exceeds the snapshot cap on its own; the builder truncates it in place order\n", f)
		}
		fmt.Fprintf(&b, "===== FILE: %s =====\n", filepath.ToSlash(f))
		b.Write(data)
		if len(data) == 0 || data[len(data)-1] != '\n' {
			b.WriteByte('\n')
		}
	}
	return b.String(), nil
}

// loadRules reads the bundle's rules array, or falls back to
// the module's seed_rules export. Either way the result is
// the wire Rule shape the engine consumes; the bundle's own
// bundle_sha256 is verified when present so a corrupted or
// truncated download refuses loudly instead of scanning
// with half a rule set.
func loadRules(ctx context.Context, eng *ruleengine.Engine, bundlePath string) ([]ruleengine.Rule, error) {
	if bundlePath == "" {
		raw, err := eng.SeedRules(ctx)
		if err != nil {
			return nil, fmt.Errorf("seed rules export: %w", err)
		}
		var rules []ruleengine.Rule
		if err := json.Unmarshal(raw, &rules); err != nil {
			return nil, fmt.Errorf("parse seed rules: %w", err)
		}
		return rules, nil
	}
	data, err := os.ReadFile(bundlePath)
	if err != nil {
		return nil, fmt.Errorf("read bundle: %w", err)
	}
	var bundle struct {
		Schema       string            `json:"schema"`
		BundleSHA256 string            `json:"bundle_sha256"`
		Rules        []json.RawMessage `json:"rules"`
	}
	if err := json.Unmarshal(data, &bundle); err != nil {
		return nil, fmt.Errorf("parse bundle: %w", err)
	}
	if bundle.Schema != "" && bundle.Schema != "ccw-engine-rules" {
		return nil, fmt.Errorf("bundle schema %q is not ccw-engine-rules", bundle.Schema)
	}
	if bundle.BundleSHA256 != "" {
		rulesBytes, err := json.Marshal(bundle.Rules)
		if err != nil {
			return nil, fmt.Errorf("re-marshal bundle rules: %w", err)
		}
		sum := sha256Hex(rulesBytes)
		if sum != bundle.BundleSHA256 {
			return nil, fmt.Errorf("bundle sha256 mismatch: header says %s, rules hash to %s; refusing a corrupted bundle", bundle.BundleSHA256, sum)
		}
	}
	rules := make([]ruleengine.Rule, 0, len(bundle.Rules))
	for _, raw := range bundle.Rules {
		var r ruleengine.Rule
		if err := json.Unmarshal(raw, &r); err != nil {
			return nil, fmt.Errorf("parse bundle rule: %w", err)
		}
		rules = append(rules, r)
	}
	return rules, nil
}

func sha256Hex(data []byte) string {
	sum := sha256.Sum256(data)
	return fmt.Sprintf("%x", sum)
}

// renderText prints one block per finding, then the summary
// line the hook and the editor extension read.
func renderText(w io.Writer, result ruleengine.EvalResult) {
	for _, f := range result.Findings {
		loc := f.Path
		if f.Line > 0 {
			loc = fmt.Sprintf("%s:%d", f.Path, f.Line)
		}
		fmt.Fprintf(w, "%s %s %s\n  %s\n", strings.ToUpper(f.Severity), f.RuleID, loc, f.Title)
		if f.Message != "" {
			fmt.Fprintf(w, "  %s\n", f.Message)
		}
		if f.Quote != "" {
			fmt.Fprintf(w, "  > %s\n", f.Quote)
		}
	}
	fmt.Fprintf(w, "critic-engine: %d findings, %d rules evaluated, %d refused, %d files scanned\n",
		len(result.Findings), result.Stats.RulesEvaluated, result.Stats.RulesRefused, result.Stats.FilesScanned)
}
