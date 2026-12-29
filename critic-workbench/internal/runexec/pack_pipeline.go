package runexec

// The pack pipeline binding (Lane D, pack-fed program,
// 2026-12-09): the run path's side of internal/packdispatch.
// The pipeline itself (switch, fit, drift, build, calibrate,
// sandbox baseline, slice read) lives in packdispatch; this
// file owns what only the run path can own: the production
// wiring (AttachPackPipeline), the judged checkout (the
// clone and its GitHub auth live with the run core), the
// judge identity derivation from the resolved route, the
// hook inside panel preparation, and the mapping of the
// pipeline's Result onto the run's stored pack record and
// the panel's dispatch sections.

import (
	"context"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"strings"
	"unicode/utf8"

	"criticworkbench/internal/calib"
	"criticworkbench/internal/judgefit"
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/packbuild"
	"criticworkbench/internal/packdispatch"
	"criticworkbench/internal/packroute"
	"criticworkbench/internal/panel"
	"criticworkbench/internal/provider"
	"criticworkbench/internal/repostate"
	"criticworkbench/internal/sandbox"
	"criticworkbench/internal/sandboxdoors"
	"criticworkbench/internal/store"
)

// refusalRecordReadFailed is the pack refusal kind a repo
// run settles with when its own record cannot be read for
// the pipeline (Lane D gate fix, 2026-12-09). The hook
// cannot know the run's shape without the record (resume
// state, prior bundle, pair status, diff shape), and
// guessing a posture would route the run to the legacy
// path unstamped, the one silent shape the pipeline
// forbids everywhere else. The run settles through the
// failure path with this kind named instead.
const refusalRecordReadFailed = "pack_record_read_failed"

// packPipeline is the run path's seam over the pack
// pipeline: *packdispatch.Pipeline satisfies it, and tests
// substitute a fake. A nil seam (a bare engine) means the
// pipeline is not wired and runs behave exactly as before
// this lane.
type packPipeline interface {
	Prepare(ctx context.Context, in packdispatch.Input) (packdispatch.Result, error)
}

// packrouteSwitcher adapts the package-wide packroute
// switch to the pipeline's Switcher seam, reading the
// attached switch at call time. A nil switch (no database
// at boot) reads as the config layer over the default
// posture, which is the switch's own unconfigured contract.
type packrouteSwitcher struct{}

func (packrouteSwitcher) Posture(ctx context.Context, configEnabled bool) (bool, string, error) {
	return packroute.Store().Posture(ctx, configEnabled)
}

// repostateSwitcher adapts the package-wide incremental
// checking switch to the pipeline's Switcher seam, reading
// the attached switch at call time, the packrouteSwitcher
// shape. An unattached switch reads as the config layer
// over the default posture, the switch's own unconfigured
// contract.
type repostateSwitcher struct{}

func (repostateSwitcher) Posture(ctx context.Context, configEnabled bool) (bool, string, error) {
	return repostate.AttachedSwitch().Posture(ctx, configEnabled)
}

// repoStateAdapter adapts the repostate service to the
// pipeline's RepoState seam. The service is built per call
// from the package-wide state store: a store that is not
// configured (no database at boot) answers
// repostate.ErrStoreUnconfigured, which the dispatch names
// as a pack_repo_state_failed refusal; the pack path
// already refuses without a database at the judge shelf,
// earlier in the same Prepare.
type repoStateAdapter struct{ e *Engine }

func (a repoStateAdapter) service() *repostate.Service {
	states := repostate.States()
	if states == nil || !states.Configured() {
		return nil
	}
	return repostate.NewService(states, a.e.cfg, a.e.runs, a.e.log, a.e.observeIncremental)
}

func (a repoStateAdapter) Lookup(ctx context.Context, repoKey string) (packdispatch.RepoSnapshot, bool, error) {
	svc := a.service()
	if svc == nil {
		return packdispatch.RepoSnapshot{}, false, repostate.ErrStoreUnconfigured
	}
	return svc.Lookup(ctx, repoKey)
}

func (a repoStateAdapter) Capture(ctx context.Context, cap packdispatch.Capture) (packdispatch.BriefUse, error) {
	svc := a.service()
	if svc == nil {
		return packdispatch.BriefUse{}, repostate.ErrStoreUnconfigured
	}
	return svc.Capture(ctx, cap)
}

// observeIncremental forwards one incremental event to the
// metrics exporter when one is live.
func (e *Engine) observeIncremental(kind string) {
	if m := e.h().Metrics(); m != nil {
		m.ObserveIncremental(kind)
	}
}

// advanceRepoState is the incremental close hook (Wave 2
// Lane K, 2026-12-09), called from the run landing beside
// Lane H's dataset trigger: the closed run's repo advances
// its watermark and gains its brief entry. It runs
// synchronously and can never fail the landing: the service
// logs its own failures, and a run with no pending capture
// (the legacy path, another shape, an opted-out run) is a
// no-op.
func (e *Engine) advanceRepoState(owner, runID string) {
	svc := repoStateAdapter{e}.service()
	if svc == nil {
		return
	}
	svc.OnRunClosed(context.Background(), owner, runID)
}

// sandboxStageAdapter adapts the boot-wired sandbox stage
// to the pipeline's Stage seam. No stage wired is the
// no-runner deployment: the adapter answers a settled
// unavailable record, so the binding records the outcome
// and the run proceeds.
type sandboxStageAdapter struct{}

func (sandboxStageAdapter) RunCandidate(ctx context.Context, req sandbox.CandidateRequest) (sandbox.GateRunRecord, error) {
	stage := sandboxdoors.Stage()
	if stage == nil {
		return sandbox.GateRunRecord{
			State:             sandbox.StateUnavailable,
			UnavailableReason: "no sandbox stage is wired on this server",
			FormatVersion:     1,
		}, nil
	}
	return stage.RunCandidate(ctx, req)
}

// AttachPackPipeline installs the production pack pipeline:
// the packroute switch, the judgefit shelf, the packbuild
// builder over the configured bundle store, the calib gate
// over the same store, the sandbox stage adapter, and this
// engine as the checkout provider. It is wired by the boot
// shell at both engine construction sites, the
// AttachJudgeProbe discipline: a bare engine carries no
// pipeline and its runs take the legacy path unstamped,
// exactly the pre-lane behavior.
func (e *Engine) AttachPackPipeline() {
	cfg := e.cfg
	bundles := packbuild.NewFileStore(cfg.PackBundleDir)
	observeFit := func(judge, outcome string) {
		if m := e.h().Metrics(); m != nil {
			m.ObserveFit(judge, outcome)
		}
	}
	observeCalib := func(judge, outcome string) {
		if m := e.h().Metrics(); m != nil {
			m.ObserveCalib(judge, outcome)
		}
	}
	observeDispatch := func(path, outcome string) {
		if m := e.h().Metrics(); m != nil {
			m.ObserveDispatch(path, outcome)
		}
	}
	e.packPipe = packdispatch.New(packdispatch.Deps{
		ConfigEnabled: cfg.PackPipelineEnabled,
		Switcher:      packrouteSwitcher{},
		Builder:       packbuild.NewBuilder(cfg, e.log, packbuild.ExecRunner{}, bundles),
		Bundles:       bundles,
		Shelf: judgefit.NewShelf(judgefit.Settings{
			ScriptsDir: cfg.AuditPackScriptsDir,
			Timeout:    cfg.AuditPackFitTimeout(),
		}, e.log, observeFit),
		Gate: calib.NewGate(calib.Settings{
			ScriptsDir: cfg.AuditPackScriptsDir,
			Timeout:    cfg.AuditPackCalibTimeout(),
		}, bundles, e.log, observeCalib),
		Stage:    sandboxStageAdapter{},
		Checkout: e,
		Log:      e.log,
		Observe:  observeDispatch,
		// Incremental checking (Wave 2 Lane K, 2026-12-09):
		// the repostate switch and state service, the git
		// history reader, and the metrics observer.
		IncrementalConfigEnabled: cfg.IncrementalCheckingEnabled,
		IncrementalSwitcher:      repostateSwitcher{},
		RepoState:                repoStateAdapter{e},
		History:                  packdispatch.GitHistory{},
		ObserveIncremental:       e.observeIncremental,
	})
	if e.log != nil {
		e.log.Verdict("runs", "pack_pipeline_attached", "the pack pipeline is wired into run execution; repo runs dispatch from audit packs by default", "enabled_default", cfg.PackPipelineEnabled)
	}
}

// Checkout prepares the judged checkout for one pack build:
// a full clone of the run's GitHub repo into the OS temp
// dir (the fetch area the packbuild door discipline names),
// checked out at the run's ref or diff head. The clone auth
// follows the precheck gate runner's pattern: the GitHub
// App installation token first, then the run user's token,
// both in the x-access-token URL form; a public repo clones
// unauthenticated. For a pull request diff run the PR's
// head and base SHAs resolve through the same API read the
// legacy diff fetch uses, the head is fetched by its pull
// ref, and the returned BaseRef is the base SHA.
func (e *Engine) Checkout(ctx context.Context, req packdispatch.CheckoutRequest) (packdispatch.Checkout, error) {
	owner, repo, ref, ok := ParseGitHubRepoRef(req.Source)
	if !ok {
		return packdispatch.Checkout{}, fmt.Errorf("pack checkout: source %q is not a GitHub repo this workbench can clone", req.Source)
	}
	cloneURL := "https://github.com/" + owner + "/" + repo + ".git"
	if auth := e.AppAuthForRepo(ctx, req.Owner, owner, repo); auth != "" {
		token := strings.TrimPrefix(auth, "Bearer ")
		cloneURL = "https://x-access-token:" + token + "@github.com/" + owner + "/" + repo + ".git"
	} else if token, tok := e.h().GitHubTokenFor(ctx, req.UserID); tok {
		cloneURL = "https://x-access-token:" + token + "@github.com/" + owner + "/" + repo + ".git"
	}

	dir, err := os.MkdirTemp("", "critic-pack-checkout-*")
	if err != nil {
		return packdispatch.Checkout{}, fmt.Errorf("pack checkout: preparing the checkout area: %w", err)
	}
	cleanup := func() { _ = os.RemoveAll(dir) }
	git := func(args ...string) error {
		cmd := exec.CommandContext(ctx, "git", args...)
		cmd.Dir = dir
		cmd.Env = append(os.Environ(), "GIT_TERMINAL_PROMPT=0")
		out, gerr := cmd.CombinedOutput()
		if gerr != nil {
			return fmt.Errorf("git %s: %w: %s", strings.Join(args, " "), gerr, strings.TrimSpace(string(out)))
		}
		return nil
	}
	// Clone into the prepared dir itself (it exists and is
	// empty, which git accepts).
	clone := exec.CommandContext(ctx, "git", "clone", "--quiet", cloneURL, dir)
	clone.Env = append(os.Environ(), "GIT_TERMINAL_PROMPT=0")
	if out, cerr := clone.CombinedOutput(); cerr != nil {
		cleanup()
		return packdispatch.Checkout{}, fmt.Errorf("pack checkout: cloning %s/%s: %w: %s", owner, repo, cerr, strings.TrimSpace(string(out)))
	}

	baseRef := ""
	switch {
	case req.IsDiff && req.DiffPR > 0:
		_, headSHA, baseSHA, perr := e.fetchPullRequestDiff(ctx, req.Owner, req.UserID, owner, repo, req.DiffPR)
		if perr != nil {
			cleanup()
			return packdispatch.Checkout{}, fmt.Errorf("pack checkout: resolving pull request %d: %w", req.DiffPR, perr)
		}
		if ferr := git("fetch", "--quiet", "origin", fmt.Sprintf("pull/%d/head", req.DiffPR)); ferr != nil {
			cleanup()
			return packdispatch.Checkout{}, fmt.Errorf("pack checkout: fetching the pull request head: %w", ferr)
		}
		if cerr := git("checkout", "--quiet", headSHA); cerr != nil {
			cleanup()
			return packdispatch.Checkout{}, fmt.Errorf("pack checkout: checking out the pull request head: %w", cerr)
		}
		if verr := git("rev-parse", "--verify", "--quiet", baseSHA+"^{commit}"); verr != nil {
			// The base commit is not in the clone's history
			// (a PR against a non-default branch): fetch it
			// by SHA, which GitHub serves for reachable
			// commits.
			if ferr := git("fetch", "--quiet", "origin", baseSHA); ferr != nil {
				cleanup()
				return packdispatch.Checkout{}, fmt.Errorf("pack checkout: the pull request base %s is not reachable in the clone: %w", baseSHA, ferr)
			}
		}
		baseRef = baseSHA
	case req.IsDiff:
		if req.DiffHead != "" {
			if cerr := git("checkout", "--quiet", req.DiffHead); cerr != nil {
				cleanup()
				return packdispatch.Checkout{}, fmt.Errorf("pack checkout: checking out the diff head %q: %w", req.DiffHead, cerr)
			}
		}
		baseRef = req.DiffBase
	case ref != "":
		if cerr := git("checkout", "--quiet", ref); cerr != nil {
			cleanup()
			return packdispatch.Checkout{}, fmt.Errorf("pack checkout: checking out the run ref %q: %w", ref, cerr)
		}
	}
	return packdispatch.Checkout{Dir: dir, BaseRef: baseRef, Cleanup: cleanup}, nil
}

// packJudgeSpec derives the judgefit identity inputs from
// the run's resolved route: the local route position or a
// local provider profile is a local judge; everything else
// is an API judge. The model is the route's override, else
// the run record's, else the config resolution, the same
// precedence the panel settings registration uses.
func (e *Engine) packJudgeSpec(x *runExecution, rec store.Run) packdispatch.JudgeSpec {
	kind := judgefit.KindAPI
	if x.route.judgeRoute == judgeroute.Local || x.route.name == provider.Local {
		kind = judgefit.KindLocal
	}
	model := x.route.model
	if model == "" {
		model = rec.Model
	}
	if model == "" {
		model = e.cfg.MiMoModel
	}
	return packdispatch.JudgeSpec{Kind: kind, BaseURL: x.route.endpoint, Model: model}
}

// execPackPipeline is the pack pipeline hook inside panel
// preparation, called after the route resolves and its
// stamps land, before the local panel slot is taken. It
// returns true when the execution ended (a pipeline
// refusal settles the run through the failure path, the
// route refusal's shape; so does a run record the hook
// cannot read, under refusalRecordReadFailed). A run the
// pipeline routes to the legacy path is stamped as such
// and preparation continues untouched.
func (e *Engine) execPackPipeline(x *runExecution) bool {
	if e.packPipe == nil {
		return false
	}
	// A resume execution carrying its material in judges
	// the carried material; the record keeps the pack
	// record the original execution stamped.
	if x.opts.content != "" {
		return false
	}
	stampPack := func(rec *store.PackRecord) {
		if _, serr := e.runs.SetRunPack(x.owner, x.runID, rec); serr != nil {
			e.log.Refuse("runs", "pack_stamp_failed", "the run's pack record was not stored", "owner", x.owner, "run_id", x.runID, "error", serr.Error())
		}
	}
	markStage := func(status, detail string) {
		if _, serr := e.runs.SetRunStage(x.owner, x.runID, store.StageState{ID: store.StagePack, Status: status, Detail: detail}); serr != nil {
			e.log.Refuse("runs", "pack_stage_stamp_failed", "the run's pack stage state was not stored", "owner", x.owner, "run_id", x.runID, "error", serr.Error())
		}
	}
	rec, gerr := e.runs.GetRun(x.owner, x.runID)
	if gerr != nil {
		// The record read is the hook's one load-bearing
		// read: without it the run's shape is unknown, so
		// the run settles through the failure path with
		// the refusal named (refusalRecordReadFailed),
		// exactly as a pipeline refusal settles below. It
		// never proceeds on the legacy path unstamped.
		rerr := &packdispatch.Refusal{Kind: refusalRecordReadFailed, Err: fmt.Errorf("reading the run record for the pack pipeline: %w", gerr)}
		markStage(store.StageFailed, rerr.Kind+": "+rerr.Error())
		e.failRun(x.owner, x.runID, "pack", rerr, x.sourceType, x.source)
		return true
	}
	// Targets that are not single-source repo runs keep
	// the legacy path, labeled on the record: packs are
	// repo-shaped, and pair runs judge two sources, which
	// this lane's pipeline does not pack.
	if x.sourceType != "repo" {
		reason := "target is not a repo; audit packs are repo-shaped, so this run takes the legacy material path"
		stampPack(&store.PackRecord{Path: store.PackPathLegacy, Reason: reason, FormatVersion: 1})
		markStage(store.StageSkipped, reason)
		return false
	}
	if rec.CompanionType != "" {
		reason := "pair run: the pack pipeline judges one repo per run, so pair runs take the legacy material path"
		stampPack(&store.PackRecord{Path: store.PackPathLegacy, Reason: reason, FormatVersion: 1})
		markStage(store.StageSkipped, reason)
		return false
	}
	repoOwner, repoName, _, isGitHub := ParseGitHubRepoRef(x.source)
	if !isGitHub {
		// A repo-typed source that is not a GitHub
		// repository (a bundle URL the legacy fetcher
		// reads directly) has no git checkout to pack.
		// The pipeline binds where a checkout exists;
		// this shape keeps the legacy path, labeled.
		reason := "source is not a GitHub repository; audit packs are built from a git checkout, so this run takes the legacy material path"
		stampPack(&store.PackRecord{Path: store.PackPathLegacy, Reason: reason, FormatVersion: 1})
		markStage(store.StageSkipped, reason)
		return false
	}

	markStage(store.StageRunning, "pack pipeline evaluating")
	priorBundle := ""
	if rec.Pack != nil {
		priorBundle = rec.Pack.BundleID
	}
	in := packdispatch.Input{
		Owner: x.owner, RunID: x.runID, UserID: x.userID,
		Source: x.source, SourcePath: rec.SourcePath,
		// The canonical repo identity keys the incremental
		// state (Wave 2 Lane K): owner/repo, lowercased.
		RepoKey: strings.ToLower(repoOwner + "/" + repoName),
		IsDiff:  rec.IsDiff(), DiffPR: rec.DiffPR,
		DiffBase: rec.DiffBase, DiffHead: rec.DiffHead,
		Resume: x.myAttempt > 1, PriorBundleID: priorBundle,
		Judge: e.packJudgeSpec(x, rec),
	}
	res, err := e.packPipe.Prepare(x.ctx, in)
	if err != nil {
		kind := "pack_pipeline_failed"
		var ref *packdispatch.Refusal
		if errors.As(err, &ref) {
			kind = ref.Kind
		}
		markStage(store.StageFailed, kind+": "+err.Error())
		e.failRun(x.owner, x.runID, "pack", err, x.sourceType, x.source)
		return true
	}
	if res.Path == packdispatch.PathLegacy {
		stampPack(&store.PackRecord{Path: store.PackPathLegacy, Reason: res.LegacyReason, FormatVersion: 1})
		markStage(store.StageSkipped, res.LegacyReason)
		return false
	}
	// The incremental stamp (Wave 2 Lanes K and L): the
	// decision and the brief version the panel read. A
	// resume replay's Result carries neither (its Prepare
	// took the bundle reload path), so the original
	// execution's stamp carries over rather than being
	// wiped by the replay's fresh record.
	incKind, incBase, incNote, briefVersion := res.IncrementalKind, res.IncrementalBase, res.IncrementalNote, res.BriefVersion
	if incKind == "" && rec.Pack != nil {
		incKind, incBase, incNote, briefVersion = rec.Pack.IncrementalKind, rec.Pack.IncrementalBase, rec.Pack.IncrementalNote, rec.Pack.BriefVersion
	}
	stampPack(&store.PackRecord{
		Path: store.PackPathPack, Mode: res.Mode,
		BundleID: res.BundleID, SourceCommit: res.SourceCommit,
		SourceStamp: res.SourceStamp, SliceIDs: res.SliceIDs,
		SliceBudget: res.SliceBudget, JudgeFitID: res.JudgeFitID,
		CalibrationVerdict: res.CalibrationVerdict,
		CalibrationFactor:  res.CalibrationFactor,
		CountingLabel:      res.CountingLabel,
		SandboxGateRunID:   res.SandboxGateRunID,
		SandboxState:       res.SandboxState,
		SandboxOutcome:     res.SandboxOutcome,
		IncrementalKind:    incKind,
		IncrementalBase:    incBase,
		IncrementalNote:    incNote,
		BriefVersion:       briefVersion,
		FormatVersion:      1,
	})
	markStage(store.StageDone, fmt.Sprintf("pack bundle %s, %d slices, sandbox %s", res.BundleID, len(res.SliceTexts), res.SandboxOutcome))
	// The material becomes the slices, in order: the joined
	// texts keep the run-level reads (risk scoring, the gap
	// audit) working, and the pre-cut sections carry the
	// dispatch itself.
	x.material = strings.Join(res.SliceTexts, "\n")
	x.packSections, x.packSectionSlices = buildPackSections(res.SliceTexts, res.SliceIDs, e.panelSectionChars())
	// The living brief leads the dispatch (Lane L): the
	// panel reads the brief first and drills into the pack.
	// Brief sections map to slice 0, so a finding raised
	// from the brief alone ties to no one slice and takes
	// the store's full-set fill, the same treatment the
	// engine precheck section gets.
	if res.BriefText != "" {
		briefSections, briefMap := buildBriefSections(res.BriefText, e.panelSectionChars())
		x.packSections = append(briefSections, x.packSections...)
		x.packSectionSlices = append(briefMap, x.packSectionSlices...)
	}
	x.packSliceIDs = res.SliceIDs
	return false
}

// buildBriefSections turns the brief text into leading
// dispatch sections under the panel's section cap: within
// the cap it is one section labeled as the project brief;
// over the cap the panel's own splitter cuts it, order
// preserved. The mapping is all zeros: the brief is not a
// pack slice.
func buildBriefSections(text string, maxChars int) ([]panel.Section, []int) {
	if maxChars <= 0 {
		maxChars = panel.DefaultMaxSectionChars
	}
	if utf8.RuneCountInString(text) <= maxChars {
		return []panel.Section{{Label: "project brief", Text: text}}, []int{0}
	}
	subs := panel.SplitSections(text, maxChars)
	sections := make([]panel.Section, 0, len(subs))
	mapping := make([]int, 0, len(subs))
	for _, sub := range subs {
		sections = append(sections, panel.Section{Label: sub.Label, Text: sub.Text})
		mapping = append(mapping, 0)
	}
	return sections, mapping
}

// buildPackSections turns slice texts into dispatch
// sections under the panel's section cap: a slice within
// the cap is one section; an over-cap slice is split with
// the panel's own splitter, order preserved. The returned
// mapping is parallel to the sections: the 1-based slice
// index each section came from.
func buildPackSections(texts, ids []string, maxChars int) ([]panel.Section, []int) {
	if maxChars <= 0 {
		maxChars = panel.DefaultMaxSectionChars
	}
	var sections []panel.Section
	var mapping []int
	for i, text := range texts {
		if utf8.RuneCountInString(text) <= maxChars {
			label := ""
			if i < len(ids) {
				label = ids[i]
			}
			sections = append(sections, panel.Section{Label: label, Text: text})
			mapping = append(mapping, i+1)
			continue
		}
		for _, sub := range panel.SplitSections(text, maxChars) {
			sections = append(sections, panel.Section{Label: sub.Label, Text: sub.Text})
			mapping = append(mapping, i+1)
		}
	}
	return sections, mapping
}
