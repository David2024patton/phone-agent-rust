// Runner packs: the per-language checks the runner adds on top
// of a repo's own gates.
//
// A repo's gates say what its author chose to enforce. The
// packs say what the runner itself can cheaply prove about the
// languages present in the clone: Go gets a vet run, Rust gets
// a cargo check, Dart gets an analyzer run, and Python gets a
// compile pass. Each pack that applies becomes a step named
// "pack:<language>" in the evidence pack, next to the gates
// step, so a verdict built on behavior can see both.
//
// Design rules:
//   - Packs never fail the run. Only runner setup errors
//     return errors from Run, and the packs run after setup.
//     A walk error mid-way still yields an inventory and steps
//     from whatever was collected.
//   - A pack whose tool is missing, cannot start, or runs out
//     of its budget degrades to a recorded skip: Passed=true
//     with a plain Err saying the check was skipped, not
//     passed. A degraded pack must never read as a pass of the
//     check itself, and must never block the verdict the way a
//     real failure does. A real non-zero exit keeps Passed=false
//     and its real exit code, exactly like the gates step.
//   - When the repo already runs scripts/check.sh, that script
//     is the author's chosen gate and no packs run at all. When
//     the gates fall through to "go test ./...", the Go pack is
//     suppressed too: go test already runs the default vet
//     subset, so a second vet run would prove nothing new.
//   - Tool lookup follows the scrubbed environment the
//     children actually receive, not the server process PATH,
//     so a pack never promises a tool its child cannot find.

package runner

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"

	"criticworkbench/internal/inventory"
	"criticworkbench/internal/store"
)

// Default per-pack timeouts. The whole-pack deadline still
// applies on top of each one; a pack also never runs past the
// time left in the run.
const (
	DefaultGoPackTimeout     = 2 * time.Minute
	DefaultRustPackTimeout   = 3 * time.Minute
	DefaultDartPackTimeout   = 3 * time.Minute
	DefaultPythonPackTimeout = 2 * time.Minute
)

// MaxPacks caps how many packs one run executes. Four packs
// are defined today, so the cap is a guard against a future
// pack list growing without a bound.
const MaxPacks = 4

// packSkipSegments are directory names whose trees the walk
// never enters and whose paths never reach the inventory or
// the pack applicability checks: vendored and generated trees
// are not the repo author's own code.
var packSkipSegments = map[string]bool{
	"vendor":       true,
	"node_modules": true,
	"third_party":  true,
	"Pods":         true,
}

// packCandidate is one language check that might apply to the
// clone: its step identity, the command, the budget, and the
// language file count that orders it against the other packs.
type packCandidate struct {
	lang    string
	display string
	argv    []string
	timeout time.Duration
	count   int
}

// packsStep censuses cloneDir, then runs every applicable
// language pack in language file count order, and returns the
// inventory plus the pack steps. It returns no steps at all
// when scripts/check.sh gates the repo. It never returns an
// error: packs are evidence, not setup.
func packsStep(ctx context.Context, cloneDir string, env []string, opts Options) (*store.RouteInventory, []StepResult) {
	paths := collectPackPaths(cloneDir)
	inv := inventory.Build(paths)

	gateArgv, hasGates := DiscoverGates(cloneDir)
	if hasGates && len(gateArgv) == 2 && gateArgv[0] == "sh" && gateArgv[1] == "scripts/check.sh" {
		return inv, nil
	}
	isGoTestGate := hasGates && len(gateArgv) >= 2 && gateArgv[0] == "go" && gateArgv[1] == "test"

	candidates := packCandidates(paths, inv, env, isGoTestGate, opts.GoRace)
	steps := make([]StepResult, 0, len(candidates))
	for _, cand := range candidates {
		steps = append(steps, runPack(ctx, cloneDir, env, cand, opts.PackTimeouts))
	}
	return inv, steps
}

// collectPackPaths walks cloneDir and returns the repo-relative
// slash paths of its files. The .git directory and any tree
// under a skipped segment are never entered. A walk error
// mid-way keeps whatever was collected so far: the census is
// best effort evidence and must not fail the run.
func collectPackPaths(cloneDir string) []string {
	var paths []string
	_ = filepath.WalkDir(cloneDir, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			if d != nil && d.IsDir() {
				return filepath.SkipDir
			}
			return nil
		}
		if d.IsDir() {
			if path != cloneDir && (d.Name() == ".git" || packSkipSegments[d.Name()]) {
				return filepath.SkipDir
			}
			return nil
		}
		rel, relErr := filepath.Rel(cloneDir, path)
		if relErr != nil {
			return nil
		}
		rel = filepath.ToSlash(rel)
		skipped := false
		for _, seg := range strings.Split(rel, "/") {
			if seg == ".git" || packSkipSegments[seg] {
				skipped = true
				break
			}
		}
		if skipped {
			return nil
		}
		paths = append(paths, rel)
		return nil
	})
	return paths
}

// packCandidates builds the applicable packs for the collected
// paths, ordered by that language's file count in the
// inventory, descending, and capped at MaxPacks. Building the
// list in the fixed go, rust, dart, python order and sorting
// stably keeps ties in that order.
func packCandidates(paths []string, inv *store.RouteInventory, env []string, isGoTestGate bool, goRace bool) []packCandidate {
	var hasGo, hasRust, hasDart, hasPython bool
	var hasRootPubspec bool
	for _, p := range paths {
		base := p
		if idx := strings.LastIndex(p, "/"); idx >= 0 {
			base = p[idx+1:]
		}
		switch {
		case strings.HasSuffix(p, ".go"):
			hasGo = true
		case strings.HasSuffix(p, ".rs"):
			hasRust = true
		case strings.HasSuffix(p, ".dart"):
			hasDart = true
		case strings.HasSuffix(p, ".py"):
			hasPython = true
		}
		if base == "Cargo.toml" {
			hasRust = true
		}
		if p == "pubspec.yaml" {
			hasRootPubspec = true
		}
	}

	counts := map[string]int{}
	if inv != nil {
		for _, rc := range inv.ByLanguage {
			counts[rc.Key] = rc.Files
		}
	}

	var out []packCandidate
	if hasGo && !isGoTestGate {
		out = append(out, packCandidate{
			lang:    "go",
			display: "Go",
			argv:    []string{"go", "vet", "./..."},
			timeout: DefaultGoPackTimeout,
			count:   counts["go"],
		})
	}
	if hasGo && goRace {
		out = append(out, packCandidate{
			lang:    "go-race",
			display: "Go Race Detector",
			argv:    []string{"go", "test", "-race", "-count=1", "./..."},
			timeout: DefaultGoPackTimeout,
			count:   counts["go"],
		})
	}
	if hasRust {
		out = append(out, packCandidate{
			lang:    "rust",
			display: "Rust",
			argv:    []string{"cargo", "check", "--quiet"},
			timeout: DefaultRustPackTimeout,
			count:   counts["rust"],
		})
	}
	if hasDart && hasRootPubspec {
		argv := []string{"dart", "analyze"}
		if _, ok := scrubbedLookPath(env, "flutter"); ok {
			argv = []string{"flutter", "analyze", "--no-pub"}
		}
		out = append(out, packCandidate{
			lang:    "dart",
			display: "Dart",
			argv:    argv,
			timeout: DefaultDartPackTimeout,
			count:   counts["dart"],
		})
	}
	if hasPython {
		out = append(out, packCandidate{
			lang:    "python",
			display: "Python",
			argv:    []string{"python3", "-m", "compileall", "-q", "."},
			timeout: DefaultPythonPackTimeout,
			count:   counts["python"],
		})
	}
	sort.SliceStable(out, func(i, j int) bool {
		return out[i].count > out[j].count
	})
	if len(out) > MaxPacks {
		out = out[:MaxPacks]
	}
	return out
}

// runPack executes one candidate, or records its degraded skip
// when the tool is unavailable. The effective timeout is the
// pack's own budget (an Options override wins over the
// default), cut down to the time left in the whole run when
// the run carries a deadline.
func runPack(ctx context.Context, cloneDir string, env []string, cand packCandidate, overrides map[string]time.Duration) StepResult {
	timeout := cand.timeout
	if v, ok := overrides[cand.lang]; ok && v > 0 {
		timeout = v
	}
	return runCheckedStep(ctx, cloneDir, env, "pack:"+cand.lang, cand.argv, cand.display, timeout, false)
}

// runCheckedStep is the shared degraded execution the packs
// and the catalog tool steps both use: it resolves the
// command's tool in the scrubbed environment, runs it through
// runStep, and degrades the environment failures (tool
// missing, child cannot start, budget exhausted) to a
// recorded skip with ExitCode -1 and Status StepSkipped. A
// real non-zero exit passes through untouched, with its real
// exit code and an empty Err. display names the check in the
// skip wording ("the Go check was skipped, not passed").
//
// The required flag is Lane 5 item 5 (Critic 7, 2026-12-07):
// an optional check's skip keeps Passed=true, as it always
// has, but a REQUIRED check's skip records Passed=false, so
// the pack verdict counts an absent required tool as
// not-pass instead of green. The skip wording for a required
// check says so, so the panel and the run page can name why
// the pack is not green.
func runCheckedStep(ctx context.Context, cloneDir string, env []string, name string, argv []string, display string, timeout time.Duration, required bool) StepResult {
	command := strings.Join(argv, " ")
	tool := argv[0]

	if deadline, ok := ctx.Deadline(); ok {
		if remaining := time.Until(deadline); remaining < timeout {
			timeout = remaining
			if timeout <= 0 {
				timeout = time.Nanosecond
			}
		}
	}

	if _, ok := scrubbedLookPath(env, tool); !ok {
		sum := sha256.Sum256(nil)
		errText := fmt.Sprintf("%s is not installed in the runner environment; the %s check was skipped, not passed", tool, display)
		if required {
			errText = fmt.Sprintf("%s is not installed in the runner environment; the %s check was skipped, not passed, and the check is required, so the skip counts against the pack", tool, display)
		}
		return StepResult{
			Name:         name,
			Command:      command,
			ExitCode:     -1,
			Passed:       !required,
			Status:       StepSkipped,
			OutputSHA256: hex.EncodeToString(sum[:]),
			Err:          errText,
		}
	}

	res := runStep(ctx, name, timeout, cloneDir, env, argv...)
	if res.Err == "" {
		return res
	}
	if strings.HasPrefix(res.Err, "could not run") {
		// The tool resolved a moment ago but the child could
		// not start: that is an environment gap, not a finding
		// against the repo. Degrade to a recorded skip and keep
		// the original reason. A required check's skip counts
		// as not passed (item 5).
		res.Passed = !required
		res.Status = StepSkipped
		res.ExitCode = -1
		return res
	}
	if strings.HasPrefix(res.Err, "timeout after") {
		original := res.Err
		res.Passed = !required
		res.Status = StepSkipped
		res.ExitCode = -1
		res.Err = fmt.Sprintf("the %s check did not finish inside %s and was skipped, not passed: %s", display, timeout, original)
		if required {
			res.Err = fmt.Sprintf("the %s check did not finish inside %s and was skipped, not passed, and the check is required, so the skip counts against the pack: %s", display, timeout, original)
		}
		return res
	}
	return res
}

// scrubbedLookPath finds name the way a child running with env
// would: it reads the PATH entry out of env and searches only
// those directories for an executable file. exec.LookPath
// cannot answer this question, because it consults the server
// process PATH, which the scrubbed children never see.
func scrubbedLookPath(env []string, name string) (string, bool) {
	pathValue := ""
	for _, entry := range env {
		if strings.HasPrefix(entry, "PATH=") {
			pathValue = strings.TrimPrefix(entry, "PATH=")
			break
		}
	}
	if pathValue == "" {
		return "", false
	}
	if strings.Contains(name, "/") {
		if isExecutableFile(name) {
			return name, true
		}
		return "", false
	}
	for _, dir := range filepath.SplitList(pathValue) {
		if dir == "" {
			continue
		}
		candidate := filepath.Join(dir, name)
		if isExecutableFile(candidate) {
			return candidate, true
		}
	}
	return "", false
}

// isExecutableFile reports whether path is a regular file with
// at least one execute bit set.
func isExecutableFile(path string) bool {
	info, err := os.Stat(path)
	if err != nil || info.IsDir() {
		return false
	}
	return info.Mode().Perm()&0o111 != 0
}
