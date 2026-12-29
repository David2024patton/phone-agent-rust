package packdispatch

import (
	"context"
	"errors"
	"fmt"
	"math"

	"criticworkbench/internal/calib"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/judgefit"
	"criticworkbench/internal/packbuild"
	"criticworkbench/internal/packroute"
	"criticworkbench/internal/sandbox"
)

// packdispatch is the pack pipeline's run-start orchestration
// (Lane D, pack-fed program, 2026-12-09): for a repo run with
// the pipeline switch on, it drift-checks the run's judge,
// clones the judged checkout, builds the audit pack, asks the
// calibration gate for its decision, applies the correction
// factor to the slice budget, runs the sandbox stage's
// baseline gates against the checkout, and hands the run path
// the pack's slices in order plus the full provenance set.
//
// The module owns no records: it consumes the sibling modules
// through the narrow seam interfaces below and returns a
// Result; the run path (internal/runexec) maps the Result
// onto the run's stored pack record. A refusal is a Refusal
// with a stable Kind: the run settles with the refusal named
// and never falls back to the legacy path silently. A legacy
// outcome (the switch opted out) is a Result with Path
// legacy and the opting-out layer named, never an error.
//
// Pipeline order: switch, fit lookup, drift check, checkout,
// build, Decide, factor re-check, sandbox baseline, slice
// read. The drift check runs before the build because the
// build's slice budget comes from the fit the drift check
// validates. The pipeline never auto-fits and never
// auto-calibrates at run start: a missing fit and a missing
// calibration verdict are first-class named refusals, and
// operators fit and calibrate through the Lane A and Lane C
// admin doors.

// Module is the diag module name for this package's lines.
const Module = "packdispatch"

// The run paths a Result can carry, mirroring the store's
// pack path labels.
const (
	PathPack   = "pack"
	PathLegacy = "legacy"
)

// The sandbox outcome words, mirroring the store's pack
// sandbox outcome labels: passed, failed, unavailable,
// bypassed.
const (
	OutcomePassed      = "passed"
	OutcomeFailed      = "failed"
	OutcomeUnavailable = "unavailable"
	OutcomeBypassed    = "bypassed"
)

// Refusal kinds: the stable names a refused run settles
// with. Every kind is a run failure with the refusal named
// on the record; none of them routes to the legacy path.
const (
	RefusalSwitchCorrupt      = "pack_switch_corrupt"
	RefusalSwitchReadFailed   = "pack_switch_read_failed"
	RefusalCheckoutFailed     = "pack_checkout_failed"
	RefusalJudgeNotFitted     = "pack_judge_not_fitted"
	RefusalJudgeFitReadFailed = "pack_judge_fit_read_failed"
	RefusalFitIncomplete      = "pack_judge_fit_incomplete"
	RefusalJudgeTooSmall      = "pack_judge_too_small"
	RefusalDriftCheckFailed   = "pack_drift_check_failed"
	RefusalJudgeDrifted       = "pack_judge_drifted"
	RefusalBuildFailed        = "pack_build_failed"
	RefusalUnverified         = "pack_unverified"
	RefusalBundleMissing      = "pack_bundle_missing"
	RefusalNoSlices           = "pack_no_slices"
	RefusalSliceReadFailed    = "pack_slice_read_failed"
	RefusalNotCalibrated      = "pack_not_calibrated"
	RefusalCalibrationSkipped = "pack_calibration_skipped"
	RefusalCalibrationFailed  = "pack_calibration_failed"
	RefusalSliceOverBudget    = "pack_slice_over_budget_after_calibration"
	RefusalRepoStateFailed    = "pack_repo_state_failed"
)

// Refusal is a named pipeline refusal: the run settles with
// Kind in its failure reason and never dispatches.
type Refusal struct {
	Kind string
	Err  error
}

func (r *Refusal) Error() string {
	if r == nil || r.Err == nil {
		return r.Kind
	}
	return r.Kind + ": " + r.Err.Error()
}

// Unwrap exposes the underlying module error for errors.Is
// checks by callers and tests.
func (r *Refusal) Unwrap() error { return r.Err }

func refuse(kind string, err error) *Refusal {
	return &Refusal{Kind: kind, Err: err}
}

// Switcher is the pack pipeline switch seam: the posture
// across the config layer and the stored setting, with the
// opting-out layer named (packroute.LayerConfig,
// packroute.LayerStored, or packroute.LayerNone when on).
// *packroute.Switch satisfies it; a nil Switcher reads as
// the config layer alone.
type Switcher interface {
	Posture(ctx context.Context, configEnabled bool) (enabled bool, offLayer string, err error)
}

// Builder is the packbuild seam: one bundle build.
type Builder interface {
	Build(ctx context.Context, req packbuild.Request) (packbuild.Manifest, error)
}

// Bundles is the bundle store seam: manifest reads and
// bundle file reads.
type Bundles interface {
	Get(id string) (packbuild.Manifest, error)
	ReadFile(id, name string) ([]byte, error)
}

// Shelf is the judgefit seam: fit reads and the drift check.
type Shelf interface {
	Get(ctx context.Context, id string) (judgefit.FitRecord, error)
	DriftCheck(ctx context.Context, id string) (judgefit.FitRecord, error)
}

// Gate is the calib seam: the dispatch decision for a judge
// and a bundle.
type Gate interface {
	Decide(ctx context.Context, judgeID string, manifest packbuild.Manifest) (calib.Decision, error)
}

// Stage is the sandbox seam: one candidate gate run. A nil
// Stage is the no-runner deployment: the binding records the
// outcome unavailable and the run proceeds.
type Stage interface {
	RunCandidate(ctx context.Context, req sandbox.CandidateRequest) (sandbox.GateRunRecord, error)
}

// CheckoutRequest is one judged checkout to prepare: the
// run's source and diff shape. The provider owns the clone
// mechanics and the run's auth (it lives with the run path,
// which owns the GitHub credentials).
type CheckoutRequest struct {
	Owner    string // the workbench owner the run belongs to
	UserID   string // the user the run acts for (token source)
	Source   string // the run's source (GitHub URL or owner/repo[@ref])
	IsDiff   bool
	DiffPR   int
	DiffBase string
	DiffHead string
}

// Checkout is one prepared checkout: its directory, the
// base ref a DIFF pack build should diff against (empty for
// non-diff runs), and the cleanup that removes it.
type Checkout struct {
	Dir     string
	BaseRef string
	Cleanup func()
}

// CheckoutProvider prepares judged checkouts.
type CheckoutProvider interface {
	Checkout(ctx context.Context, req CheckoutRequest) (Checkout, error)
}

// JudgeSpec is the run's judge identity inputs: the kind,
// base URL, and model the run's route resolved to. The
// pipeline derives the shelf identity from them with
// judgefit.Identity.
type JudgeSpec struct {
	Kind    string
	BaseURL string
	Model   string
}

// Input is one run-start pipeline evaluation. The caller has
// already decided the target is a single-source repo run:
// pair runs and URL and text targets never reach Prepare.
type Input struct {
	Owner  string
	RunID  string
	UserID string
	Source string
	// RepoKey is the canonical repo identity (owner/repo,
	// lowercased) the incremental seam keys state by. The
	// caller derives it from Source; empty means the source
	// named no repo identity and incremental checking does
	// not engage.
	RepoKey    string
	SourcePath string // folder scope; empty is the whole repo
	IsDiff     bool
	DiffPR     int
	DiffBase   string
	DiffHead   string
	// Resume marks a refetching resume execution; with
	// PriorBundleID set, the pipeline reloads that bundle
	// instead of building a new one.
	Resume        bool
	PriorBundleID string
	Judge         JudgeSpec
}

// Result is the pipeline's settled answer. On the legacy
// path only Path and LegacyReason are set. On the pack path
// the provenance set is complete and SliceTexts carries the
// slices in dispatch order.
type Result struct {
	Path         string
	LegacyReason string

	Mode               string
	BundleID           string
	SourceCommit       string
	SourceStamp        string
	SliceIDs           []string
	SliceBudget        int
	SliceTexts         []string
	JudgeFitID         string
	CalibrationVerdict string
	CalibrationFactor  float64
	CountingLabel      string
	SandboxGateRunID   string
	SandboxState       string
	SandboxOutcome     string

	// Incremental checking (Wave 2 Lane K, 2026-12-09): the
	// decision the incremental planning made, the watermark
	// it diffed from when it diffed, a plain note naming
	// anything a reader must not miss, and the living
	// brief (Lane L) the panel reads first with the
	// version the run record names. All stay empty on the
	// legacy path, on resume replays (the original run's
	// stamp stands), and when no state seam is wired.
	IncrementalKind string
	IncrementalBase string
	IncrementalNote string
	BriefText       string
	BriefVersion    int
}

// Deps are the pipeline's seams and settings. Switcher,
// Stage, and Observe may be nil (documented at each field);
// the rest are required for the pack path.
type Deps struct {
	// ConfigEnabled is the deployment opt-out layer
	// (config.PackPipelineEnabled).
	ConfigEnabled bool
	Switcher      Switcher
	Builder       Builder
	Bundles       Bundles
	Shelf         Shelf
	Gate          Gate
	// Stage is the sandbox stage seam; nil records the
	// sandbox outcome unavailable with the reason that no
	// stage is wired.
	Stage    Stage
	Checkout CheckoutProvider
	Log      *diag.Logger
	// Observe receives one outcome per settled evaluation
	// (path, outcome); nil drops the observations.
	Observe func(path, outcome string)

	// Incremental checking (Wave 2 Lane K, 2026-12-09).
	// IncrementalConfigEnabled is the deployment opt-out
	// layer (config.IncrementalCheckingEnabled) beneath
	// IncrementalSwitcher, the stored switch seam
	// (internal/repostate's switch satisfies Switcher); a
	// nil switcher reads as the config layer alone.
	IncrementalConfigEnabled bool
	IncrementalSwitcher      Switcher
	// RepoState is the per-repo state seam
	// (internal/repostate). Nil disables incremental
	// planning entirely: Prepare behaves exactly as before
	// the lane and stamps nothing.
	RepoState RepoState
	// History is the git history seam over the prepared
	// checkout; required when RepoState is set.
	History History
	// ObserveIncremental receives one event per
	// incremental decision (kind); nil drops them.
	ObserveIncremental func(kind string)
}

// Pipeline is the run-start pack pipeline.
type Pipeline struct {
	deps Deps
	log  *diag.Logger
}

// New builds the pipeline over its seams.
func New(deps Deps) *Pipeline {
	log := deps.Log
	if log == nil {
		log = diag.Discard(Module)
	}
	return &Pipeline{deps: deps, log: log}
}

func (p *Pipeline) observe(path, outcome string) {
	if p.deps.Observe != nil {
		p.deps.Observe(path, outcome)
	}
}

func (p *Pipeline) fail(in Input, kind string, err error) (Result, error) {
	p.log.Refuse(Module, kind, "pack pipeline refused the run; the run settles with the refusal named and never falls back to the legacy path silently", "run_id", in.RunID, "error", err.Error())
	p.observe(PathPack, kind)
	return Result{}, refuse(kind, err)
}

// legacy settles a switch opt-out: a Result, not an error,
// with the opting-out layer named for the run record.
func (p *Pipeline) legacy(reason string) (Result, error) {
	p.log.Info(Module, "pack_pipeline_legacy", "pack pipeline opted out; the run takes the legacy material path with the reason recorded", "reason", reason)
	p.observe(PathLegacy, "legacy")
	return Result{Path: PathLegacy, LegacyReason: reason}, nil
}

// Prepare runs the pipeline for one run. It returns a legacy
// Result when the switch opts out, a pack Result with the
// slices and provenance when the pipeline dispatches, and a
// *Refusal error when the run must settle without
// dispatching.
func (p *Pipeline) Prepare(ctx context.Context, in Input) (Result, error) {
	// 1. The switch. A checked read: corruption or a store
	// failure refuses rather than guessing a posture.
	if p.deps.Switcher != nil {
		enabled, layer, err := p.deps.Switcher.Posture(ctx, p.deps.ConfigEnabled)
		if err != nil {
			kind := RefusalSwitchReadFailed
			if errors.Is(err, packroute.ErrCorruptSetting) {
				kind = RefusalSwitchCorrupt
			}
			return p.fail(in, kind, err)
		}
		if !enabled {
			return p.legacy(legacyReasonForLayer(layer))
		}
	} else if !p.deps.ConfigEnabled {
		return p.legacy(legacyReasonForLayer(packroute.LayerConfig))
	}

	// 2. The judge fit and its drift check. The fit carries
	// the slice budget the build is cut to, so the drift
	// check (which validates the fit against the live judge)
	// runs before any build money is spent.
	identity := judgefit.Identity(in.Judge.Kind, in.Judge.BaseURL, in.Judge.Model)
	fit, err := p.deps.Shelf.Get(ctx, identity)
	if err != nil {
		if errors.Is(err, judgefit.ErrNotFound) {
			return p.fail(in, RefusalJudgeNotFitted, fmt.Errorf("no judge fit on the shelf for judge %s (kind %s, model %s); fit the judge through the judge fit doors before pack-fed runs can dispatch", identity, in.Judge.Kind, in.Judge.Model))
		}
		return p.fail(in, RefusalJudgeFitReadFailed, fmt.Errorf("reading the judge fit for %s: %w", identity, err))
	}
	if fit.Verdict != "" {
		return p.fail(in, RefusalJudgeTooSmall, fmt.Errorf("the shelved fit for judge %s refuses slice audits: %s", identity, fit.Verdict))
	}
	if fit.SliceBudget == nil || *fit.SliceBudget <= 0 {
		return p.fail(in, RefusalFitIncomplete, fmt.Errorf("the shelved fit for judge %s carries no slice budget; re-fit the judge before pack-fed runs can dispatch", identity))
	}
	budget := int(*fit.SliceBudget)
	fit, err = p.deps.Shelf.DriftCheck(ctx, identity)
	if err != nil {
		return p.fail(in, RefusalDriftCheckFailed, err)
	}
	if fit.DriftState == judgefit.DriftDetected {
		return p.fail(in, RefusalJudgeDrifted, fmt.Errorf("judge %s drifted from its shelved fit: %s", identity, joinLines(fit.DriftLines)))
	}

	// 3. The bundle: reload the run's own bundle on a
	// refetching resume, build a fresh one otherwise.
	// sandboxSkip, set only on the resume path, names why
	// the sandbox baseline cannot run; step 5 records the
	// outcome unavailable for it instead of calling the
	// stage.
	var manifest packbuild.Manifest
	var checkout Checkout
	var sandboxSkip string
	// incPlan carries the fresh path's incremental plan to
	// the Result assembly; it stays nil on the resume path,
	// whose Result keeps the original run's stamp.
	var incPlan *incrementalPlan
	if in.Resume && in.PriorBundleID != "" {
		manifest, err = p.deps.Bundles.Get(in.PriorBundleID)
		if err != nil {
			if errors.Is(err, packbuild.ErrBundleNotFound) {
				return p.fail(in, RefusalBundleMissing, fmt.Errorf("the bundle %s this run dispatched under is no longer in the bundle store; the run does not silently rebuild the material a later attempt judges", in.PriorBundleID))
			}
			return p.fail(in, RefusalBuildFailed, fmt.Errorf("reloading bundle %s: %w", in.PriorBundleID, err))
		}
		// The sandbox baseline still wants the judged tree:
		// prepare a checkout for it (the pack itself is
		// already built and verified). A clone failure
		// here degrades only the baseline, never the run
		// (Lane D gate fix, 2026-12-09): the checkout
		// exists solely for the stage, the stage never
		// blocks a verdict, and the slices dispatch from
		// the bundle store without it. The fresh path
		// below keeps the checkout refusal, where the
		// build genuinely needs the tree.
		co, cerr := p.checkout(ctx, in)
		if cerr != nil {
			p.log.Warn(Module, "pack_sandbox_checkout_failed", "the resume checkout for the sandbox baseline failed; the run records the sandbox outcome unavailable and proceeds", "run_id", in.RunID, "error", cerr.Error())
			sandboxSkip = "the resume checkout for the sandbox baseline failed: " + cerr.Error()
		} else {
			checkout = co
		}
	} else {
		co, cerr := p.checkout(ctx, in)
		if cerr != nil {
			return p.fail(in, RefusalCheckoutFailed, cerr)
		}
		checkout = co
		mode, baseRef, paths := modeFor(in, co.BaseRef)
		// Incremental planning (Wave 2 Lane K, 2026-12-09):
		// with the state seam wired, the plan may override
		// the mode (a DIFF past the watermark, or the empty
		// diff on a same-head run) and always stamps the
		// decision on the Result. Without the seam, dispatch
		// is exactly the pre-lane behavior.
		var allowEmptyDiff bool
		if p.deps.RepoState != nil {
			planned, refusal := p.planIncremental(ctx, in, co.Dir)
			if refusal != nil {
				checkout.cleanup()
				return p.fail(in, refusal.Kind, refusal.Err)
			}
			incPlan = &planned
			if planned.mode != "" {
				mode, baseRef, paths = planned.mode, planned.baseRef, planned.paths
			}
			allowEmptyDiff = planned.allowEmpty
		}
		manifest, err = p.deps.Builder.Build(ctx, packbuild.Request{
			CheckoutDir:    co.Dir,
			Mode:           mode,
			BaseRef:        baseRef,
			Paths:          paths,
			SliceBudget:    budget,
			AllowEmptyDiff: allowEmptyDiff,
		})
		if err != nil {
			checkout.cleanup()
			if errors.Is(err, packbuild.ErrVerifyFailed) {
				return p.fail(in, RefusalUnverified, err)
			}
			return p.fail(in, RefusalBuildFailed, err)
		}
	}
	defer checkout.cleanup()

	// 4. The calibration decision and the factor re-check.
	decision, err := p.deps.Gate.Decide(ctx, identity, manifest)
	if err != nil {
		switch {
		case errors.Is(err, calib.ErrUnverifiedPack):
			return p.fail(in, RefusalUnverified, err)
		case errors.Is(err, calib.ErrNotCalibrated):
			return p.fail(in, RefusalNotCalibrated, err)
		case errors.Is(err, calib.ErrCalibrationSkipped):
			return p.fail(in, RefusalCalibrationSkipped, err)
		default:
			return p.fail(in, RefusalCalibrationFailed, err)
		}
	}
	if err := checkFactorBudget(manifest, decision.Factor); err != nil {
		return p.fail(in, RefusalSliceOverBudget, err)
	}

	// 5. The sandbox baseline, while the checkout exists.
	// A resume whose baseline checkout failed records the
	// outcome unavailable with the reason logged at the
	// failure point above; the stage is never called
	// without a tree to judge.
	var sandboxID, sandboxState, sandboxOutcome string
	if sandboxSkip != "" {
		sandboxID, sandboxState, sandboxOutcome = "", sandbox.StateUnavailable, OutcomeUnavailable
	} else {
		sandboxID, sandboxState, sandboxOutcome = p.sandboxBaseline(ctx, in, manifest, checkout.Dir)
	}

	// 6. The slices, in order.
	if len(manifest.Slices) == 0 {
		return p.fail(in, RefusalNoSlices, fmt.Errorf("bundle %s verified with zero slices; there is nothing to dispatch", manifest.ID))
	}
	texts := make([]string, 0, len(manifest.Slices))
	ids := make([]string, 0, len(manifest.Slices))
	for _, slice := range manifest.Slices {
		raw, rerr := p.deps.Bundles.ReadFile(manifest.ID, slice.File)
		if rerr != nil {
			return p.fail(in, RefusalSliceReadFailed, fmt.Errorf("reading slice %s of bundle %s: %w", slice.File, manifest.ID, rerr))
		}
		texts = append(texts, string(raw))
		ids = append(ids, slice.File)
	}

	incKind := ""
	if incPlan != nil {
		incKind = incPlan.kind
	}
	p.log.Verdict(Module, "pack_dispatched", "pack pipeline prepared a pack-fed dispatch",
		"run_id", in.RunID, "bundle_id", manifest.ID, "mode", string(manifest.Mode),
		"slices", len(texts), "judge_fit_id", identity,
		"calibration_verdict", decision.Verdict, "calibration_factor", decision.Factor,
		"counting_label", decision.CountingLabel, "sandbox_outcome", sandboxOutcome,
		"incremental_kind", incKind)
	p.observe(PathPack, "dispatched")
	res := Result{
		Path:               PathPack,
		Mode:               string(manifest.Mode),
		BundleID:           manifest.ID,
		SourceCommit:       manifest.SourceCommit,
		SourceStamp:        manifest.SourceStamp,
		SliceIDs:           ids,
		SliceBudget:        manifest.SliceBudget,
		SliceTexts:         texts,
		JudgeFitID:         identity,
		CalibrationVerdict: decision.Verdict,
		CalibrationFactor:  decision.Factor,
		CountingLabel:      decision.CountingLabel,
		SandboxGateRunID:   sandboxID,
		SandboxState:       sandboxState,
		SandboxOutcome:     sandboxOutcome,
	}
	if incPlan != nil {
		res.IncrementalKind = incPlan.kind
		res.IncrementalBase = incPlan.base
		res.IncrementalNote = incPlan.note
		res.BriefText = incPlan.briefText
		res.BriefVersion = incPlan.briefVersion
	}
	return res, nil
}

// checkout prepares the judged checkout through the seam.
func (p *Pipeline) checkout(ctx context.Context, in Input) (Checkout, error) {
	if p.deps.Checkout == nil {
		return Checkout{}, errors.New("packdispatch: no checkout provider is wired")
	}
	return p.deps.Checkout.Checkout(ctx, CheckoutRequest{
		Owner: in.Owner, UserID: in.UserID, Source: in.Source,
		IsDiff: in.IsDiff, DiffPR: in.DiffPR, DiffBase: in.DiffBase, DiffHead: in.DiffHead,
	})
}

func (c Checkout) cleanup() {
	if c.Cleanup != nil {
		c.Cleanup()
	}
}

// modeFor picks the pack mode from the run's shape: a diff
// run packs its diff, a folder-scoped run packs its slice of
// the tree, and everything else packs the full repo.
func modeFor(in Input, checkoutBaseRef string) (packbuild.Mode, string, []string) {
	switch {
	case in.IsDiff:
		return packbuild.ModeDiff, checkoutBaseRef, nil
	case in.SourcePath != "":
		return packbuild.ModeSlice, "", []string{in.SourcePath}
	default:
		return packbuild.ModeFullRepo, "", nil
	}
}

// checkFactorBudget applies the calibration factor to every
// slice's local count and refuses when a corrected slice
// exceeds the budget the pack was cut to. Dispatching over
// budget silently is the one forbidden shape; the refusal
// names the slice, its local count, the factor, and the
// effective count.
func checkFactorBudget(manifest packbuild.Manifest, factor float64) error {
	if factor <= 0 || factor == 1 {
		return nil
	}
	for _, slice := range manifest.Slices {
		effective := int(math.Ceil(float64(slice.Tokens) * factor))
		if effective > manifest.SliceBudget {
			return fmt.Errorf("slice %s counts %d tokens locally; the calibration factor %.4g corrects it to %d, over the slice budget %d the pack was cut to; refusing rather than dispatching over budget", slice.File, slice.Tokens, factor, effective, manifest.SliceBudget)
		}
	}
	return nil
}

// sandboxBaseline runs the stage's baseline gates (an empty
// candidate patch) against the judged checkout and derives
// the outcome word. The stage never blocks the run: every
// outcome, including a stage error, is recorded and dispatch
// proceeds.
func (p *Pipeline) sandboxBaseline(ctx context.Context, in Input, manifest packbuild.Manifest, checkoutDir string) (id, state, outcome string) {
	if p.deps.Stage == nil {
		p.log.Warn(Module, "pack_sandbox_unavailable", "no sandbox stage is wired; the run records the sandbox outcome unavailable and proceeds", "run_id", in.RunID)
		return "", sandbox.StateUnavailable, OutcomeUnavailable
	}
	rec, err := p.deps.Stage.RunCandidate(ctx, sandbox.CandidateRequest{
		RunID:   in.RunID,
		Owner:   in.Owner,
		RepoKey: in.Source + "@" + manifest.SourceCommit,
		RepoDir: checkoutDir,
		Patch:   nil,
	})
	if err != nil {
		p.log.Error(Module, "pack_sandbox_failed", "the sandbox stage broke during the baseline gate run; the outcome is recorded and the run proceeds", "run_id", in.RunID, "error", err.Error())
		return rec.ID, rec.State, OutcomeFailed
	}
	return rec.ID, rec.State, sandboxOutcome(rec)
}

// sandboxOutcome derives the outcome word from a settled
// gate-run record: completed with every non-skipped Before
// gate green is passed; completed with a failing gate is
// failed; the environmental states map to their own words.
func sandboxOutcome(rec sandbox.GateRunRecord) string {
	switch rec.State {
	case sandbox.StateCompleted:
		for _, g := range rec.Before {
			if !g.Skipped && g.ExitCode != 0 {
				return OutcomeFailed
			}
		}
		return OutcomePassed
	case sandbox.StateBypassed:
		return OutcomeBypassed
	case sandbox.StateUnavailable:
		return OutcomeUnavailable
	default:
		return OutcomeFailed
	}
}

// legacyReasonForLayer names the opt-out on the run record
// in plain words.
func legacyReasonForLayer(layer string) string {
	switch layer {
	case packroute.LayerConfig:
		return "pack pipeline opted out at the deployment layer (CRITIC_PACK_PIPELINE_ENABLED)"
	case packroute.LayerStored:
		return "pack pipeline opted out by the stored pack_pipeline setting (named opt-out)"
	default:
		return "pack pipeline opted out"
	}
}

func joinLines(lines []string) string {
	out := ""
	for i, line := range lines {
		if i > 0 {
			out += "; "
		}
		out += line
	}
	if out == "" {
		return "no drift lines recorded"
	}
	return out
}
