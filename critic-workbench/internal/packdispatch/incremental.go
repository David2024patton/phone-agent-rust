package packdispatch

import (
	"context"
	"errors"
	"fmt"
	"os/exec"
	"strings"

	"criticworkbench/internal/packbuild"
)

// Incremental checking (Wave 2 Lane K, 2026-12-09): the
// dispatch step that keeps per-repo state (internal/repostate)
// and lets a later whole-repo run pack only what changed
// since the last closed run.
//
// The decision words stamped on the Result (and from there
// on the run's pack record):
const (
	// IncrementalFirst: no closed run exists for the repo
	// yet; the run packs exactly as the pre-lane dispatch
	// chose, and its prepare seeded the baseline facts,
	// the inventory, and the brief.
	IncrementalFirst = "first"
	// IncrementalDiff: the watermark is an ancestor of the
	// new head; the run packs in DIFF mode past the
	// watermark.
	IncrementalDiff = "incremental"
	// IncrementalEmptyDiff: the head equals the watermark;
	// the run still proceeds, packs DIFF against the
	// watermark, and the change set is empty, stated
	// plainly on the record.
	IncrementalEmptyDiff = "empty_diff"
	// IncrementalFallbackFull: the watermark is no longer
	// reachable in the fresh checkout (history rewritten);
	// the run packs in full and the record names the
	// fallback and why.
	IncrementalFallbackFull = "fallback_full"
	// IncrementalOptOut: the incremental switch is off at
	// one of its layers; dispatch is exactly the pre-lane
	// behavior and the record says the run ran full by
	// opt-out, naming the layer.
	IncrementalOptOut = "opt_out"
	// IncrementalNotApplicable: the run's shape is outside
	// incremental checking (a diff run, a folder-scoped
	// run, or a source with no repo identity); the run
	// packed exactly as the pre-lane dispatch chose.
	IncrementalNotApplicable = "not_applicable"
)

// FileFact is one inventoried file: a path and the git
// blob id the checkout's tree carries for it. The state
// seam's owner (internal/repostate) stores the same shape
// under its own record type; the seam converts at its
// boundary so neither module imports the other's records.
type FileFact struct {
	Path string
	Blob string
}

// RepoSnapshot is the state seam's read answer: the repo's
// baseline and watermark commits and its current brief.
type RepoSnapshot struct {
	BaselineCommit  string
	WatermarkCommit string
	BriefText       string
	BriefVersion    int
}

// Capture is one prepare-time capture for the state seam:
// the decision the dispatch made and the facts the run's
// close will need, recorded before the build so a close can
// never advance a watermark from facts re-derived later.
type Capture struct {
	RepoKey     string
	RunID       string
	HeadCommit  string
	Decision    string
	BaseCommit  string // the watermark diffed from, on the diffing decisions
	CheckoutDir string // the prepared checkout (the brief seed reads it)
	Inventory   []FileFact
}

// BriefUse is the brief the run's panel reads first: its
// text and the version the run record names.
type BriefUse struct {
	Text    string
	Version int
}

// RepoState is the per-repo state seam (internal/repostate's
// Service satisfies it). A nil RepoState disables
// incremental planning entirely: Prepare behaves exactly as
// before the lane and stamps nothing.
type RepoState interface {
	Lookup(ctx context.Context, repoKey string) (RepoSnapshot, bool, error)
	Capture(ctx context.Context, cap Capture) (BriefUse, error)
}

// History is the git history seam over a prepared checkout:
// the three reads the incremental decision needs. The
// production implementation is GitHistory; tests fake it.
type History interface {
	HeadCommit(ctx context.Context, dir string) (string, error)
	IsAncestor(ctx context.Context, dir, ancestor, descendant string) (bool, error)
	Inventory(ctx context.Context, dir string) ([]FileFact, error)
}

// GitHistory is the production History over the git CLI.
type GitHistory struct{}

// git runs one git command in dir and returns its stdout.
// A non-zero exit is an error carrying the exit code, so
// IsAncestor can tell "not an ancestor" (exit 1) from a
// broken read.
func git(ctx context.Context, dir string, args ...string) (string, error) {
	cmd := exec.CommandContext(ctx, "git", append([]string{"-C", dir}, args...)...)
	out, err := cmd.Output()
	if err != nil {
		return "", fmt.Errorf("packdispatch: git %s: %w", strings.Join(args, " "), err)
	}
	return string(out), nil
}

// HeadCommit reads the checkout's HEAD commit.
func (GitHistory) HeadCommit(ctx context.Context, dir string) (string, error) {
	out, err := git(ctx, dir, "rev-parse", "HEAD")
	if err != nil {
		return "", err
	}
	return strings.TrimSpace(out), nil
}

// IsAncestor reports whether ancestor is reachable from
// descendant (an ancestor of it, or the same commit).
func (GitHistory) IsAncestor(ctx context.Context, dir, ancestor, descendant string) (bool, error) {
	cmd := exec.CommandContext(ctx, "git", "-C", dir, "merge-base", "--is-ancestor", ancestor, descendant)
	err := cmd.Run()
	if err == nil {
		return true, nil
	}
	var exitErr *exec.ExitError
	if errors.As(err, &exitErr) && exitErr.ExitCode() == 1 {
		return false, nil
	}
	return false, fmt.Errorf("packdispatch: git merge-base --is-ancestor %s %s: %w", ancestor, descendant, err)
}

// Inventory lists the checkout's tracked files at HEAD with
// their blob ids: the cheap fingerprint the pack truth
// already computes (the tree's own object ids).
func (GitHistory) Inventory(ctx context.Context, dir string) ([]FileFact, error) {
	out, err := git(ctx, dir, "ls-tree", "-r", "-z", "HEAD")
	if err != nil {
		return nil, err
	}
	var facts []FileFact
	for _, entry := range strings.Split(out, "\x00") {
		if entry == "" {
			continue
		}
		meta, path, found := strings.Cut(entry, "\t")
		if !found {
			continue
		}
		fields := strings.Fields(meta)
		blob := ""
		if len(fields) == 3 {
			blob = fields[2]
		}
		facts = append(facts, FileFact{Path: path, Blob: blob})
	}
	return facts, nil
}

// incrementalPlan is the planning step's settled outcome:
// the decision stamped on the Result, the pack shape
// override when the decision changes it, and the brief the
// panel reads first.
type incrementalPlan struct {
	kind         string
	base         string
	note         string
	mode         packbuild.Mode
	baseRef      string
	paths        []string
	allowEmpty   bool
	briefText    string
	briefVersion int
}

// observeIncremental forwards one incremental event to the
// metrics seam when wired.
func (p *Pipeline) observeIncremental(kind string) {
	if p.deps.ObserveIncremental != nil {
		p.deps.ObserveIncremental(kind)
	}
}

// planIncremental makes the incremental decision for one
// fresh whole-repo-shaped evaluation, after the checkout
// exists and before the build. It returns a *Refusal when
// the run must settle without dispatching: a state seam
// read or capture failure, or a checkout history read
// failure. It never guesses: a watermark it cannot verify
// refuses or falls back in the open, never diffs silently.
func (p *Pipeline) planIncremental(ctx context.Context, in Input, dir string) (incrementalPlan, *Refusal) {
	plan := incrementalPlan{}

	// 1. The shape scope, first: incremental checking
	// covers whole-repo runs. Diff runs and folder-scoped
	// runs pack exactly as before and never touch repo
	// state, and a source with no repo identity cannot
	// engage it. The scope is settled before the posture
	// is read, so shapes outside the feature's scope are
	// stamped for what they are regardless of the switch:
	// an opted-out switch never mislabels a diff run as a
	// full pack, and a corrupt stored posture never
	// refuses a run the feature does not cover.
	if in.IsDiff || in.SourcePath != "" {
		plan.kind = IncrementalNotApplicable
		if in.IsDiff {
			plan.note = "the run is a pull request diff run; incremental checking covers whole-repo runs, and this run packed its own diff"
		} else {
			plan.note = "the run is folder-scoped; incremental checking covers whole-repo runs, and this run packed its folder slice"
		}
		p.observeIncremental(plan.kind)
		return plan, nil
	}
	if in.RepoKey == "" {
		plan.kind = IncrementalNotApplicable
		plan.note = "the run's source names no repo identity; incremental checking did not engage and the run packed in full"
		p.observeIncremental(plan.kind)
		return plan, nil
	}

	// 2. The posture, for the whole-repo runs the feature
	// covers. A checked read, exactly like the pipeline
	// switch: corruption or a store failure refuses
	// rather than guessing. Opting out returns dispatch
	// to the pre-lane behavior exactly, and the record
	// says so.
	if p.deps.IncrementalSwitcher != nil {
		enabled, layer, err := p.deps.IncrementalSwitcher.Posture(ctx, p.deps.IncrementalConfigEnabled)
		if err != nil {
			return plan, refuse(RefusalRepoStateFailed, fmt.Errorf("reading the incremental checking posture: %w", err))
		}
		if !enabled {
			plan.kind = IncrementalOptOut
			plan.note = incrementalOptOutNote(layer)
			p.observeIncremental(plan.kind)
			return plan, nil
		}
	} else if !p.deps.IncrementalConfigEnabled {
		plan.kind = IncrementalOptOut
		plan.note = incrementalOptOutNote("config")
		p.observeIncremental(plan.kind)
		return plan, nil
	}
	if p.deps.History == nil {
		return plan, refuse(RefusalRepoStateFailed, fmt.Errorf("no git history seam is wired for incremental checking"))
	}

	// 3. The state read and the checkout head.
	snap, found, err := p.deps.RepoState.Lookup(ctx, in.RepoKey)
	if err != nil {
		return plan, refuse(RefusalRepoStateFailed, fmt.Errorf("reading the repo state for %s: %w", in.RepoKey, err))
	}
	head, err := p.deps.History.HeadCommit(ctx, dir)
	if err != nil {
		return plan, refuse(RefusalCheckoutFailed, fmt.Errorf("reading the checkout head for %s: %w", in.RepoKey, err))
	}

	// 4. The first run (no record, or a record whose first
	// run never closed, so no watermark landed): today's
	// mode choice stands, and the capture seeds the
	// baseline facts and the brief.
	if !found || snap.WatermarkCommit == "" {
		inv, err := p.deps.History.Inventory(ctx, dir)
		if err != nil {
			return plan, refuse(RefusalCheckoutFailed, fmt.Errorf("reading the checkout inventory for %s: %w", in.RepoKey, err))
		}
		use, err := p.deps.RepoState.Capture(ctx, Capture{
			RepoKey: in.RepoKey, RunID: in.RunID, HeadCommit: head,
			Decision: IncrementalFirst, CheckoutDir: dir, Inventory: inv,
		})
		if err != nil {
			return plan, refuse(RefusalRepoStateFailed, fmt.Errorf("recording the first-run capture for %s: %w", in.RepoKey, err))
		}
		plan.kind = IncrementalFirst
		plan.note = "first run on this repo: the baseline, the inventory, and the brief were seeded at prepare; the baseline and the watermark land when the run closes"
		plan.briefText, plan.briefVersion = use.Text, use.Version
		p.observeIncremental(plan.kind)
		return plan, nil
	}

	wm := snap.WatermarkCommit

	// 5. The same head: the run still proceeds (the
	// operator asked for it) and packs the empty diff
	// against the watermark, stated plainly.
	if head == wm {
		use, err := p.deps.RepoState.Capture(ctx, Capture{
			RepoKey: in.RepoKey, RunID: in.RunID, HeadCommit: head,
			Decision: IncrementalEmptyDiff, BaseCommit: wm,
		})
		if err != nil {
			return plan, refuse(RefusalRepoStateFailed, fmt.Errorf("recording the same-head capture for %s: %w", in.RepoKey, err))
		}
		plan.kind = IncrementalEmptyDiff
		plan.base = wm
		plan.mode, plan.baseRef, plan.allowEmpty = packbuild.ModeDiff, wm, true
		plan.note = fmt.Sprintf("the checkout head %s is the watermark (the last closed run's head): nothing changed since that run, so the change set is empty and the pack carries the instructions and the rubric", wm)
		plan.briefText, plan.briefVersion = use.Text, use.Version
		p.observeIncremental(plan.kind)
		return plan, nil
	}

	// 6. The watermark's reachability decides diff or
	// fallback. An unreachable watermark (history
	// rewritten) falls back to a full pack in the open;
	// the baseline re-bases at close.
	ancestor, err := p.deps.History.IsAncestor(ctx, dir, wm, head)
	if err != nil {
		return plan, refuse(RefusalCheckoutFailed, fmt.Errorf("checking the watermark %s against the checkout head for %s: %w", wm, in.RepoKey, err))
	}
	if ancestor {
		use, err := p.deps.RepoState.Capture(ctx, Capture{
			RepoKey: in.RepoKey, RunID: in.RunID, HeadCommit: head,
			Decision: IncrementalDiff, BaseCommit: wm,
		})
		if err != nil {
			return plan, refuse(RefusalRepoStateFailed, fmt.Errorf("recording the incremental capture for %s: %w", in.RepoKey, err))
		}
		plan.kind = IncrementalDiff
		plan.base = wm
		plan.mode, plan.baseRef = packbuild.ModeDiff, wm
		plan.note = fmt.Sprintf("incremental: the pack diffs the changes since the watermark %s (the last closed run's head) instead of packing the full repo", wm)
		plan.briefText, plan.briefVersion = use.Text, use.Version
		p.observeIncremental(plan.kind)
		return plan, nil
	}

	inv, err := p.deps.History.Inventory(ctx, dir)
	if err != nil {
		return plan, refuse(RefusalCheckoutFailed, fmt.Errorf("reading the checkout inventory for %s: %w", in.RepoKey, err))
	}
	use, err := p.deps.RepoState.Capture(ctx, Capture{
		RepoKey: in.RepoKey, RunID: in.RunID, HeadCommit: head,
		Decision: IncrementalFallbackFull, CheckoutDir: dir, Inventory: inv,
	})
	if err != nil {
		return plan, refuse(RefusalRepoStateFailed, fmt.Errorf("recording the fallback capture for %s: %w", in.RepoKey, err))
	}
	plan.kind = IncrementalFallbackFull
	plan.base = wm
	plan.note = fmt.Sprintf("the watermark %s is not reachable in this checkout (the repo's history was rewritten), so the run packed in full instead of diffing from a wrong base; the baseline re-bases when the run closes", wm)
	plan.briefText, plan.briefVersion = use.Text, use.Version
	p.observeIncremental(plan.kind)
	return plan, nil
}

// incrementalOptOutNote names the layer that holds
// incremental checking off, for the run record.
func incrementalOptOutNote(layer string) string {
	switch layer {
	case "stored":
		return "incremental checking opted out by the stored incremental_checking setting (named opt-out); the run packed in full"
	case "config":
		return "incremental checking opted out by the deployment config (CRITIC_INCREMENTAL_CHECKING_ENABLED); the run packed in full"
	default:
		return "incremental checking opted out; the run packed in full"
	}
}
