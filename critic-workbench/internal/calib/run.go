package calib

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/judgefit"
	"criticworkbench/internal/packbuild"
)

// Result is one verify_pack.py run's captured outcome. A
// non-zero ExitCode is a result, not an error: the script
// answers 0 for all three verdicts and reserves non-zero
// for its own failures (an unreadable pack, a usage error),
// which this module reports as failed calibrations.
type Result struct {
	Stdout   string
	Stderr   string
	ExitCode int
}

// Runner executes one script. It is a function type so
// tests can swap in a fake that emits canned calibration
// output (SetRunner) without python or the canonical
// scripts, exactly the judge shelf's seam.
type Runner func(ctx context.Context, python, script string, args []string) (Result, error)

var runnerMu sync.RWMutex
var scriptRunner Runner = ExecRunner

// SetRunner swaps the script runner and returns the
// previous one. Production never calls it; it is the
// wiring and test seam, the same role SetStore plays for
// storage.
func SetRunner(r Runner) Runner {
	runnerMu.Lock()
	defer runnerMu.Unlock()
	prev := scriptRunner
	if r != nil {
		scriptRunner = r
	}
	return prev
}

func runner() Runner {
	runnerMu.RLock()
	defer runnerMu.RUnlock()
	return scriptRunner
}

// ExecRunner is the production Runner: it runs the script
// under the named interpreter and captures both streams.
// The caller's context bounds the run (the gate applies
// the configured timeout), so a wedged judge server cannot
// hold a caller open forever.
func ExecRunner(ctx context.Context, python, script string, args []string) (Result, error) {
	full := append([]string{script}, args...)
	cmd := exec.CommandContext(ctx, python, full...)
	var outBuf, errBuf bytes.Buffer
	cmd.Stdout = &outBuf
	cmd.Stderr = &errBuf
	err := cmd.Run()
	res := Result{Stdout: outBuf.String(), Stderr: errBuf.String()}
	if err != nil {
		var exitErr *exec.ExitError
		if errors.As(err, &exitErr) {
			res.ExitCode = exitErr.ExitCode()
			return res, nil
		}
		return res, fmt.Errorf("calib: running %s: %w", ScriptName, err)
	}
	return res, nil
}

// Gate is the calibration gate's working surface:
// calibration runs, verdict reads, and the run-start
// decision, over the attached stores. The doors build one
// per call from the app's Host; Lane D builds one the same
// way before dispatch.
type Gate struct {
	settings Settings
	bundles  packbuild.BundleStore
	log      *diag.Logger
	observe  func(judge, outcome string)
}

// NewGate builds a Gate. bundles is the pack bundle store
// the gate reads manifests and pack bytes from (the
// packbuild module's seam). observe, when non-nil, receives
// one call per calibration run with the judge identity and
// the outcome ("calibrated", "miscalibrated", "skipped",
// or "failed"); the app wires it to the metrics exporter's
// ObserveCalib, and a nil observe is a quiet gate, never an
// error.
func NewGate(settings Settings, bundles packbuild.BundleStore, log *diag.Logger, observe func(judge, outcome string)) *Gate {
	if log == nil {
		log = diag.Discard("calib")
	}
	return &Gate{settings: settings, bundles: bundles, log: log.WithModule("calib"), observe: observe}
}

// ScriptsConfigured reports whether verify_pack.py is
// present in the configured directory.
func (g *Gate) ScriptsConfigured() bool { return g.settings.Configured() }

// Configured reports whether calibrations can run AND be
// kept: the script is present, a calibration store is
// attached, and the judge shelf store the coordinates come
// from is attached.
func (g *Gate) Configured() bool {
	return g.settings.Configured() && Store().Configured() && judgefit.Store().Configured()
}

func (g *Gate) emit(judge, outcome string) {
	if g.observe != nil {
		g.observe(judge, outcome)
	}
}

// store returns the attached calibration store or the
// unconfigured error every operation shares.
func (g *Gate) store() (*CalibStore, error) {
	st := Store()
	if !st.Configured() {
		return nil, ErrStoreUnconfigured
	}
	return st, nil
}

// script returns the resolved verify_pack.py path or the
// unconfigured error every operation shares.
func (g *Gate) script() (string, error) {
	p, ok := g.settings.ScriptPath()
	if !ok {
		return "", ErrUnconfigured
	}
	return p, nil
}

// run executes verify_pack.py once under the configured
// timeout.
func (g *Gate) run(ctx context.Context, script string, args []string) (Result, error) {
	ctx, cancel := context.WithTimeout(ctx, g.settings.timeout())
	defer cancel()
	return runner()(ctx, g.settings.python(), script, args)
}

// firstPackName picks the pack a calibration samples: the
// bundle's first slice when it carries slices (slice 1 is
// the pack the pipeline submits first), else its first
// mode pack. An empty result means the bundle carries no
// pack at all.
func firstPackName(m packbuild.Manifest) string {
	if len(m.Slices) > 0 {
		return m.Slices[0].File
	}
	if len(m.PackFiles) > 0 {
		return m.PackFiles[0]
	}
	return ""
}

// Calibrate runs verify_pack.py --calibrate for one judge
// against one bundle's first pack and records the verdict:
// the record under the judge's identity is replaced, with
// the verdict it replaces kept on the new record as the
// prior, the shelf's pattern. The judge's server
// coordinates come from its shelved fit record, so a judge
// that was never fitted cannot be calibrated.
//
// A failed run (the script could not start, exited
// non-zero, or printed output that breaks the contract)
// stores nothing and returns ErrCalibrateFailed; the prior
// verdict, if any, stands untouched.
func (g *Gate) Calibrate(ctx context.Context, judgeID, bundleID, updatedBy string) (CalibRecord, error) {
	store, err := g.store()
	if err != nil {
		return CalibRecord{}, err
	}
	script, err := g.script()
	if err != nil {
		return CalibRecord{}, err
	}
	shelf := judgefit.Store()
	if !shelf.Configured() {
		return CalibRecord{}, judgefit.ErrStoreUnconfigured
	}
	fit, found, err := shelf.Load(ctx, judgeID)
	if err != nil {
		return CalibRecord{}, err
	}
	if !found {
		return CalibRecord{}, judgefit.ErrNotFound
	}
	if g.bundles == nil {
		return CalibRecord{}, ErrStoreUnconfigured
	}
	manifest, err := g.bundles.Get(bundleID)
	if err != nil {
		return CalibRecord{}, err
	}
	packName := firstPackName(manifest)
	if packName == "" {
		return CalibRecord{}, fmt.Errorf("%w: bundle %s", ErrNoPack, bundleID)
	}
	packBytes, err := g.bundles.ReadFile(bundleID, packName)
	if err != nil {
		return CalibRecord{}, fmt.Errorf("calib: reading pack %s of bundle %s: %w", packName, bundleID, err)
	}

	tmpDir, err := os.MkdirTemp("", "critic-calib-")
	if err != nil {
		return CalibRecord{}, g.failed(judgeID, fmt.Errorf("%w: staging the pack sample: %v", ErrCalibrateFailed, err))
	}
	defer func() { _ = os.RemoveAll(tmpDir) }()
	packPath := filepath.Join(tmpDir, filepath.Base(packName))
	if err := os.WriteFile(packPath, packBytes, 0o600); err != nil {
		return CalibRecord{}, g.failed(judgeID, fmt.Errorf("%w: staging the pack sample: %v", ErrCalibrateFailed, err))
	}

	args := []string{"--calibrate", "--server", fit.BaseURL}
	if strings.TrimSpace(fit.Model) != "" {
		args = append(args, "--model", fit.Model)
	}
	args = append(args, packPath)

	g.log.Info("calib", "calibration_started", "running verify_pack.py --calibrate for a judge against a bundle's first pack",
		"judge", judgeID, "bundle", bundleID, "pack", packName)
	res, err := g.run(ctx, script, args)
	if err != nil {
		return CalibRecord{}, g.failed(judgeID, fmt.Errorf("%w: %v", ErrCalibrateFailed, err))
	}
	if res.ExitCode != 0 {
		return CalibRecord{}, g.failed(judgeID, fmt.Errorf("%w: verify_pack.py exited %d: %s", ErrCalibrateFailed, res.ExitCode, refusalLine(res)))
	}
	parsed, err := parseCalibrationOutput(res.Stdout)
	if err != nil {
		return CalibRecord{}, g.failed(judgeID, err)
	}

	rec := CalibRecord{
		ID:                judgeID,
		Judge:             fit.Judge,
		Kind:              fit.Kind,
		BaseURL:           fit.BaseURL,
		Model:             fit.Model,
		Verdict:           parsed.verdict,
		Factor:            parsed.factor,
		SkipReason:        parsed.skipReason,
		LocalTokens:       parsed.localTokens,
		ServerTokens:      parsed.serverTokens,
		DifferencePercent: parsed.differencePercent,
		BundleID:          bundleID,
		PackFile:          packName,
		SourceStamp:       manifest.SourceStamp,
		CountingBefore:    manifest.Verify.Counting,
		RawOutput:         res.Stdout,
		CalibratedAt:      time.Now().UTC(),
		UpdatedBy:         updatedBy,
	}
	if prior, found, err := store.Load(ctx, judgeID); err != nil {
		return CalibRecord{}, err
	} else if found {
		rec.PreviousVerdict = prior.Verdict
		rec.PreviousFactor = prior.Factor
		rec.PreviousSkipReason = prior.SkipReason
		rec.PreviousBundleID = prior.BundleID
		rec.PreviousCalibratedAt = prior.CalibratedAt
		rec.PreviousRawOutput = prior.RawOutput
	}
	if err := store.Save(ctx, rec); err != nil {
		return CalibRecord{}, err
	}
	outcome := strings.ToLower(parsed.verdict)
	g.emit(judgeID, outcome)
	g.log.Verdict("calib", "calibration_recorded", "a calibration verdict was recorded for the judge",
		"judge", judgeID, "verdict", parsed.verdict, "bundle", bundleID)
	return rec, nil
}

// failed logs and meters one failed calibration run and
// returns the error unchanged.
func (g *Gate) failed(judge string, err error) error {
	g.emit(judge, "failed")
	g.log.Error("calib", "calibration_failed", "a calibration run failed; nothing was recorded", "judge", judge, "error", err.Error())
	return err
}

// refusalLine picks the line that explains a script
// failure: the last non-empty line of stderr, else of
// stdout.
func refusalLine(res Result) string {
	for _, text := range []string{res.Stderr, res.Stdout} {
		lines := strings.Split(strings.TrimSpace(text), "\n")
		for i := len(lines) - 1; i >= 0; i-- {
			if s := strings.TrimSpace(lines[i]); s != "" {
				return s
			}
		}
	}
	return "no output"
}

// Get reads the current calibration verdict for one judge.
// A judge with no record is ErrNotFound.
func (g *Gate) Get(ctx context.Context, judgeID string) (CalibRecord, error) {
	store, err := g.store()
	if err != nil {
		return CalibRecord{}, err
	}
	rec, found, err := store.Load(ctx, judgeID)
	if err != nil {
		return CalibRecord{}, err
	}
	if !found {
		return CalibRecord{}, ErrNotFound
	}
	return rec, nil
}

// List reads every recorded verdict, ordered by judge
// identity.
func (g *Gate) List(ctx context.Context) ([]CalibRecord, error) {
	store, err := g.store()
	if err != nil {
		return nil, err
	}
	return store.List(ctx)
}

// Decision is the run-start gate's answer: the counting
// label Lane D counts the bundle's packs under, and the
// correction factor to multiply local counts by before
// dispatch (1 for a calibrated judge).
type Decision struct {
	CountingLabel string
	Factor        float64
	Verdict       string
	Record        CalibRecord
}

// Decide is the run-start gate Lane D calls before
// dispatch. Given the judge identity and the bundle about
// to be dispatched, it returns the effective counting label
// and the correction factor to apply to local counts.
//
// The gate refuses, in order:
//   - a bundle whose verify record is not PASS on both the
//     slice verdict and the mode pack verdict
//     (ErrUnverifiedPack): calibration never launders an
//     unverified pack;
//   - a judge with no calibration record (ErrNotCalibrated);
//   - a judge whose latest calibration was SKIPPED
//     (ErrCalibrationSkipped, carrying the stored reason):
//     SKIPPED changes nothing, so there is no proven
//     counting to dispatch under.
//
// A CALIBRATED judge dispatches under MEASURED with factor
// 1. A MISCALIBRATED judge keeps the bundle's own counting
// label and dispatches with the stored correction factor.
func (g *Gate) Decide(ctx context.Context, judgeID string, manifest packbuild.Manifest) (Decision, error) {
	if manifest.Verify.SliceVerdict != verifyPass || manifest.Verify.ModePackVerdict != verifyPass {
		return Decision{}, fmt.Errorf("%w: bundle %s carries slice verdict %q and mode pack verdict %q",
			ErrUnverifiedPack, manifest.ID, manifest.Verify.SliceVerdict, manifest.Verify.ModePackVerdict)
	}
	rec, err := g.Get(ctx, judgeID)
	if err != nil {
		if errors.Is(err, ErrNotFound) {
			return Decision{}, fmt.Errorf("%w: judge %s", ErrNotCalibrated, judgeID)
		}
		return Decision{}, err
	}
	switch rec.Verdict {
	case VerdictCalibrated:
		return Decision{CountingLabel: CountingMeasured, Factor: 1, Verdict: rec.Verdict, Record: rec}, nil
	case VerdictMiscalibrated:
		return Decision{CountingLabel: manifest.Verify.Counting, Factor: rec.Factor, Verdict: rec.Verdict, Record: rec}, nil
	case VerdictSkipped:
		return Decision{}, fmt.Errorf("%w: %s", ErrCalibrationSkipped, rec.SkipReason)
	default:
		return Decision{}, fmt.Errorf("%w: the stored verdict %q for judge %s is not a verdict this gate knows", ErrCalibrateFailed, rec.Verdict, judgeID)
	}
}
