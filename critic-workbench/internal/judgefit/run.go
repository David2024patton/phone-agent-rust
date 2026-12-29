package judgefit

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
)

// Result is one judge_fit.py run's captured outcome. A
// non-zero ExitCode is a result, not an error: the drift
// check's exit 3 is a verdict, and a fit's exit 2 carries
// the script's own refusal in its output.
type Result struct {
	Stdout   string
	Stderr   string
	ExitCode int
}

// Runner executes one script. It is a function type so
// tests can swap in a fake that emits canned manifests
// (SetRunner) without python or the canonical scripts.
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
// The caller's context bounds the run (the shelf applies
// the configured timeout), so a wedged probe cannot hold a
// caller open forever.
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
		return res, fmt.Errorf("judgefit: running %s: %w", ScriptName, err)
	}
	return res, nil
}

// Shelf is the judge shelf's working surface: fit runs,
// reads, and (in drift.go) drift checks, over the attached
// store. The doors build one per call from the app's Host;
// Lane D builds one the same way before dispatch.
type Shelf struct {
	settings Settings
	log      *diag.Logger
	observe  func(judge, outcome string)
}

// NewShelf builds a Shelf. observe, when non-nil, receives
// one call per script run with the judge identity and the
// outcome ("success", "failed", "drift_clean", or
// "drift_detected"); the app wires it to the metrics
// exporter's ObserveFit, and a nil observe is a quiet
// shelf, never an error.
func NewShelf(settings Settings, log *diag.Logger, observe func(judge, outcome string)) *Shelf {
	if log == nil {
		log = diag.Discard("judgefit")
	}
	return &Shelf{settings: settings, log: log.WithModule("judgefit"), observe: observe}
}

// ScriptsConfigured reports whether judge_fit.py is
// present in the configured directory.
func (s *Shelf) ScriptsConfigured() bool { return s.settings.Configured() }

// Configured reports whether fits can run AND be kept:
// scripts present and a store attached.
func (s *Shelf) Configured() bool {
	return s.settings.Configured() && Store().Configured()
}

func (s *Shelf) emit(judge, outcome string) {
	if s.observe != nil {
		s.observe(judge, outcome)
	}
}

// store returns the attached shelf store or the
// unconfigured error every operation shares.
func (s *Shelf) store() (*ShelfStore, error) {
	st := Store()
	if !st.Configured() {
		return nil, ErrStoreUnconfigured
	}
	return st, nil
}

// script returns the resolved judge_fit.py path or the
// unconfigured error every operation shares.
func (s *Shelf) script() (string, error) {
	p, ok := s.settings.ScriptPath()
	if !ok {
		return "", ErrUnconfigured
	}
	return p, nil
}

// run executes judge_fit.py once under the configured
// timeout.
func (s *Shelf) run(ctx context.Context, script string, args []string) (Result, error) {
	ctx, cancel := context.WithTimeout(ctx, s.settings.timeout())
	defer cancel()
	return runner()(ctx, s.settings.python(), script, args)
}

// Fit runs judge_fit.py for one judge spec, parses the
// manifest it writes, and shelves it: the manifest becomes
// the identity's current one, and the manifest it replaces
// is kept as the prior for drift comparison. A refresh
// resets the drift state to unchecked, because the old
// verdict described the old manifest.
//
// The script has two non-zero shapes, and they are not the
// same event. A hard failure (exit 2) writes no manifest
// and is a fit failure here. A judge measured and found
// too small for slice audits exits 1 AFTER writing a
// complete manifest carrying the script's verdict; that
// manifest is shelved like any other, verdict and all, so
// the shelf records that this judge was measured and
// refused, with its numbers, instead of the fit vanishing
// behind a meaningless error line.
func (s *Shelf) Fit(ctx context.Context, spec Spec, updatedBy string) (FitRecord, error) {
	store, err := s.store()
	if err != nil {
		return FitRecord{}, err
	}
	script, err := s.script()
	if err != nil {
		return FitRecord{}, err
	}
	if err := spec.Validate(); err != nil {
		return FitRecord{}, err
	}

	provisional := Identity(spec.Kind, spec.BaseURL, spec.Model)
	s.log.Info("judgefit", "fit_started", "judge fit run started",
		"judge", provisional, "kind", spec.Kind, "base_url", spec.BaseURL, "model", spec.Model)

	tmp, err := os.MkdirTemp("", "judgefit-*")
	if err != nil {
		return FitRecord{}, fmt.Errorf("judgefit: preparing the fit run: %w", err)
	}
	defer os.RemoveAll(tmp)
	jsonOut := filepath.Join(tmp, "manifest.json")

	res, err := s.run(ctx, script, spec.scriptArgs(jsonOut))
	if err != nil {
		return s.fitFailed(provisional, err)
	}
	if res.ExitCode != 0 && res.ExitCode != 1 {
		return s.fitFailed(provisional, fmt.Errorf("judgefit: %s exited %d: %s", ScriptName, res.ExitCode, scriptRefusal(res)))
	}
	raw, err := os.ReadFile(jsonOut)
	if err != nil {
		if res.ExitCode == 1 {
			// Exit 1 without the manifest it was supposed
			// to write is not the measured-too-small shape;
			// surface the script's own refusal line.
			return s.fitFailed(provisional, fmt.Errorf("judgefit: %s exited %d: %s", ScriptName, res.ExitCode, scriptRefusal(res)))
		}
		return s.fitFailed(provisional, fmt.Errorf("judgefit: %s wrote no manifest: %w", ScriptName, err))
	}
	m, err := parseManifest(raw)
	if err != nil {
		return s.fitFailed(provisional, err)
	}
	if res.ExitCode == 1 && m.Verdict == "" {
		return s.fitFailed(provisional, fmt.Errorf("judgefit: %s exited 1 but its manifest carries no too-small verdict: %s", ScriptName, scriptRefusal(res)))
	}

	model := strings.TrimSpace(spec.Model)
	if model == "" {
		model = m.Judge
	}
	rec := FitRecord{
		ID:                      Identity(spec.Kind, spec.BaseURL, model),
		Kind:                    spec.Kind,
		BaseURL:                 strings.TrimSpace(spec.BaseURL),
		Model:                   model,
		Judge:                   m.Judge,
		Server:                  m.Details.Server,
		SpecInstructionsTokens:  spec.InstructionsTokens,
		SpecOutputReserveTokens: spec.OutputReserveTokens,
		SpecSpeedProbe:          spec.SpeedProbe,
		ContextSource:           m.ContextSource,
		ModelMaxContext:         m.ModelMaxContext.ptr(),
		ServedContext:           m.ServedContext.ptr(),
		EffectiveContext:        m.EffectiveContext.ptr(),
		SliceBudget:             m.SliceBudget.ptr(),
		BindingLimit:            m.Details.BindingLimit,
		Verdict:                 m.Verdict,
		InstructionsTokens:      m.Details.InstructionsTokens.value(),
		OutputReserveTokens:     m.Details.OutputReserveTokens.value(),
		GPUPoolVRAMBytes:        m.Details.GPUPoolVRAMBytes.ptr(),
		GPUPoolFreeVRAMBytes:    m.Details.GPUPoolFreeVRAMBytes.ptr(),
		CurrentJSON:             string(raw),
		FittedAt:                time.Now().UTC(),
		DriftState:              DriftUnchecked,
		UpdatedBy:               updatedBy,
	}
	if prior, found, lerr := store.Load(ctx, rec.ID); lerr != nil {
		return s.fitFailed(rec.ID, lerr)
	} else if found {
		rec.PreviousJSON = prior.CurrentJSON
		rec.PreviousFittedAt = prior.FittedAt
	}
	if err := store.Save(ctx, rec); err != nil {
		return s.fitFailed(rec.ID, err)
	}
	if rec.Verdict != "" {
		s.log.Warn("judgefit", "fit_too_small", "judge measured and found too small for slice audits; the fit is shelved with the script's verdict",
			"judge", rec.ID, "verdict", rec.Verdict,
			"slice_budget", int64OrZero(rec.SliceBudget))
	} else {
		s.log.Info("judgefit", "fit_completed", "judge fit stored on the shelf",
			"judge", rec.ID, "context_source", rec.ContextSource,
			"binding_limit", rec.BindingLimit,
			"effective_context", int64OrZero(rec.EffectiveContext),
			"slice_budget", int64OrZero(rec.SliceBudget))
	}
	s.emit(rec.ID, "success")
	return rec, nil
}

// fitFailed is the one failure path for a fit: a diag
// error line, the failed outcome on the metric seam, and
// the error itself returned untouched.
func (s *Shelf) fitFailed(judge string, err error) (FitRecord, error) {
	s.log.Error("judgefit", "fit_failed", "judge fit run failed", "judge", judge, "error", err.Error())
	s.emit(judge, "failed")
	return FitRecord{}, err
}

// Get reads one shelf record by identity.
func (s *Shelf) Get(ctx context.Context, id string) (FitRecord, error) {
	store, err := s.store()
	if err != nil {
		return FitRecord{}, err
	}
	rec, found, err := store.Load(ctx, id)
	if err != nil {
		return FitRecord{}, err
	}
	if !found {
		return FitRecord{}, ErrNotFound
	}
	return rec, nil
}

// List reads the whole shelf, ordered by identity.
func (s *Shelf) List(ctx context.Context) ([]FitRecord, error) {
	store, err := s.store()
	if err != nil {
		return nil, err
	}
	return store.List(ctx)
}

// scriptRefusal pulls the script's own refusal line out of
// a failed run's output: the last non-empty line of stderr
// when the interpreter or argparse wrote there, otherwise
// the last non-empty line of stdout, where judge_fit.py
// prints its errors.
func scriptRefusal(res Result) string {
	if line := lastLine(res.Stderr); line != "" {
		return line
	}
	if line := lastLine(res.Stdout); line != "" {
		return line
	}
	return "no output"
}

func lastLine(s string) string {
	lines := strings.Split(strings.TrimRight(s, "\n"), "\n")
	for i := len(lines) - 1; i >= 0; i-- {
		if line := strings.TrimSpace(lines[i]); line != "" {
			return line
		}
	}
	return ""
}

func int64OrZero(p *int64) int64 {
	if p == nil {
		return 0
	}
	return *p
}
