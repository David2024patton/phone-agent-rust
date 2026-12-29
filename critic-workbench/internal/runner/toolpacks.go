package runner

// Tool packs: the catalog tools (internal/toolcat, the
// CodeRabbit-shaped tool list) the runner executes against
// the clone, routed by the same census the language packs
// use. Each selected tool becomes one step named
// "tool:<id>" beside the pack steps, and its captured
// output is parsed into ToolFindings (toolfindings.go) the
// panel reads as evidence.
//
// Design rules:
//
//   - Selection is inventory driven: a tool runs when it
//     is repo-wide (its Languages carry "all") or when one
//     of its languages is present in the census. Nothing
//     runs for a language the repo does not contain.
//   - Exclusion table (a language pack that already ran
//     for the same language covers these catalog tools, so
//     running them too would prove the same thing twice):
//
//       catalog tool     excluded when
//       golangci-lint    pack:go ran (go vet ./...)
//       clippy           pack:rust ran (cargo check)
//
//     Everything else runs beside its pack: pack:python
//     is a compile pass, not a linter, so ruff, pylint,
//     and flake8 are NOT excluded by it, and the eslint
//     family (eslint, biome, oxlint, react-doctor) is
//     never excluded because no JavaScript or TypeScript
//     pack exists. When the gates fell through to
//     "go test ./...", pack:go did NOT run, so
//     golangci-lint may run if its binary is present.
//   - Suppression: when the repo's own scripts/check.sh
//     gated the run, the language tools are suppressed,
//     exactly the packs rule: the author's gate covers its
//     own languages. The repo-wide tools still run beside
//     the gate, because a gate script says nothing about
//     leaked secrets or known-vulnerable dependencies
//     (TestToolPacksCheckShKeepsSecuritySuppressesLanguage
//     pins this split). The gate condition is detected the
//     same way packsStep detects it (DiscoverGates
//     resolving to sh scripts/check.sh).
//   - Ordering and budget: multipurpose, secrets, and
//     vulnerability tools first (catalog order inside a
//     category), then the remaining repo-wide categories
//     (privacy, infrastructure), then language tools by
//     their language's file count descending, catalog
//     order breaking ties. At most MaxToolPacks tool steps
//     run per run, each under its catalog timeout (an
//     Options.ToolTimeouts override wins), all still
//     bounded by the whole-run deadline in ctx.
//   - Execution hygiene is the packs hygiene, through the
//     shared runCheckedStep: the tool is resolved in the
//     scrubbed environment only, a missing binary or a
//     child that cannot start or a timeout degrades to a
//     recorded skip (ExitCode -1, Status skipped, an Err
//     that says skipped, not passed), and a tool that runs
//     and exits non-zero is a real failure step with its
//     real exit code. The skip's Passed value is
//     three-state since Lane 5 item 5: an optional tool's
//     skip keeps Passed=true, a REQUIRED tool's skip
//     records Passed=false, and a required tool the
//     MaxToolPacks budget cut records the same not-pass
//     skip naming the budget, so no required scanner can
//     vanish from the pack in silence.
//   - A tool whose catalog Args are nil runs bare (the
//     binary alone, in the clone root): the catalog leaves
//     Args nil where honest arguments need a file list or
//     a ruleset the runner does not invent, and the tool's
//     own verdict on that invocation is recorded like any
//     other. Tools with no binary never reach selection:
//     toolcat.Runnable already excludes them.
//   - Go module hygiene (TODO T-I.19): after the catalog
//     steps, a Go repo with a go.mod at its root gets three
//     runner built-in steps riding the go binary itself:
//     go mod verify, go mod tidy -diff, and go fix -diff
//     ./..., in that order, named tool:go-mod-verify,
//     tool:go-mod-tidy, and tool:go-fix so their parsers
//     and findings take the same path as the catalog
//     tools'. They are suppressed under scripts/check.sh
//     like every language tool (the author's gate owns its
//     module hygiene), and they sit outside the
//     MaxToolPacks cap: the cap bounds the catalog survey,
//     and the hygiene set is fixed at three by
//     construction.
//   - Base image scans (TODO T-I.18): last in the
//     sequence, one tool:trivy-image step per base image
//     named by the repo's Dockerfiles and Compose files.
//     A repo's own code is only half its attack surface;
//     the images it stands on are the other half. The
//     steps are repo-wide security evidence like the
//     trivy filesystem scan, so scripts/check.sh does not
//     suppress them, but a SkipTools entry for trivy
//     switches them off with their parent tool. When the
//     threat database cache holds a Trivy DB, both trivy
//     steps read it (--cache-dir plus --skip-db-update)
//     instead of reaching for the network.

import (
	"context"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"

	"criticworkbench/internal/store"
	"criticworkbench/internal/toolcat"
)

// MaxToolPacks caps how many catalog tool steps one run
// executes. The catalog carries dozens of runnable tools
// and a repo can match many of them at once (every
// repo-wide tool, plus every tool for the "other" bucket);
// the cap keeps the precheck stage a bounded survey, not
// an afternoon.
const MaxToolPacks = 12

// catalogTools is the catalog seam the tool step builder
// reads: tests substitute a fake catalog of stub tools
// without touching the real one.
var catalogTools = toolcat.Runnable

// toolPacksStep selects the catalog tools that apply to the
// census inv and runs them in order, returning their steps.
// Under scripts/check.sh it returns only the repo-wide
// tools' steps (the suppression rule above), and it never
// returns an error: tool steps are evidence, not setup,
// exactly like the language packs.
func toolPacksStep(ctx context.Context, cloneDir string, env []string, inv *store.RouteInventory, opts Options) []StepResult {
	if inv == nil {
		return nil
	}
	gateArgv, hasGates := DiscoverGates(cloneDir)
	checkSh := hasGates && len(gateArgv) == 2 && gateArgv[0] == "sh" && gateArgv[1] == "scripts/check.sh"
	isGoTestGate := hasGates && len(gateArgv) >= 2 && gateArgv[0] == "go" && gateArgv[1] == "test"

	cacheArgs := trivyCacheArgs(opts)
	candidates, cut := toolCandidates(inv, isGoTestGate, checkSh, opts.SkipTools)
	steps := make([]StepResult, 0, len(candidates))
	for _, tool := range candidates {
		steps = append(steps, runTool(ctx, cloneDir, env, tool, opts.ToolTimeouts, cacheArgs))
	}
	for _, tool := range cut {
		if !tool.Required {
			continue
		}
		// A required tool the step budget cut never ran,
		// and a required tool that never ran must not pass
		// in silence (Lane 5 item 5): it records the same
		// not-pass skip an absent binary records, naming
		// the budget as the reason.
		steps = append(steps, StepResult{
			Name:     "tool:" + tool.ID,
			Command:  tool.Binary,
			ExitCode: -1,
			Passed:   false,
			Status:   StepSkipped,
			Err:      fmt.Sprintf("the %s check was skipped, not passed: the tool step budget (%d) was spent before it ran, and the check is required, so the skip counts against the pack", tool.Name, MaxToolPacks),
		})
	}
	if !checkSh && goHygieneApplies(cloneDir, inv) {
		steps = append(steps, goHygieneSteps(ctx, cloneDir, env, opts.ToolTimeouts)...)
	}
	steps = append(steps, trivyImageSteps(ctx, cloneDir, env, opts, cacheArgs)...)
	return steps
}

// goHygieneApplies reports whether the Go module hygiene
// steps apply to this clone: the census found Go files
// and a go.mod sits at the clone root. A Go repo without
// a root go.mod (a multi-module tree, a GOPATH relic) has
// no single module for the hygiene commands to judge, so
// they do not run.
func goHygieneApplies(cloneDir string, inv *store.RouteInventory) bool {
	if inv == nil {
		return false
	}
	hasGo := false
	for _, rc := range inv.ByLanguage {
		if rc.Key == "go" && rc.Files > 0 {
			hasGo = true
		}
	}
	if !hasGo {
		return false
	}
	info, err := os.Stat(filepath.Join(cloneDir, "go.mod"))
	return err == nil && !info.IsDir()
}

// goHygieneStep is one module hygiene command: its step
// ID (the parser registry keys on it), the display name
// the skip wording uses, the argv, and its budget.
type goHygieneStep struct {
	id      string
	display string
	argv    []string
	timeout time.Duration
}

// goHygieneStepList is the designed hygiene sequence, in
// run order: prove the module graph is intact, prove it
// is tidy, then prove no automated fix is pending.
var goHygieneStepList = []goHygieneStep{
	{"go-mod-verify", "Go module verification", []string{"go", "mod", "verify"}, 2 * time.Minute},
	{"go-mod-tidy", "Go module tidiness", []string{"go", "mod", "tidy", "-diff"}, 2 * time.Minute},
	{"go-fix", "Go fix", []string{"go", "fix", "-diff", "./..."}, 2 * time.Minute},
}

// goHygieneSteps runs the hygiene sequence through the
// shared checked-step runner, so a missing go binary or
// a timeout degrades to the same recorded skip a catalog
// tool gets.
func goHygieneSteps(ctx context.Context, cloneDir string, env []string, overrides map[string]time.Duration) []StepResult {
	steps := make([]StepResult, 0, len(goHygieneStepList))
	for _, hs := range goHygieneStepList {
		timeout := hs.timeout
		if v, ok := overrides[hs.id]; ok && v > 0 {
			timeout = v
		}
		steps = append(steps, runCheckedStep(ctx, cloneDir, env, "tool:"+hs.id, hs.argv, hs.display, timeout, false))
	}
	return steps
}

// toolCandidate is one selected tool plus the sort keys the
// ordering rule needs: its category bucket and, for a
// language tool, the file count of its best matching
// language in the census.
type toolCandidate struct {
	tool   toolcat.Tool
	bucket int
	count  int
}

// toolBucket orders categories for execution: multipurpose,
// secrets, and vulnerability first, then the other
// repo-wide categories, then language tools.
func toolBucket(category string) int {
	switch category {
	case toolcat.CategoryMultipurpose:
		return 0
	case toolcat.CategorySecrets:
		return 1
	case toolcat.CategoryVulnerability:
		return 2
	case toolcat.CategoryLanguage:
		return 4
	default:
		return 3
	}
}

// toolCandidates builds the applicable tools for the
// census, applies the skip list and the exclusion table,
// orders them by the budget rule, and caps the result at
// MaxToolPacks. The second return is the applicable tools
// the cap cut, in the same order, so the caller can record
// the required ones as not-pass skips instead of letting
// them vanish.
func toolCandidates(inv *store.RouteInventory, isGoTestGate bool, checkSh bool, skipTools []string) (selected []toolcat.Tool, cut []toolcat.Tool) {
	counts := map[string]int{}
	if inv != nil {
		for _, rc := range inv.ByLanguage {
			counts[rc.Key] = rc.Files
		}
	}
	packRan := map[string]bool{
		"go":   counts["go"] > 0 && !isGoTestGate && !checkSh,
		"rust": counts["rust"] > 0 && !checkSh,
	}
	excluded := map[string]bool{}
	if packRan["rust"] {
		excluded["clippy"] = true
	}

	skip := map[string]bool{}
	for _, id := range skipTools {
		skip[id] = true
	}

	var cands []toolCandidate
	for _, tool := range catalogTools() {
		if tool.Binary == "" || skip[tool.ID] || excluded[tool.ID] {
			continue
		}
		if checkSh && tool.Category == toolcat.CategoryLanguage {
			continue
		}
		applies := false
		best := 0
		for _, lang := range tool.Languages {
			if lang == toolcat.AllLanguages {
				applies = true
				continue
			}
			if n, ok := counts[lang]; ok && n > 0 {
				applies = true
				if n > best {
					best = n
				}
			}
		}
		if !applies {
			continue
		}
		cands = append(cands, toolCandidate{tool: tool, bucket: toolBucket(tool.Category), count: best})
	}
	sort.SliceStable(cands, func(i, j int) bool {
		if cands[i].bucket != cands[j].bucket {
			return cands[i].bucket < cands[j].bucket
		}
		if cands[i].bucket == 4 {
			return cands[i].count > cands[j].count
		}
		return false
	})
	var cutCands []toolCandidate
	if len(cands) > MaxToolPacks {
		cutCands = cands[MaxToolPacks:]
		cands = cands[:MaxToolPacks]
	}
	out := make([]toolcat.Tool, 0, len(cands))
	for _, c := range cands {
		out = append(out, c.tool)
	}
	cut = make([]toolcat.Tool, 0, len(cutCands))
	for _, c := range cutCands {
		cut = append(cut, c.tool)
	}
	return out, cut
}

// runTool executes one catalog tool, or records its
// degraded skip, through the shared checked-step runner.
// The effective timeout is the tool's catalog budget (an
// Options.ToolTimeouts override keyed by tool ID wins over
// it), cut down to the time left in the whole run inside
// runCheckedStep. cacheArgs are the threat database cache
// arguments, appended to the trivy step only: they name a
// machine-local cache the catalog cannot know about.
func runTool(ctx context.Context, cloneDir string, env []string, tool toolcat.Tool, overrides map[string]time.Duration, cacheArgs []string) StepResult {
	timeout := tool.Timeout
	if v, ok := overrides[tool.ID]; ok && v > 0 {
		timeout = v
	}
	argv := make([]string, 0, len(tool.Args)+len(cacheArgs)+1)
	argv = append(argv, tool.Binary)
	argv = append(argv, tool.Args...)
	if tool.ID == "trivy" {
		argv = append(argv, cacheArgs...)
	}
	return runCheckedStep(ctx, cloneDir, env, "tool:"+tool.ID, argv, tool.Name, timeout, tool.Required)
}

// MaxTrivyImageScans caps how many base images one run
// scans. A monorepo can name dozens of images across its
// Dockerfiles; the cap keeps the image stage a bounded
// survey in the same spirit as MaxToolPacks.
const MaxTrivyImageScans = 4

// trivyCacheArgs returns the arguments that point trivy
// at the synced threat database cache, or nil when the
// cache holds no Trivy DB. With a cache present, trivy
// reads it and never reaches for the network to update;
// without one, trivy runs with its own defaults.
func trivyCacheArgs(opts Options) []string {
	cacheDir := filepath.Join(vulnDBDir(opts), "trivy")
	info, err := os.Stat(filepath.Join(cacheDir, "db"))
	if err != nil || !info.IsDir() {
		return nil
	}
	return []string{"--cache-dir", cacheDir, "--skip-db-update", "--skip-java-db-update"}
}

// trivyImageSteps builds one image scan step per base
// image the clone's Dockerfiles and Compose files name,
// in first-named order, capped at MaxTrivyImageScans.
// A SkipTools entry for trivy switches the scans off
// with their parent tool.
func trivyImageSteps(ctx context.Context, cloneDir string, env []string, opts Options, cacheArgs []string) []StepResult {
	for _, id := range opts.SkipTools {
		if id == "trivy" {
			return nil
		}
	}
	images := baseImages(cloneDir)
	steps := make([]StepResult, 0, len(images))
	timeout := 5 * time.Minute
	if v, ok := opts.ToolTimeouts["trivy-image"]; ok && v > 0 {
		timeout = v
	}
	// The image scans inherit the trivy catalog entry's
	// required flag (Lane 5 item 5): they are the same
	// scanner's second surface, so an absent trivy binary
	// counts against the pack on the image steps exactly
	// as it does on the filesystem step.
	required := false
	for _, tool := range catalogTools() {
		if tool.ID == "trivy" {
			required = tool.Required
		}
	}
	for _, image := range images {
		argv := []string{"trivy", "image", "--format", "json"}
		argv = append(argv, cacheArgs...)
		argv = append(argv, image)
		steps = append(steps, runCheckedStep(ctx, cloneDir, env, "tool:trivy-image", argv, "Trivy image scan of "+image, timeout, required))
	}
	return steps
}

// baseImages extracts the base image references a clone
// stands on: Dockerfile FROM lines and Compose image:
// lines, across every such file in the tree, deduplicated
// in first-named order and capped at MaxTrivyImageScans.
// Stage aliases, scratch, and values built from variables
// ($VAR or ${VAR}) are skipped: an alias names a stage in
// the same file, scratch is no image at all, and a
// variable's value is unknowable without the build's own
// arguments, so scanning it would be guessing.
func baseImages(cloneDir string) []string {
	var out []string
	seen := map[string]bool{}
	add := func(image string) {
		if image == "" || seen[image] || len(out) >= MaxTrivyImageScans {
			return
		}
		seen[image] = true
		out = append(out, image)
	}
	for _, rel := range collectPackPaths(cloneDir) {
		base := rel
		if idx := strings.LastIndex(rel, "/"); idx >= 0 {
			base = rel[idx+1:]
		}
		data, err := os.ReadFile(filepath.Join(cloneDir, rel))
		if err != nil {
			continue
		}
		switch {
		case base == "Dockerfile" || strings.HasPrefix(base, "Dockerfile."):
			for _, image := range dockerfileImages(string(data)) {
				add(image)
			}
		case base == "docker-compose.yml" || base == "docker-compose.yaml" || base == "compose.yml" || base == "compose.yaml":
			for _, image := range composeImages(string(data)) {
				add(image)
			}
		}
	}
	return out
}

// dockerfileImages reads the FROM lines of one
// Dockerfile: the image each stage stands on, with stage
// aliases (FROM x AS name, later FROM name) resolved to
// the skip they are.
func dockerfileImages(content string) []string {
	aliases := map[string]bool{}
	var out []string
	for _, line := range strings.Split(content, "\n") {
		fields := strings.Fields(line)
		if len(fields) < 2 || !strings.EqualFold(fields[0], "FROM") {
			continue
		}
		i := 1
		for i < len(fields) && strings.HasPrefix(fields[i], "--") {
			i++
		}
		if i >= len(fields) {
			continue
		}
		image := fields[i]
		if i+2 < len(fields) && strings.EqualFold(fields[i+1], "AS") {
			aliases[fields[i+2]] = true
		}
		if image == "scratch" || aliases[image] || strings.Contains(image, "$") {
			continue
		}
		out = append(out, image)
	}
	return out
}

// composeImages reads the image: lines of one Compose
// file. Only the first value token counts; quotes are
// stripped, and a value built from an environment
// variable is skipped for the same reason as in
// dockerfileImages.
func composeImages(content string) []string {
	var out []string
	for _, line := range strings.Split(content, "\n") {
		trimmed := strings.TrimSpace(line)
		if !strings.HasPrefix(trimmed, "image:") {
			continue
		}
		value := strings.TrimSpace(strings.TrimPrefix(trimmed, "image:"))
		fields := strings.Fields(value)
		if len(fields) == 0 {
			continue
		}
		image := strings.Trim(fields[0], `"'`)
		if image == "" || strings.Contains(image, "$") {
			continue
		}
		out = append(out, image)
	}
	return out
}

// toolStepID returns the catalog tool ID a step records,
// or "" when the step is not a tool step.
func toolStepID(step StepResult) string {
	return strings.TrimPrefix(step.Name, "tool:")
}

func isToolStep(step StepResult) bool {
	return strings.HasPrefix(step.Name, "tool:")
}
