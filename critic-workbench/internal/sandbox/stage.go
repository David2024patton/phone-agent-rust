package sandbox

import (
	"context"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"errors"
	"fmt"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/idgen"
)

// Observer receives one observation per gate execution, for
// the metrics export (cmd/workbench adapts the workbench
// exporter to it). Nil means no observations.
type Observer interface {
	ObserveSandboxGate(engine, gate, outcome string, elapsed time.Duration)
}

// EngineForConfig builds the engine a config names.
// Microsandbox builds over the msb CLI; firecracker returns
// ErrEngineNotBuilt (the seam admits it; this build does
// not implement it); anything else is a config error
// validation should already have refused.
func EngineForConfig(cfg config.Config, run CommandRunner) (Engine, error) {
	switch strings.ToLower(strings.TrimSpace(cfg.SandboxEngine)) {
	case "microsandbox", "":
		return NewMSBEngine(cfg.SandboxMSBPath, run), nil
	case "firecracker":
		return nil, fmt.Errorf("%w: firecracker (the named fallback is not built; the microsandbox engine is the built one)", ErrEngineNotBuilt)
	default:
		return nil, fmt.Errorf("sandbox: unknown engine %q", cfg.SandboxEngine)
	}
}

// Stage is the sandbox gate stage: bake, fork, gates,
// destroy, record. It is safe for concurrent candidate runs;
// bakes for the same repo serialize, and the orphan reaper
// never touches a sandbox an in-flight run owns.
type Stage struct {
	engine        Engine
	engineErr     error // why the engine could not be built, if it could not
	baker         ImageBaker
	records       *Records
	sw            *Switch
	configEnabled bool
	opts          Options
	log           *diag.Logger
	observer      Observer

	mu     sync.Mutex
	bases  map[string]baseState
	active map[string]bool
	baking map[string]*sync.Mutex
}

// baseState is one repo's baked snapshot, remembered for the
// life of the process. The snapshot itself is durable at the
// engine; this is only the name bookkeeping.
type baseState struct {
	tag      string
	snapshot string
	language string
	gateSet  GateSet
	bakedAt  time.Time
}

// NewStage builds the stage. A nil engine (with engineErr
// naming why) yields a stage that records every candidate
// run unavailable with that reason: the honest degrade, never
// a fake pass. A nil records store keeps records in memory
// only (returned to the caller, not persisted).
func NewStage(engine Engine, engineErr error, baker ImageBaker, records *Records, sw *Switch, configEnabled bool, opts Options, log *diag.Logger, observer Observer) *Stage {
	if log == nil {
		log = diag.Discard(Module)
	}
	return &Stage{
		engine:        engine,
		engineErr:     engineErr,
		baker:         baker,
		records:       records,
		sw:            sw,
		configEnabled: configEnabled,
		opts:          opts,
		log:           log,
		observer:      observer,
		bases:         map[string]baseState{},
		active:        map[string]bool{},
		baking:        map[string]*sync.Mutex{},
	}
}

// Posture resolves whether the stage runs, and names the
// layer that opted out when it does not. The deployment
// config layer is read first, then the stored switch. A
// corrupt stored setting refuses loudly (the CurrentChecked
// discipline): posture is a safety surface, and guessing at
// it is how a stage ends up silently off or silently on.
func (s *Stage) Posture(ctx context.Context) (enabled bool, reason string, err error) {
	if !s.configEnabled {
		return false, "deployment opt-out: CRITIC_SANDBOX_ENABLED is off", nil
	}
	if s.sw != nil {
		on, _, cerr := s.sw.CurrentChecked(ctx)
		if cerr != nil {
			return false, "", cerr
		}
		if !on {
			return false, "operator opt-out: the sandbox stage switch (ccw_setting " + SettingKey + ") is off", nil
		}
	}
	return true, "", nil
}

// BakeRequest is one repo bake.
type BakeRequest struct {
	// RepoKey is the repo's stable identity (owner/repo@commit
	// as the caller knows it). It names the baked image and
	// snapshot and is stamped on records as RepoRef.
	RepoKey string
	// RepoDir is the repo checkout on the runner's disk. It
	// is read by the baker only; it is never mounted into a
	// guest.
	RepoDir string
	// Language may be empty, in which case the bake detects
	// it from the checkout's marker files.
	Language string
	// Env is the caller's environment for the bake's fetch
	// step, filtered through the guest env allowlist before
	// anything reaches a guest.
	Env map[string]string
}

// BakeResult is a settled bake.
type BakeResult struct {
	Tag      string
	Snapshot string
	Language string
}

// BakeBase bakes (or reuses) the repo's snapshot: build the
// baked image, create the one networked sandbox, run the
// language's fetch step inside it to warm the dependency
// cache, snapshot it, and destroy the bake sandbox. Every
// later fork comes from the snapshot with the network off.
func (s *Stage) BakeBase(ctx context.Context, req BakeRequest) (BakeResult, error) {
	if s.engine == nil {
		return BakeResult{}, s.engineUnavailable()
	}
	language := req.Language
	if language == "" {
		language = DetectLanguage(req.RepoDir)
	}
	gateSet, ok := s.opts.GateSets[language]
	if !ok {
		return BakeResult{}, fmt.Errorf("sandbox: no gate set configured for language %q (repo %s)", language, req.RepoKey)
	}
	lock := s.bakeLock(req.RepoKey)
	lock.Lock()
	defer lock.Unlock()
	if base, ok := s.cachedBase(req.RepoKey); ok {
		return BakeResult{Tag: base.tag, Snapshot: base.snapshot, Language: base.language}, nil
	}
	key := shortKey(req.RepoKey)
	tag := "ccw-bake-" + key
	snapshot := NamePrefix + "snap-" + key
	baseName := NamePrefix + "base-" + key
	s.log.Info(Module, "sandbox_bake_started", "baking a sandbox base image", "repo", req.RepoKey, "language", language, "image", tag)
	if err := s.baker.Bake(ctx, s.opts.ToolchainImage, req.RepoDir, tag); err != nil {
		s.log.Error(Module, "sandbox_bake_failed", "the baked image build failed", "repo", req.RepoKey, "error", err.Error())
		return BakeResult{}, err
	}
	env, _ := filterEnv(req.Env, s.opts.GuestEnvAllow)
	spec := CreateSpec{
		Name:    baseName,
		Image:   tag,
		Caps:    s.opts.Caps,
		Network: NetworkOn, // the bake is the only networked step, by design
		Env:     env,
	}
	// Reserve the name BEFORE the engine call: a concurrent
	// run's orphan reaper must see this sandbox as owned from
	// the first moment it can exist at the engine, not from
	// when the create returns. Tracking after the create left
	// a window where the reaper could destroy a live base.
	s.track(baseName, true)
	if err := s.engine.Create(ctx, spec); err != nil {
		s.track(baseName, false)
		s.log.Error(Module, "sandbox_bake_failed", "creating the bake sandbox failed", "repo", req.RepoKey, "error", err.Error())
		return BakeResult{}, err
	}
	defer func() {
		s.track(baseName, false)
		dctx, cancel := context.WithTimeout(context.Background(), time.Minute)
		defer cancel()
		if derr := s.engine.Destroy(dctx, baseName); derr != nil {
			s.log.Warn(Module, "sandbox_destroy_failed", "destroying the bake sandbox failed; the orphan reaper will retry", "sandbox", baseName, "error", derr.Error())
		}
	}()
	if gateSet.Fetch != "" {
		res, err := s.engine.Exec(ctx, ExecSpec{
			Sandbox: baseName,
			Argv:    []string{"sh", "-c", "cd /workspace && " + gateSet.Fetch},
			Env:     env,
			Timeout: s.opts.RunTimeout,
		})
		if err != nil {
			return BakeResult{}, fmt.Errorf("sandbox: bake fetch could not run: %w", err)
		}
		if res.ExitCode != 0 {
			return BakeResult{}, fmt.Errorf("sandbox: bake fetch %q exited %d: %s", gateSet.Fetch, res.ExitCode, Tail(res.Stdout+res.Stderr, 512))
		}
		s.log.Info(Module, "sandbox_bake_fetch_completed", "the bake dependency fetch completed", "repo", req.RepoKey, "command", gateSet.Fetch, "duration_ms", res.Duration.Milliseconds())
	}
	// A snapshot group under this name may already be
	// durable at the engine: a workbench restart forgets
	// the in-process cache above, and a crash can land
	// between the snapshot and the caching. Groups are
	// immutable once created (a second create into the
	// same group is refused), so a rebake replaces the
	// group: probe, remove, then create. Without this the
	// first bake after any restart would fail outright.
	exists, err := s.engine.SnapshotGroupExists(ctx, snapshot)
	if err != nil {
		s.log.Error(Module, "sandbox_bake_failed", "probing the bake snapshot group failed", "repo", req.RepoKey, "error", err.Error())
		return BakeResult{}, err
	}
	if exists {
		s.log.Info(Module, "sandbox_snapshot_group_replaced", "a durable snapshot group from an earlier bake is being replaced", "repo", req.RepoKey, "snapshot", snapshot)
		if err := s.engine.RemoveSnapshotGroup(ctx, snapshot); err != nil {
			s.log.Error(Module, "sandbox_bake_failed", "removing the earlier snapshot group failed", "repo", req.RepoKey, "error", err.Error())
			return BakeResult{}, err
		}
	}
	if err := s.engine.Snapshot(ctx, baseName, snapshot); err != nil {
		s.log.Error(Module, "sandbox_bake_failed", "snapshotting the bake sandbox failed", "repo", req.RepoKey, "error", err.Error())
		return BakeResult{}, err
	}
	s.log.Info(Module, "sandbox_snapshot_created", "the bake snapshot is durable", "repo", req.RepoKey, "snapshot", snapshot)
	base := baseState{tag: tag, snapshot: snapshot, language: language, gateSet: gateSet, bakedAt: time.Now().UTC()}
	s.mu.Lock()
	s.bases[req.RepoKey] = base
	s.mu.Unlock()
	s.log.Info(Module, "sandbox_bake_completed", "the sandbox base is baked and snapshotted", "repo", req.RepoKey, "image", tag, "snapshot", snapshot)
	return BakeResult{Tag: tag, Snapshot: snapshot, Language: language}, nil
}

// CandidateRequest is one candidate gate run.
type CandidateRequest struct {
	RunID     string // panel run linkage, may be empty until Lane D binds
	FindingID string
	Owner     string
	RepoKey   string
	RepoDir   string // needed only when the repo is not baked yet
	Language  string
	// Patch is the candidate fix as a unified diff. Empty
	// means gates run on the unpatched tree only (the After
	// side stays empty and the record says why through its
	// shape: no patch bytes).
	Patch []byte
	Env   map[string]string
}

// RunCandidate runs one candidate gate run and returns its
// settled record. Environmental outcomes (bypassed,
// unavailable) are record states, not errors; an error
// return means the stage itself broke mid-run, and the
// record (also returned) carries the failure.
func (s *Stage) RunCandidate(ctx context.Context, req CandidateRequest) (rec GateRunRecord, err error) {
	rec = GateRunRecord{
		ID:            idgen.NewPrefixedID("sandbox-gate-run"),
		RunID:         req.RunID,
		FindingID:     req.FindingID,
		Owner:         req.Owner,
		Engine:        s.engineName(),
		Image:         s.opts.ToolchainImage,
		RepoRef:       req.RepoKey,
		Language:      req.Language,
		Caps:          s.opts.Caps,
		StartedAt:     time.Now().UTC(),
		FormatVersion: 1,
	}
	if len(req.Patch) > 0 {
		sum := sha256.Sum256(req.Patch)
		rec.PatchBytes = len(req.Patch)
		rec.PatchSHA256 = hex.EncodeToString(sum[:])
	}
	defer func() {
		if r := recover(); r != nil {
			rec.State = StateFailed
			rec.Error = fmt.Sprintf("stage panic recovered: %v", r)
			s.log.Error(Module, "sandbox_stage_panic", "the sandbox stage panicked and recovered; the fork destroy still ran", "record_id", rec.ID, "panic", fmt.Sprint(r))
			err = fmt.Errorf("sandbox: stage panic: %v", r)
		}
		s.settle(ctx, &rec)
	}()

	enabled, reason, perr := s.Posture(ctx)
	if perr != nil {
		rec.State = StateFailed
		rec.Error = perr.Error()
		return rec, perr
	}
	if !enabled {
		rec.State = StateBypassed
		rec.BypassReason = reason
		s.log.Refuse(Module, "sandbox_run_bypassed", "the sandbox stage is opted out; the candidate run is recorded as bypassed", "record_id", rec.ID, "reason", reason, "run_id", req.RunID)
		return rec, nil
	}
	if s.engine == nil {
		rec.State = StateUnavailable
		rec.UnavailableReason = s.engineUnavailable().Error()
		s.log.Refuse(Module, "sandbox_run_unavailable", "the sandbox engine is not available; the candidate run is recorded as unavailable", "record_id", rec.ID, "reason", rec.UnavailableReason, "run_id", req.RunID)
		return rec, nil
	}
	version, verr := s.engine.Version(ctx)
	if verr != nil {
		rec.State = StateUnavailable
		rec.UnavailableReason = verr.Error()
		s.log.Refuse(Module, "sandbox_run_unavailable", "the sandbox engine did not answer its version probe; the candidate run is recorded as unavailable", "record_id", rec.ID, "reason", rec.UnavailableReason, "run_id", req.RunID)
		return rec, nil
	}
	rec.EngineVersion = version

	if len(req.Patch) > s.opts.MaxPatchBytes {
		rec.State = StateFailed
		rec.Error = fmt.Sprintf("candidate patch is %d bytes, over the configured cap of %d (CRITIC_SANDBOX_MAX_PATCH_BYTES)", len(req.Patch), s.opts.MaxPatchBytes)
		return rec, errors.New("sandbox: " + rec.Error)
	}

	runCtx := ctx
	if s.opts.RunTimeout > 0 {
		var cancel context.CancelFunc
		runCtx, cancel = context.WithTimeout(ctx, s.opts.RunTimeout)
		defer cancel()
	}

	if _, rerr := s.ReapOrphans(runCtx); rerr != nil {
		s.log.Warn(Module, "sandbox_reap_failed", "the orphan reap failed; the run continues and the next run retries", "error", rerr.Error())
	}

	base, berr := s.ensureBase(runCtx, req)
	if berr != nil {
		// A bake that could not run for an environmental
		// reason (docker or the engine binary missing, the
		// engine named but not built) is the record
		// taxonomy's unavailable state, not a stage
		// failure: nothing in the stage broke, the runner
		// is simply not there. Lane D and the doors read
		// these states, so the distinction is load-bearing.
		if errors.Is(berr, ErrUnavailable) || errors.Is(berr, ErrEngineNotBuilt) {
			rec.State = StateUnavailable
			rec.UnavailableReason = berr.Error()
			s.log.Refuse(Module, "sandbox_run_unavailable", "baking the candidate base was not possible on this runner; the candidate run is recorded as unavailable", "record_id", rec.ID, "reason", rec.UnavailableReason, "run_id", req.RunID)
			return rec, nil
		}
		rec.State = StateFailed
		rec.Error = berr.Error()
		return rec, berr
	}
	rec.Image = base.tag
	rec.Language = base.language

	forkName := NamePrefix + "cand-" + forkSuffix()
	env, envNames := filterEnv(req.Env, s.opts.GuestEnvAllow)
	if len(envNames) > 0 {
		s.log.Info(Module, "sandbox_guest_env", "guest environment allowlist applied (names only)", "record_id", rec.ID, "names", strings.Join(envNames, ","))
	}
	spec := CreateSpec{
		Name:    forkName,
		Image:   base.tag,
		Caps:    s.opts.Caps,
		Network: NetworkNone, // terminal: gate runs never have a network
		Env:     env,
	}
	// Reserve the name BEFORE the engine call, same as the
	// bake base: the reaper's window is the gap between the
	// fork existing at the engine and this stage learning
	// the create returned, and only the reservation closes it.
	s.track(forkName, true)
	if cerr := s.engine.ForkSnapshot(runCtx, base.snapshot, spec); cerr != nil {
		s.track(forkName, false)
		rec.State = StateFailed
		rec.Error = "forking the candidate sandbox failed: " + cerr.Error()
		return rec, cerr
	}
	s.log.Info(Module, "sandbox_fork_created", "a candidate fork was created from the baked snapshot", "record_id", rec.ID, "sandbox", forkName, "snapshot", base.snapshot, "run_id", req.RunID)
	defer func() {
		s.track(forkName, false)
		dctx, cancel := context.WithTimeout(context.Background(), time.Minute)
		defer cancel()
		if derr := s.engine.Destroy(dctx, forkName); derr != nil {
			rec.DestroyError = derr.Error()
			s.log.Error(Module, "sandbox_destroy_failed", "destroying a candidate fork failed; the orphan reaper will retry", "sandbox", forkName, "error", derr.Error())
			return
		}
		infos, lerr := s.engine.List(dctx)
		if lerr == nil {
			for _, info := range infos {
				if info.Name == forkName {
					rec.DestroyError = "fork still listed after destroy"
					s.log.Error(Module, "sandbox_destroy_unverified", "a candidate fork is still listed after its destroy", "sandbox", forkName)
				}
			}
		}
	}()

	before, gerr := s.runGates(runCtx, forkName, base.gateSet, env, rec.ID)
	rec.Before = before
	if gerr != nil {
		rec.State = StateFailed
		rec.Error = "running the before gates failed: " + gerr.Error()
		return rec, gerr
	}
	if len(req.Patch) > 0 {
		if aerr := s.applyPatch(runCtx, forkName, req.Patch, env); aerr != nil {
			rec.State = StateFailed
			rec.Error = "the candidate patch did not apply: " + aerr.Error()
			return rec, aerr
		}
		after, gerr := s.runGates(runCtx, forkName, base.gateSet, env, rec.ID)
		rec.After = after
		if gerr != nil {
			rec.State = StateFailed
			rec.Error = "running the after gates failed: " + gerr.Error()
			return rec, gerr
		}
	}
	rec.State = StateCompleted
	s.log.Verdict(Module, "sandbox_gate_run_completed", "a candidate gate run completed", "record_id", rec.ID, "run_id", req.RunID, "engine", rec.Engine, "engine_version", rec.EngineVersion)
	return rec, nil
}

// runGates runs one gate set inside one fork, in order, and
// returns the results. A gate's non-zero exit is data on its
// result; only an engine-level failure returns an error.
func (s *Stage) runGates(ctx context.Context, fork string, set GateSet, env map[string]string, recordID string) ([]GateResult, error) {
	var out []GateResult
	for _, gate := range set.gates() {
		if strings.TrimSpace(gate.cmd) == "" {
			out = append(out, GateResult{Gate: gate.name, Skipped: true})
			s.observe(gate.name, "skipped", 0)
			continue
		}
		res, err := s.engine.Exec(ctx, ExecSpec{
			Sandbox: fork,
			Argv:    []string{"sh", "-c", "cd /workspace && " + gate.cmd},
			Env:     env,
			Timeout: time.Duration(s.opts.Caps.TimeoutSec) * time.Second,
		})
		if err != nil {
			return out, err
		}
		gr := GateResult{
			Gate:       gate.name,
			Command:    gate.cmd,
			ExitCode:   res.ExitCode,
			DurationMS: res.Duration.Milliseconds(),
			OutputTail: Tail(res.Stdout+res.Stderr, s.opts.OutputTailBytes),
			TimedOut:   res.TimedOut,
		}
		out = append(out, gr)
		outcome := "pass"
		if res.TimedOut {
			outcome = "timeout"
		} else if res.ExitCode != 0 {
			outcome = "fail"
		}
		s.observe(gate.name, outcome, res.Duration)
		s.log.Info(Module, "sandbox_gate_completed", "a sandbox gate finished", "record_id", recordID, "sandbox", fork, "gate", gate.name, "exit_code", res.ExitCode, "duration_ms", res.Duration.Milliseconds(), "timed_out", res.TimedOut)
	}
	return out, nil
}

// applyPatch writes the candidate patch into the fork and
// applies it with git apply. The patch travels base64 in an
// exec argument (the seam's only file channel that needs no
// host mount); its size is capped by config before this is
// called.
func (s *Stage) applyPatch(ctx context.Context, fork string, patch []byte, env map[string]string) error {
	encoded := base64.StdEncoding.EncodeToString(patch)
	write := "printf %s '" + encoded + "' | base64 -d > /tmp/ccw-candidate.patch"
	res, err := s.engine.Exec(ctx, ExecSpec{
		Sandbox: fork,
		Argv:    []string{"sh", "-c", write},
		Env:     env,
		Timeout: time.Duration(s.opts.Caps.TimeoutSec) * time.Second,
	})
	if err != nil {
		return err
	}
	if res.ExitCode != 0 {
		return fmt.Errorf("writing the patch into the fork exited %d: %s", res.ExitCode, Tail(res.Stdout+res.Stderr, 512))
	}
	res, err = s.engine.Exec(ctx, ExecSpec{
		Sandbox: fork,
		Argv:    []string{"sh", "-c", "cd /workspace && git apply /tmp/ccw-candidate.patch"},
		Env:     env,
		Timeout: time.Duration(s.opts.Caps.TimeoutSec) * time.Second,
	})
	if err != nil {
		return err
	}
	if res.ExitCode != 0 {
		return fmt.Errorf("git apply exited %d: %s", res.ExitCode, Tail(res.Stdout+res.Stderr, 512))
	}
	return nil
}

// ReapOrphans destroys stage-owned sandboxes no in-flight
// run owns: the leftovers of crashed runs. It never touches
// a name without the stage prefix. It returns how many it
// destroyed.
func (s *Stage) ReapOrphans(ctx context.Context) (int, error) {
	if s.engine == nil {
		return 0, s.engineUnavailable()
	}
	infos, err := s.engine.List(ctx)
	if err != nil {
		return 0, err
	}
	reaped := 0
	for _, info := range infos {
		if !strings.HasPrefix(info.Name, NamePrefix) {
			continue
		}
		if s.isActive(info.Name) {
			continue
		}
		if derr := s.engine.Destroy(ctx, info.Name); derr != nil {
			s.log.Warn(Module, "sandbox_orphan_destroy_failed", "destroying an orphaned stage sandbox failed", "sandbox", info.Name, "error", derr.Error())
			continue
		}
		reaped++
		s.log.Info(Module, "sandbox_orphan_destroyed", "an orphaned stage sandbox was destroyed by the reaper", "sandbox", info.Name)
	}
	if reaped > 0 {
		s.log.Info(Module, "sandbox_orphans_reaped", "the orphan reaper settled", "count", reaped)
	}
	return reaped, nil
}

func (s *Stage) ensureBase(ctx context.Context, req CandidateRequest) (baseState, error) {
	if base, ok := s.cachedBase(req.RepoKey); ok {
		return base, nil
	}
	if strings.TrimSpace(req.RepoDir) == "" {
		return baseState{}, fmt.Errorf("sandbox: repo %s is not baked and no repo directory was supplied to bake from", req.RepoKey)
	}
	if _, err := s.BakeBase(ctx, BakeRequest{RepoKey: req.RepoKey, RepoDir: req.RepoDir, Language: req.Language, Env: req.Env}); err != nil {
		return baseState{}, err
	}
	base, _ := s.cachedBase(req.RepoKey)
	return base, nil
}

func (s *Stage) settle(ctx context.Context, rec *GateRunRecord) {
	rec.FinishedAt = time.Now().UTC()
	if s.records == nil {
		return
	}
	// The save rides a background context: the caller's run
	// context may already be spent when the record settles,
	// and losing the record to a dead context would lose
	// the provenance the stage exists to keep.
	sctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	if _, err := s.records.Save(sctx, *rec); err != nil {
		s.log.Warn(Module, "sandbox_record_save_failed", "storing a gate-run record failed; the run's caller still holds the record", "record_id", rec.ID, "error", err.Error())
	}
}

func (s *Stage) observe(gate, outcome string, elapsed time.Duration) {
	if s.observer != nil {
		s.observer.ObserveSandboxGate(s.engineName(), gate, outcome, elapsed)
	}
}

// EngineName reports the name of the engine the stage was
// built with ("" when no engine could be built). The doors
// surface it on the stage state view.
func (s *Stage) EngineName() string { return s.engineName() }

// EngineVersion probes the built engine for its version. It
// returns the stage's unavailable error when no engine could
// be built, and the engine's own error when the probe fails.
func (s *Stage) EngineVersion(ctx context.Context) (string, error) {
	if s.engine == nil {
		return "", s.engineUnavailable()
	}
	return s.engine.Version(ctx)
}

func (s *Stage) engineName() string {
	if s.engine == nil {
		return ""
	}
	return s.engine.Name()
}

func (s *Stage) engineUnavailable() error {
	if s.engineErr != nil {
		return s.engineErr
	}
	return fmt.Errorf("%w: no engine is configured", ErrUnavailable)
}

func (s *Stage) bakeLock(repoKey string) *sync.Mutex {
	s.mu.Lock()
	defer s.mu.Unlock()
	lock, ok := s.baking[repoKey]
	if !ok {
		lock = &sync.Mutex{}
		s.baking[repoKey] = lock
	}
	return lock
}

func (s *Stage) cachedBase(repoKey string) (baseState, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	base, ok := s.bases[repoKey]
	return base, ok
}

func (s *Stage) track(name string, on bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if on {
		s.active[name] = true
	} else {
		delete(s.active, name)
	}
}

func (s *Stage) isActive(name string) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.active[name]
}

// shortKey reduces a repo key to a short stable token for
// image and sandbox names.
func shortKey(repoKey string) string {
	sum := sha256.Sum256([]byte(repoKey))
	return hex.EncodeToString(sum[:6])
}

// forkSuffix mints the unique tail of a candidate fork name
// from the shared ID minter's random suffix.
func forkSuffix() string {
	id := idgen.NewPrefixedID("cand")
	parts := strings.Split(id, "-")
	return parts[len(parts)-1]
}
