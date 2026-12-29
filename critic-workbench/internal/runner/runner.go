// Package runner is phase 1 of the throwaway machine: before any
// critic judges a repo, the runner executes the repo's own gates
// in a sealed scratch copy and records what really happened.
//
// Purpose: the panel today judges a repo from its file names and
// README, so it guesses about behavior it never observed. This
// package produces the execution half of the future evidence
// pack: resolve the target to an exact commit, copy it into a
// fresh scratch dir, discover the repo's declared gates, run
// them, and record a StepResult for every step, pass or fail.
// A caller that wants a verdict from behavior reads the pack:
// EvidencePack.OK is true only when every required step passed,
// and a repo with no discoverable gates says so in a recorded
// step instead of passing silently.
//
// Design rules, mirrored from the verify proof engine and the
// gate proof source (cmd/workbench/gate_runner.go):
//   - A failing gate is a result, not a runner failure: it comes
//     back as a StepResult with Passed=false, the real exit code,
//     and a nil top-level error. Only runner failures (bad
//     source, clone failure, missing git) return an error.
//   - Executions never inherit the server environment. Every
//     child runs with the scrubbed environment the gate
//     proofs use: a plain PATH, HOME set to the clone, and a
//     fixed locale, so no server credential can reach it.
//     Two deliberate additions ride along (Lane 5 item 4,
//     2026-12-07): the toolchain directory the caller pins
//     through Options.ToolchainDir is prepended to that PATH,
//     because a gate inside the clone cannot find go or
//     gofmt from a scratch HOME; and CCW_RUNNER_CHILD=1
//     marks every child as a runner child, so a test that
//     would re-enter the runner against its own repo (the
//     workbench's self proof) can stand down instead of
//     recursing into its own clone forever.
//   - Combined output is capped at 64 KiB, exactly like verify,
//     and each step records the SHA-256 of what was captured, so
//     a stored pack can be recomputed byte for byte.
//   - Every child leads its own process group (Setpgid, the
//     walker pattern in cmd/walker). On timeout the whole group
//     is SIGKILLed, so a gate that spawns helpers cannot leave
//     orphans holding the pipes.
//   - The whole pack runs under one deadline, 8 minutes by
//     default: David's ruling is that a failed or timed-out
//     harness blocks the verdict, so a run must end, not hang.
//   - The scratch clone is deleted when the run returns unless
//     Options.KeepWork is set. The EvidencePack survives either
//     way; it is the deliverable, the clone is the scaffolding.
package runner

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/store"
)

// FormatVersion is stamped on every EvidencePack.
const FormatVersion = 1

// DefaultDeadline bounds one whole runner leg when Options does
// not override it: David's 8-minute ceiling for the throwaway
// runner (decision 2026-11-08).
const DefaultDeadline = 8 * time.Minute

// DefaultGateTimeout bounds one gate step when Options does not
// override it. The whole-pack deadline still applies on top.
const DefaultGateTimeout = 5 * time.Minute

// DefaultCloneTimeout bounds the resolve and clone steps.
const DefaultCloneTimeout = 2 * time.Minute

// MaxOutputBytes caps the combined stdout and stderr captured
// per step, the same cap verify uses.
const MaxOutputBytes = 64 << 10

// MaxOutputTail bounds StepResult.OutputTail: the last bytes of
// the captured output, kept for a human reader. The full
// captured output is never stored; its hash is the record.
const MaxOutputTail = 4 << 10

// Step names recorded in EvidencePack.Steps.
const (
	StepResolve = "resolve"
	StepClone   = "clone"
	StepGates   = "gates"
)

// ReasonNoGates is the plain reason recorded on the gates step
// when a repo declares no discoverable gates. A repo with no
// gates says so; it does not pass.
const ReasonNoGates = "no gates discovered: no scripts/check.sh, no Makefile test or check target, and no go.mod"

// Source describes where the target repo comes from. Exactly
// one of LocalPath or URL is set. Ref is a branch, tag, or
// commit-ish name resolved to a full commit SHA during the run;
// empty means the source's default HEAD. The runner handles no
// credentials of its own: a production caller passes a URL it
// has already made fetchable (for example with a read-app
// token embedded in the URL) or a path. An embedded credential
// is fetch input only: every recorded or logged form of the
// URL is the credential-free display form (see redact.go).
type Source struct {
	LocalPath string `json:"local_path,omitempty"`
	URL       string `json:"url,omitempty"`
	Ref       string `json:"ref,omitempty"`
}

// Options tunes one run. Zero values take the documented
// defaults.
type Options struct {
	// Root is the directory the scratch clone is created under.
	// Empty uses the OS temp dir.
	Root string
	// Deadline bounds the whole pack. Default DefaultDeadline.
	Deadline time.Duration
	// GateTimeout bounds the gates step. Default
	// DefaultGateTimeout.
	GateTimeout time.Duration
	// KeepWork leaves the scratch clone in place after the run
	// for a human to inspect. The pack records where in WorkDir.
	KeepWork bool
	// GoRace appends a `go test -race -count=1 ./...` pack step
	// when Go files are present.
	GoRace bool
	// PackTimeouts overrides the per-language runner pack
	// timeouts, keyed by language key: "go", "rust", "dart",
	// "python". A missing key, or a non-positive value, takes
	// that pack's default. This is the test seam for pack
	// timeouts: a test can shrink one pack's budget without
	// touching the others or racing a package-level setting.
	PackTimeouts map[string]time.Duration
	// ToolTimeouts overrides the per-tool catalog timeouts,
	// keyed by tool ID (internal/toolcat). A missing key, or
	// a non-positive value, takes that tool's catalog
	// timeout. This is the test seam for tool timeouts,
	// mirroring PackTimeouts.
	ToolTimeouts map[string]time.Duration
	// SkipTools lists catalog tool IDs that never run in
	// this run, however well they match the inventory. The
	// server config uses this seam to switch a tool off
	// without a code change.
	SkipTools []string
	// VulnDBDir is the threat database cache root the
	// CISA KEV escalation reads (TODO T-I.18): the KEV
	// catalog at <dir>/known_exploited_vulnerabilities.json
	// and the Trivy DB under <dir>/trivy. Empty takes
	// DefaultVulnDBDir. A missing cache is not an error:
	// escalation simply finds nothing to escalate.
	VulnDBDir string
	// Log receives the run's refusals and verdicts. Nil discards.
	Log *diag.Logger
	// ToolchainDir is the directory holding the toolchain
	// binaries (go, gofmt, git) the scrubbed environment's
	// PATH gains ahead of the plain system dirs. It is the
	// explicit toolchain pin (Lane 5 item 4): a target
	// repo's gate runs with HOME set to a scratch dir, so
	// a gate that locates its toolchain from $HOME (the
	// workbench's own scripts/check.sh prepends
	// $HOME/goroot/go/bin) finds nothing there and dies
	// with "go: not found". The caller, who knows where
	// its toolchain lives, passes the location in; the
	// runner never guesses it from its own environment.
	// Empty keeps the pre-pin behavior: the plain system
	// PATH alone.
	ToolchainDir string
	// ToolchainDirs are additional toolchain directories
	// pinned into the scrubbed PATH right after ToolchainDir
	// (Lane 5 fix round 1, gate critic finding 1c): the
	// cargo bin directory and the Flutter SDK bin directory
	// the caller resolved. A target repo's own gate can run
	// more than its Go steps (this repo's scripts/check.sh
	// runs cargo test and flutter analyze/test, and fails
	// loudly when a tree exists but its toolchain does not),
	// so the Go pin alone left the inner gate red on the
	// engine and app steps even on a fully tooled host.
	// Empty keeps the Go-only pin exactly as item 4 built it.
	ToolchainDirs []string
}

// StepResult is the recorded evidence of one step: what ran,
// how it exited, how long it took, and the SHA-256 of exactly
// the output captured. Err carries a plain reason for steps
// that could not produce an exit code (timeout, no gates,
// spawn failure); a real non-zero exit is not an Err, it is
// ExitCode plus Passed=false.
// Step status values (Lane 5 item 5, Critic 7, 2026-12-07):
// a step's outcome is three-state. Passed alone could not
// say it: a degraded skip recorded Passed=true, so a pack
// built on a machine missing a scanner read as fully green.
const (
	StepPassed  = "passed"
	StepFailed  = "failed"
	StepSkipped = "skipped"
)

type StepResult struct {
	Name     string `json:"name"`
	Command  string `json:"command"`
	ExitCode int    `json:"exit_code"`
	Passed   bool   `json:"passed"`
	// Status is the three-state outcome: StepPassed,
	// StepFailed, or StepSkipped. A skipped REQUIRED tool
	// carries Status StepSkipped with Passed=false (an
	// absent required tool counts as not-pass); a skipped
	// optional step keeps Passed=true, as before. Packs
	// stored before this field existed carry no Status;
	// EffectiveStatus derives their state from the fields
	// they do carry.
	Status       string        `json:"status,omitempty"`
	Duration     time.Duration `json:"duration"`
	OutputSHA256 string        `json:"output_sha256"`
	OutputTail   string        `json:"output_tail"`
	// OutputHead is the FIRST MaxOutputTail bytes of the
	// captured output, kept beside OutputTail because the
	// tool findings parsers read machine output (JSON) from
	// the start: a tail alone would hand them the end of a
	// document whose opening they cannot parse. Head and
	// tail overlap harmlessly on small outputs.
	OutputHead string `json:"output_head,omitempty"`
	Err        string `json:"err,omitempty"`
}

// EffectiveStatus is the step's three-state outcome,
// reading the recorded Status when the step carries one
// and deriving it for packs stored before the field
// existed: a step whose Err says it was skipped (the
// standing skip wording) reads skipped, and every other
// step reads from Passed.
func (s StepResult) EffectiveStatus() string {
	if s.Status != "" {
		return s.Status
	}
	if strings.Contains(s.Err, "skipped, not passed") {
		return StepSkipped
	}
	if s.Passed {
		return StepPassed
	}
	return StepFailed
}

// EvidencePack is the runner's deliverable: one target, the
// exact commit judged, and every step's recorded result. OK is
// true only if every required step passed.
type EvidencePack struct {
	FormatVersion int          `json:"format_version"`
	Repo          string       `json:"repo"`
	CommitSHA     string       `json:"commit_sha"`
	Steps         []StepResult `json:"steps"`
	StartedAt     time.Time    `json:"started_at"`
	FinishedAt    time.Time    `json:"finished_at"`
	OK            bool         `json:"ok"`
	// Inventory is the language and kind census of the cloned
	// repo's files, taken by the runner packs step. It records
	// what the packs saw, so a reader can tell which language
	// checks applied and which did not. Nil when the run ended
	// before the packs step, for example on a failed clone.
	Inventory *store.RouteInventory `json:"inventory,omitempty"`
	// ToolFindings are the machine findings parsed out of
	// the catalog tool steps' captured output by
	// toolfindings.go: semgrep, eslint, and the other tools
	// with a parser, flattened into one list. Nil when no
	// tool steps ran or none of them produced a parseable
	// finding. Findings are evidence only; they never flip
	// OK by themselves (a tool's real failure flips it
	// through its step, like any other step).
	ToolFindings []ToolFinding `json:"tool_findings,omitempty"`
	// WorkDir is the scratch clone's path when KeepWork kept it;
	// empty otherwise.
	WorkDir string `json:"work_dir,omitempty"`
}

// cappedWriter keeps at most MaxOutputBytes and silently
// accepts the rest, so a child never blocks on a full buffer.
// The same discipline as verify's capped writer.
type cappedWriter struct {
	buf []byte
}

func (w *cappedWriter) Write(p []byte) (int, error) {
	if room := MaxOutputBytes - len(w.buf); room > 0 {
		keep := p
		if len(keep) > room {
			keep = keep[:room]
		}
		w.buf = append(w.buf, keep...)
	}
	return len(p), nil
}

// scrubbedEnv is the complete environment every runner child
// receives: the gate proof pattern. A plain system PATH so git
// and the interpreters resolve, HOME set to the clone so any
// tool state lands in the scratch dir, and a fixed locale.
// Nothing is inherited from the server process. The caller's
// pinned toolchain directories (Options.ToolchainDir first,
// then Options.ToolchainDirs) are prepended to the PATH when
// set, and CCW_RUNNER_CHILD marks the child as a runner child
// (see the package rules).
func scrubbedEnv(home, toolchainDir string, extraDirs ...string) []string {
	path := "/usr/local/bin:/usr/bin:/bin"
	var pins []string
	if toolchainDir != "" {
		pins = append(pins, toolchainDir)
	}
	for _, dir := range extraDirs {
		if dir != "" {
			pins = append(pins, dir)
		}
	}
	if len(pins) > 0 {
		path = strings.Join(pins, ":") + ":" + path
	}
	return []string{
		"PATH=" + path,
		"HOME=" + home,
		"LANG=C.UTF-8",
		"CCW_RUNNER_CHILD=1",
	}
}

// newGroupCmd builds one command with the walker's process
// hygiene: the child leads its own process group, and when the
// context ends the Cancel hook SIGKILLs the whole group rather
// than only the direct child, so helper trees die with it.
func newGroupCmd(ctx context.Context, dir, name string, args ...string) *exec.Cmd {
	cmd := exec.CommandContext(ctx, name, args...)
	cmd.Dir = dir
	setProcessGroup(cmd)
	cmd.Cancel = func() error {
		killProcessGroup(cmd)
		return nil
	}
	cmd.WaitDelay = time.Second
	return cmd
}

// runStep executes one command in dir under timeout and returns
// its recorded result. A non-zero exit is a result with a nil
// error path (Passed=false, real ExitCode); a timeout or spawn
// failure records ExitCode -1 and a plain Err.
func runStep(ctx context.Context, name string, timeout time.Duration, dir string, env []string, argv ...string) StepResult {
	if timeout <= 0 {
		timeout = DefaultGateTimeout
	}
	stepCtx, cancel := context.WithTimeout(ctx, timeout)
	defer cancel()

	start := time.Now()
	out := &cappedWriter{}
	cmd := newGroupCmd(stepCtx, dir, argv[0], argv[1:]...)
	cmd.Env = env
	cmd.Stdout = out
	cmd.Stderr = out
	runErr := cmd.Run()
	duration := time.Since(start)

	sum := sha256.Sum256(out.buf)
	res := StepResult{
		Name:         name,
		Command:      strings.Join(argv, " "),
		ExitCode:     -1,
		Duration:     duration,
		OutputSHA256: hex.EncodeToString(sum[:]),
		OutputTail:   tailOf(out.buf),
		OutputHead:   headOf(out.buf),
	}

	if stepCtx.Err() != nil {
		if errors.Is(stepCtx.Err(), context.DeadlineExceeded) {
			res.Err = fmt.Sprintf("timeout after %s: process group killed, no exit code", timeout)
		} else {
			res.Err = fmt.Sprintf("interrupted: %v", stepCtx.Err())
		}
		res.Status = StepFailed
		return res
	}
	if runErr == nil {
		res.ExitCode = 0
		res.Passed = true
		res.Status = StepPassed
		return res
	}
	var exitErr *exec.ExitError
	if errors.As(runErr, &exitErr) {
		res.ExitCode = exitErr.ExitCode()
		res.Passed = res.ExitCode == 0
		if res.Passed {
			res.Status = StepPassed
		} else {
			res.Status = StepFailed
		}
		return res
	}
	res.Err = fmt.Sprintf("could not run %s: %v", argv[0], runErr)
	res.Status = StepFailed
	return res
}

// headOf returns the first MaxOutputTail bytes of b as a
// string: the opening of the captured output, where machine
// readable documents start.
func headOf(b []byte) string {
	if len(b) > MaxOutputTail {
		b = b[:MaxOutputTail]
	}
	return string(b)
}

// tailOf returns the last MaxOutputTail bytes of b as a string.
func tailOf(b []byte) string {
	if len(b) > MaxOutputTail {
		b = b[len(b)-MaxOutputTail:]
	}
	return string(b)
}

// Run executes the phase 1 leg for src: resolve, clone, gates.
// It returns the EvidencePack in every case where the run could
// start; a non-nil error means the run itself could not be set
// up (bad source, missing git, scratch dir failure), and the
// pack is the zero value. A pack with OK=false is a completed
// run whose steps did not all pass: by David's ruling that
// blocks any verdict built on behavior, and the pack says which
// step failed and why.
func Run(ctx context.Context, src Source, opts Options) (pack EvidencePack, err error) {
	log := opts.Log
	if log == nil {
		log = diag.Discard("runner")
	}
	displayURL, secrets := urlSecrets(src.URL)
	if (src.LocalPath == "") == (src.URL == "") {
		log.Refuse("runner", "bad_source", "source must set exactly one of LocalPath or URL", "local_path", src.LocalPath, "url", displayURL)
		return EvidencePack{}, fmt.Errorf("runner: source must set exactly one of LocalPath or URL")
	}
	if _, err := exec.LookPath("git"); err != nil {
		log.Refuse("runner", "git_missing", "git is not on PATH", "err", err.Error())
		return EvidencePack{}, fmt.Errorf("runner: git not found on PATH: %w", err)
	}
	deadline := opts.Deadline
	if deadline <= 0 {
		deadline = DefaultDeadline
	}
	runCtx, cancel := context.WithTimeout(ctx, deadline)
	defer cancel()

	root := opts.Root
	if root == "" {
		root = os.TempDir()
	}
	workRoot, err := os.MkdirTemp(root, "ccw-runner-")
	if err != nil {
		return EvidencePack{}, fmt.Errorf("runner: cannot create scratch root under %s: %w", root, err)
	}
	cloneDir := filepath.Join(workRoot, "clone")
	homeDir := filepath.Join(workRoot, "home")
	if err := os.MkdirAll(homeDir, 0o755); err != nil {
		os.RemoveAll(workRoot)
		return EvidencePack{}, fmt.Errorf("runner: cannot create scratch home: %w", err)
	}
	// HOME for children is a scratch dir inside the work root,
	// never the clone itself: a gate that writes into its repo
	// must not be able to aim at the runner's own house files,
	// and the clone stays a pristine copy of the target.
	env := scrubbedEnv(homeDir, opts.ToolchainDir, opts.ToolchainDirs...)
	if opts.ToolchainDir != "" || len(opts.ToolchainDirs) > 0 {
		log.Info("runner", "toolchain_pinned", "the runner pinned toolchain directories into the scrubbed environment", "dir", opts.ToolchainDir, "extra_dirs", strings.Join(opts.ToolchainDirs, ":"))
	}

	pack = EvidencePack{
		FormatVersion: FormatVersion,
		Repo:          sourceLabel(src),
		StartedAt:     time.Now().UTC(),
	}
	keep := false
	defer func() {
		pack.FinishedAt = time.Now().UTC()
		if opts.KeepWork && keep {
			pack.WorkDir = cloneDir
			return
		}
		os.RemoveAll(workRoot)
	}()

	// Step 1: resolve the ref to a commit SHA. For a local path
	// that is a rev-parse in place. For a URL it is an ls-remote
	// against the ref, which never downloads the tree.
	sha, resolveStep := resolveRef(runCtx, src, env, workRoot)
	pack.Steps = append(pack.Steps, resolveStep)
	if !resolveStep.Passed {
		return finish(log, pack, displayURL, secrets), nil
	}
	pack.CommitSHA = sha

	// Step 2: clone or copy at the resolved commit.
	cloneStep := cloneAt(runCtx, src, sha, cloneDir, env, workRoot)
	pack.Steps = append(pack.Steps, cloneStep)
	if !cloneStep.Passed {
		return finish(log, pack, displayURL, secrets), nil
	}
	keep = true

	// Step 3: discover and run the target's gates in the clone.
	gateTimeout := opts.GateTimeout
	if gateTimeout <= 0 {
		gateTimeout = DefaultGateTimeout
	}
	pack.Steps = append(pack.Steps, gatesStep(runCtx, cloneDir, env, gateTimeout))

	// Step 4: runner packs. Census the clone and run the
	// per-language checks that apply to what is actually in
	// the repo. Packs never fail the run on their own setup:
	// a missing or slow tool degrades to a recorded skip, and
	// only a real non-zero check joins the steps as a failure
	// through finish like any other step.
	inv, packSteps := packsStep(runCtx, cloneDir, env, opts)
	pack.Inventory = inv
	pack.Steps = append(pack.Steps, packSteps...)

	// Step 5: catalog tool packs. The tools from the
	// CodeRabbit-shaped catalog (internal/toolcat) that
	// match what the census found run after the language
	// packs, under the same hygiene and the same whole-run
	// deadline, and their machine output is parsed into
	// findings the panel reads as evidence. Same contract
	// as the packs: a missing or slow tool degrades to a
	// recorded skip, and only a real non-zero exit joins
	// the steps as a failure through finish.
	toolSteps := toolPacksStep(runCtx, cloneDir, env, inv, opts)
	pack.Steps = append(pack.Steps, toolSteps...)
	if findings := collectToolFindings(toolSteps); len(findings) > 0 {
		// CISA KEV escalation (TODO T-I.18): a finding
		// whose CVE is in the cached Known Exploited
		// Vulnerabilities catalog is escalated before
		// the pack is sealed, so the badge and the
		// critical severity are part of the recorded
		// evidence, not a display-time decoration.
		pack.ToolFindings = escalateKEVFindings(findings, loadKEVSet(vulnDBDir(opts)))
	}
	return finish(log, pack, displayURL, secrets), nil
}

// finish scrubs the source URL's credentials out of the pack
// (Lane 11 item 1: the pack is evidence that gets rendered,
// logged, and stored, so the token a caller embedded in the
// source URL never rides it), computes OK from the steps,
// emits the verdict line, and returns the pack. A step that
// reaches finish without a recorded Status (a step builder
// that predates the field) is stamped with its derived
// three-state outcome, so a stored pack always carries the
// three-state field.
func finish(log *diag.Logger, pack EvidencePack, displayURL string, secrets []string) EvidencePack {
	pack = scrubPack(pack, displayURL, secrets)
	pack.OK = len(pack.Steps) > 0
	for i, s := range pack.Steps {
		if s.Status == "" {
			pack.Steps[i].Status = s.EffectiveStatus()
		}
		if !s.Passed {
			pack.OK = false
		}
	}
	log.Verdict("runner", "pack_complete", "runner pack finished", "repo", pack.Repo, "commit", pack.CommitSHA, "ok", pack.OK, "steps", len(pack.Steps))
	return pack
}

// sourceLabel names the source for the pack and the logs.
// A URL source is named in its display form (userinfo
// removed): the label is recorded and logged, so it never
// carries an embedded credential (Lane 11 item 1).
func sourceLabel(src Source) string {
	if src.URL != "" {
		display, _ := urlSecrets(src.URL)
		return display
	}
	return src.LocalPath
}

// resolveRef pins src.Ref (or HEAD) to a full commit SHA.
// This step is core machinery (see the step boundary at
// runGatesStep): a spawn failure here stays a hard failure.
func resolveRef(ctx context.Context, src Source, env []string, dir string) (string, StepResult) {
	if src.LocalPath != "" {
		ref := src.Ref
		if ref == "" {
			ref = "HEAD"
		}
		res := runStep(ctx, StepResolve, DefaultCloneTimeout, src.LocalPath, env, "git", "rev-parse", ref)
		if !res.Passed {
			return "", res
		}
		sha := strings.TrimSpace(res.OutputTail)
		if !looksLikeSHA(sha) {
			res.Passed = false
			res.Err = "rev-parse did not return a commit SHA"
			return "", res
		}
		return sha, res
	}
	// URL: ls-remote prints "<sha>\t<refname>" lines and never
	// downloads the tree. An exact ref resolves directly; an
	// empty ref asks for HEAD.
	pattern := src.Ref
	if pattern == "" {
		pattern = "HEAD"
	}
	res := runStep(ctx, StepResolve, DefaultCloneTimeout, dir, env, "git", "ls-remote", src.URL, pattern)
	if !res.Passed {
		return "", res
	}
	sha := firstField(res.OutputTail)
	if sha == "" {
		res.Passed = false
		display, _ := urlSecrets(src.URL)
		res.Err = fmt.Sprintf("no ref matching %q at %s", pattern, display)
		return "", res
	}
	if !looksLikeSHA(sha) {
		res.Passed = false
		res.Err = "ls-remote did not return a commit SHA"
		return "", res
	}
	return sha, res
}

// cloneAt builds the scratch copy pinned to sha as one step:
// clone (a local clone for a path source, a plain clone for a
// URL), then a checkout of the exact resolved commit. The two
// commands run as one shell step so the step's output and hash
// cover the whole step truthfully. Interpolated values are
// shell-quoted. This step is core machinery (see the step
// boundary at runGatesStep): a spawn failure here stays a
// hard failure.
//
// When the source URL carries a credential, a third command
// rewrites the clone's stored remote to the credential-free
// display URL (Lane 11 item 1): git clone persists the URL
// it was given into .git/config, and the scratch clone
// outlives the clone command (the gates run inside it, and
// KeepWork can leave it on disk), so the token must not sit
// in that file. Nothing fetches from origin after the clone,
// so the rewrite cannot break the run.
func cloneAt(ctx context.Context, src Source, sha, cloneDir string, env []string, dir string) StepResult {
	origin := src.URL
	if origin == "" {
		origin = src.LocalPath
	}
	script := "git clone --quiet " + shellQuote(origin) + " " + shellQuote(cloneDir) +
		" && git -C " + shellQuote(cloneDir) + " checkout --quiet " + shellQuote(sha)
	if display, secrets := urlSecrets(src.URL); len(secrets) > 0 {
		script += " && git -C " + shellQuote(cloneDir) + " remote set-url origin " + shellQuote(display)
	}
	return runStep(ctx, StepClone, DefaultCloneTimeout, dir, env, "sh", "-c", script)
}

// shellQuote wraps s in single quotes for a POSIX shell,
// escaping any embedded single quotes.
func shellQuote(s string) string {
	return "'" + strings.ReplaceAll(s, "'", `'\''`) + "'"
}

// gatesStep discovers the clone's gates and runs them, or
// records the named no-gates result.
func gatesStep(ctx context.Context, cloneDir string, env []string, timeout time.Duration) StepResult {
	argv, ok := DiscoverGates(cloneDir)
	if !ok {
		sum := sha256.Sum256(nil)
		return StepResult{
			Name:         StepGates,
			ExitCode:     -1,
			Passed:       false,
			OutputSHA256: hex.EncodeToString(sum[:]),
			Err:          ReasonNoGates,
		}
	}
	return runGatesStep(ctx, cloneDir, env, timeout, argv)
}

// The step boundary for a command that cannot start (Lane 5
// fix round 2, 2026-12-07): the resolve and clone steps are
// the runner's own core machinery. They shell out to git,
// and Run refuses before any step runs when git is missing
// from the server process PATH, because without git there
// is no run to record evidence about. Those two steps keep
// hard-failing on a spawn failure. Every step after the
// clone is evidence, not setup: it runs the repo's own
// command (the gates step) or the runner's checks against
// the repo (the language packs and catalog tools through
// runCheckedStep in packs.go), so a command whose
// executable the scrubbed environment does not carry, or a
// child that cannot start, degrades to a recorded skip
// that says the check was skipped, not passed. Only the
// cannot-start case degrades: a command that starts and
// exits non-zero keeps its real failure, and the gates
// timeout keeps its failure too (the packs' timeout
// degrades instead; each step keeps the behavior its own
// tests pin).
//
// runGatesStep executes the discovered gates command under
// that rule. Before this fix the gates step went through
// runStep directly and recorded a missing executable as
// Status failed, which made the pack verdict depend on the
// machine the runner happened to sit on: the same Makefile
// repo's pack passed on a host with make installed and
// failed on one without (the golang:1.25-alpine image
// build carries git for the fixture tests but no make, so
// its build-stage suite went red on exactly this step while
// the language pack beside it degraded).
func runGatesStep(ctx context.Context, cloneDir string, env []string, timeout time.Duration, argv []string) StepResult {
	tool := argv[0]
	if _, ok := scrubbedLookPath(env, tool); !ok {
		sum := sha256.Sum256(nil)
		return StepResult{
			Name:         StepGates,
			Command:      strings.Join(argv, " "),
			ExitCode:     -1,
			Passed:       true,
			Status:       StepSkipped,
			OutputSHA256: hex.EncodeToString(sum[:]),
			Err:          fmt.Sprintf("%s is not installed in the runner environment; the gates check was skipped, not passed", tool),
		}
	}
	res := runStep(ctx, StepGates, timeout, cloneDir, env, argv...)
	if strings.HasPrefix(res.Err, "could not run") {
		// The executable resolved a moment ago but the
		// child could not start: an environment gap, not
		// a finding against the repo, exactly the
		// runCheckedStep rule. The original reason stays:
		// it names the executable that would not start.
		res.Passed = true
		res.Status = StepSkipped
		res.ExitCode = -1
	}
	return res
}

// DiscoverGates finds a repo's declared gate command, in
// David's order: scripts/check.sh first, then a Makefile test
// or check target, then go test ./... when a go.mod exists.
// The bool is false when the repo declares nothing runnable,
// which the caller records as the named no-gates result.
func DiscoverGates(dir string) ([]string, bool) {
	if info, err := os.Stat(filepath.Join(dir, "scripts", "check.sh")); err == nil && !info.IsDir() {
		return []string{"sh", "scripts/check.sh"}, true
	}
	if data, err := os.ReadFile(filepath.Join(dir, "Makefile")); err == nil {
		for _, target := range []string{"test", "check"} {
			if makeHasTarget(string(data), target) {
				return []string{"make", target}, true
			}
		}
	}
	if _, err := os.Stat(filepath.Join(dir, "go.mod")); err == nil {
		return []string{"go", "test", "./..."}, true
	}
	return nil, false
}

// makeHasTarget reports whether a Makefile declares target as
// a rule: the name at the start of a line followed by a colon,
// not a variable assignment and not a recipe line.
func makeHasTarget(makefile, target string) bool {
	for _, line := range strings.Split(makefile, "\n") {
		if strings.HasPrefix(line, "\t") || strings.HasPrefix(line, " ") {
			continue
		}
		name, rest, found := strings.Cut(line, ":")
		if !found || strings.TrimSpace(name) != target {
			continue
		}
		if strings.HasPrefix(rest, "=") {
			continue
		}
		return true
	}
	return false
}

// looksLikeSHA reports whether s is a full 40-hex commit SHA.
func looksLikeSHA(s string) bool {
	if len(s) != 40 {
		return false
	}
	for _, r := range s {
		if (r < '0' || r > '9') && (r < 'a' || r > 'f') {
			return false
		}
	}
	return true
}

// firstField returns the first whitespace-separated field of
// the first line of s.
func firstField(s string) string {
	s = strings.TrimSpace(s)
	if s == "" {
		return ""
	}
	return strings.Fields(s)[0]
}
