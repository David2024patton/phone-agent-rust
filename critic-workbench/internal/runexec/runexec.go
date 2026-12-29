package runexec

// runexec is the run execution module (modularity lane,
// Lane 8, Critic 8): the run core that used to be the bulk
// of the flat workbench package. It owns run creation and
// the diff start paths, the panel execution (the former
// executeRunCriticsOpts, now broken into named steps in
// runs_api.go), retries and their probe and recovery, the
// watchdog, finish-panel, the gate runner, prechecks and
// preflight, provider resolution, the run logs doors, the
// result email path, and the per-run registries the panel
// keeps (budgets, languages, relational maps, section
// labels, screenshots, settings). The module sits behind
// the Host interface below: everything it needs from the
// wiring shell and the sibling door modules comes through
// it, and the shell satisfies it with the app aggregate.

import (
	"context"
	"errors"
	"net/http"
	"sync"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/cortexclient"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/export"
	"criticworkbench/internal/ghapp"
	"criticworkbench/internal/ghdoors"
	"criticworkbench/internal/ghinstall"
	"criticworkbench/internal/ghreview"
	"criticworkbench/internal/idempotency"
	"criticworkbench/internal/learnings"
	"criticworkbench/internal/learnoutdoors"
	"criticworkbench/internal/logstore"
	"criticworkbench/internal/mailer"
	"criticworkbench/internal/metrics"
	"criticworkbench/internal/outcomes"
	"criticworkbench/internal/progress"
	"criticworkbench/internal/prpending"
	"criticworkbench/internal/relmap"
	"criticworkbench/internal/rulebook"
	"criticworkbench/internal/ruleengine"
	"criticworkbench/internal/settingsdoors"
	"criticworkbench/internal/staging"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surveysvc"
	"criticworkbench/internal/walk"
	"criticworkbench/internal/walkdoors"
)

// Host is the narrow slice of the workbench the run core
// needs: the shared stores and clients the shell owns, and
// the narrow behaviors it calls on the sibling door modules
// (the settings doors' credential reads, the walk doors'
// walk and facts, the survey module's survey and baseline
// stamps, the learnings reads, and the GitHub doors' report
// assembly, review posting, and results filing). The run
// core depends on those behaviors only, never on the
// sibling services themselves.
type Host interface {
	Auth() *auth.Store
	AuthenticateUser(r *http.Request) (auth.User, error)
	LogActivity(userID, kind, detail string)
	Uploads() *staging.Service
	Cortex() *cortexclient.Client
	Mailer() mailer.Mailer
	Rulebook() *rulebook.Rulebook
	RuleEngine() *ruleengine.Bridge
	EngineSnapshots() *ruleengine.SnapshotStore
	Metrics() *metrics.Exporter
	Idem() *idempotency.Store
	PRPending() *prpending.Store
	GHInstall() *ghinstall.Store
	GHApp() *ghapp.Minter
	ObserveCallMetric(route, model, outcome string, elapsed time.Duration)
	CodeMailer() mailer.Mailer
	CheckWebsiteLimit(user auth.User, rawSource string) (string, bool)
	UserWebsiteLimit(user auth.User) int
	TrackWebsiteUse(user auth.User, rawSource string, isUpload bool)
	Outcomes() *outcomes.Store
	ResultsGHApp() *ghapp.Minter
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	// The settings doors' credential reads.
	MiMoKey(ctx context.Context) (string, bool)
	GitHubTokenFor(ctx context.Context, userID string) (string, bool)
	GitHubAuthHeader(ctx context.Context, userID string) string
	// The walk doors' walk and export facts.
	DoWalk(owner, runID, rawURL string)
	WalkFactsForExport(ctx context.Context, owner, runID string) (export.WalkFacts, bool, error)
	// The survey module's survey, build, section, and
	// baseline stamps.
	SurveyForRun(ctx context.Context, owner, repoKey, commitSHA string, allowWrite bool, build func() (*relmap.Survey, error)) (*relmap.Survey, bool, error)
	BuildSurvey(owner, userID, repoSource, commitSHA string) (*relmap.Survey, error)
	SurveySection(owner, userID, runID, repoSource string) string
	MarkBaselineStage(owner, runID string)
	StampBaselineIfClean(owner, runID string)
	// The learnings reads.
	LearningsFor(owner, repoKey string) []learnings.Record
	LearningsSectionFor(owner, sourceType, source, companionType, companionSource string) string
	// The GitHub doors' report assembly, review posting,
	// and results filing.
	AssembleReport(run store.Run) export.Report
	PostReviewForPendingRun(ctx context.Context, pendingID, runID, summary string, comments []ghreview.ReviewComment) error
	FileRunResults(owner, runID string)
}

// Engine is the run execution module. It carries the run
// state the wiring shell used to hold: the local panel
// serialization and thrash guard state, the active run
// cancels, the local panel slots, the relaunch registry
// and its seams, the failure lock registry, the gate store,
// the engine precheck and run read seams, and the per-run
// registries the panel keeps.

// nilHost is the zero Host: every door reads as unwired.
// Bare engines built as literals in tests carry no host;
// the h accessor substitutes nilHost so those engines
// degrade exactly the way a bare app literal did before
// the move, instead of panicking on a nil interface.
// Production always wires the real host through New.
type nilHost struct{}

func (nilHost) Auth() *auth.Store { return nil }
func (nilHost) AuthenticateUser(r *http.Request) (auth.User, error) {
	return auth.User{}, errNoHost
}
func (nilHost) LogActivity(userID, kind, detail string) {}
func (nilHost) Uploads() *staging.Service               { return nil }
func (nilHost) Cortex() *cortexclient.Client            { return nil }
func (nilHost) Mailer() mailer.Mailer                   { return nil }
func (nilHost) Rulebook() *rulebook.Rulebook            { return nil }
func (nilHost) RuleEngine() *ruleengine.Bridge          { return nil }
func (nilHost) EngineSnapshots() *ruleengine.SnapshotStore {
	return nil
}
func (nilHost) Metrics() *metrics.Exporter  { return nil }
func (nilHost) Idem() *idempotency.Store    { return nil }
func (nilHost) PRPending() *prpending.Store { return nil }
func (nilHost) GHInstall() *ghinstall.Store { return nil }
func (nilHost) GHApp() *ghapp.Minter        { return nil }
func (nilHost) ObserveCallMetric(route, model, outcome string, elapsed time.Duration) {
}
func (nilHost) CodeMailer() mailer.Mailer { return nil }
func (nilHost) CheckWebsiteLimit(user auth.User, rawSource string) (string, bool) {
	return "", false
}
func (nilHost) UserWebsiteLimit(user auth.User) int { return 0 }
func (nilHost) TrackWebsiteUse(user auth.User, rawSource string, isUpload bool) {
}
func (nilHost) Outcomes() *outcomes.Store   { return nil }
func (nilHost) ResultsGHApp() *ghapp.Minter { return nil }
func (nilHost) RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool) {
	return auth.User{}, false
}

// The zero host's sibling behaviors present the sibling
// services exactly as an unwired caller held them before
// the behaviors were named: a nil service, whose methods
// resolve the module store singletons or no-op by their
// own nil-receiver design.
func (nilHost) MiMoKey(ctx context.Context) (string, bool) {
	var s *settingsdoors.Service
	return s.MiMoKey(ctx)
}
func (nilHost) GitHubTokenFor(ctx context.Context, userID string) (string, bool) {
	var s *settingsdoors.Service
	return s.GitHubTokenFor(ctx, userID)
}
func (nilHost) GitHubAuthHeader(ctx context.Context, userID string) string {
	var s *settingsdoors.Service
	return s.GitHubAuthHeader(ctx, userID)
}
func (nilHost) DoWalk(owner, runID, rawURL string) {
	var s *walkdoors.Service
	s.DoWalk(owner, runID, rawURL)
}
func (nilHost) WalkFactsForExport(ctx context.Context, owner, runID string) (export.WalkFacts, bool, error) {
	var s *walkdoors.Service
	return s.WalkFactsForExport(ctx, owner, runID)
}
func (nilHost) SurveyForRun(ctx context.Context, owner, repoKey, commitSHA string, allowWrite bool, build func() (*relmap.Survey, error)) (*relmap.Survey, bool, error) {
	var s *surveysvc.Service
	return s.SurveyForRun(ctx, owner, repoKey, commitSHA, allowWrite, build)
}
func (nilHost) BuildSurvey(owner, userID, repoSource, commitSHA string) (*relmap.Survey, error) {
	var s *surveysvc.Service
	return surveysvc.SurveyBuildSurvey(s, owner, userID, repoSource, commitSHA)
}
func (nilHost) SurveySection(owner, userID, runID, repoSource string) string {
	var s *surveysvc.Service
	return s.SurveySection(owner, userID, runID, repoSource)
}
func (nilHost) MarkBaselineStage(owner, runID string) {
	var s *surveysvc.Service
	s.MarkBaselineStage(owner, runID)
}
func (nilHost) StampBaselineIfClean(owner, runID string) {
	var s *surveysvc.Service
	s.StampBaselineIfClean(owner, runID)
}
func (nilHost) LearningsFor(owner, repoKey string) []learnings.Record {
	var s *learnoutdoors.Service
	return s.LearningsFor(owner, repoKey)
}
func (nilHost) LearningsSectionFor(owner, sourceType, source, companionType, companionSource string) string {
	var s *learnoutdoors.Service
	return s.LearningsSectionFor(owner, sourceType, source, companionType, companionSource)
}
func (nilHost) AssembleReport(run store.Run) export.Report {
	var s *ghdoors.Service
	return s.AssembleReport(run)
}
func (nilHost) PostReviewForPendingRun(ctx context.Context, pendingID, runID, summary string, comments []ghreview.ReviewComment) error {
	var s *ghdoors.Service
	return s.PostReviewForPendingRun(ctx, pendingID, runID, summary, comments)
}
func (nilHost) FileRunResults(owner, runID string) {
	var s *ghdoors.Service
	s.FileRunResults(owner, runID)
}

// engineSurveyHost is the survey module's host over one
// engine: the same delegations the wiring shell's adapter
// makes over the app, so a bare engine's survey section
// reads the engine's own store, logger, and config.
type engineSurveyHost struct{ e *Engine }

func (h engineSurveyHost) Log() *diag.Logger     { return h.e.log }
func (h engineSurveyHost) Config() config.Config { return h.e.cfg }
func (h engineSurveyHost) Runs() *store.Memory   { return h.e.runs }
func (h engineSurveyHost) AppAuthForRepo(ctx context.Context, wbOwner, owner, repo string) string {
	return h.e.AppAuthForRepo(ctx, wbOwner, owner, repo)
}
func (h engineSurveyHost) MarkStage(owner, runID, id, status, detail string) {
	h.e.MarkStage(owner, runID, id, status, detail)
}
func (h engineSurveyHost) ParseGitHubRepoRef(rawURL string) (string, string, string, bool) {
	return ParseGitHubRepoRef(rawURL)
}
func (h engineSurveyHost) RepoKeyForSource(source string) string {
	return RepoKeyForSource(source)
}

// The bare engine this host serves presents no settings
// service, so no stored GitHub credential resolves through
// its survey: the pre-move bare app read none either.
func (h engineSurveyHost) GitHubTokenFor(ctx context.Context, userID string) (string, bool) {
	return "", false
}
func (h engineSurveyHost) GitHubAuthHeader(ctx context.Context, userID string) string {
	return ""
}
func (h engineSurveyHost) RepoAPIBase() string { return RepoAPIBase }
func (h engineSurveyHost) RenderRelationSection(sv *relmap.Survey) string {
	return RenderRelationSection(sv)
}
func (h engineSurveyHost) ShortSHA(sha string) string { return ShortSHA(sha) }
func (h engineSurveyHost) ReportForRun(run store.Run) export.Report {
	return h.e.ReportForRun(run)
}

// bareHost is the host a bare engine literal presents:
// nilHost everywhere except the survey behaviors, which
// are served by a survey service built over the engine
// itself.
type bareHost struct {
	nilHost
	e *Engine
}

func (b bareHost) surveySvc() *surveysvc.Service {
	return surveysvc.New(engineSurveyHost{e: b.e}, nil)
}

func (b bareHost) SurveyForRun(ctx context.Context, owner, repoKey, commitSHA string, allowWrite bool, build func() (*relmap.Survey, error)) (*relmap.Survey, bool, error) {
	return b.surveySvc().SurveyForRun(ctx, owner, repoKey, commitSHA, allowWrite, build)
}
func (b bareHost) BuildSurvey(owner, userID, repoSource, commitSHA string) (*relmap.Survey, error) {
	return surveysvc.SurveyBuildSurvey(b.surveySvc(), owner, userID, repoSource, commitSHA)
}
func (b bareHost) SurveySection(owner, userID, runID, repoSource string) string {
	return b.surveySvc().SurveySection(owner, userID, runID, repoSource)
}
func (b bareHost) MarkBaselineStage(owner, runID string) {
	b.surveySvc().MarkBaselineStage(owner, runID)
}
func (b bareHost) StampBaselineIfClean(owner, runID string) {
	b.surveySvc().StampBaselineIfClean(owner, runID)
}

// errNoHost is the refusal a bare engine gives an
// authentication attempt: no account directory is wired.
var errNoHost = errors.New("runexec: no host wired")

// h returns the wired host, or the zero nilHost when the
// engine was built as a bare literal.
func (e *Engine) h() Host {
	if e.host == nil {
		return bareHost{e: e}
	}
	return e.host
}

type Engine struct {
	host Host
	cfg  config.Config
	log  *diag.Logger
	runs *store.Memory
	hub  *progress.Hub

	localPanelMu    sync.Mutex
	localThrashMu   sync.Mutex
	localThrash     map[string]localThrashMark
	localStopMu     sync.Mutex
	localStops      map[string]int
	activeRunMu     sync.Mutex
	activeCancels   map[string]runCancelEntry
	localPanelSlots map[string]localPanelSlotEntry
	launchMu        sync.Mutex
	launches        map[string]runLaunch

	launchAttempt      func(owner, runID, sourceType, source, userID string, critics []int)
	probeJudge         func(ctx context.Context, userID string, run store.Run) judgeProbeOutcome
	launchBootRecovery func()
	retrySleep         func(time.Duration)
	probeNow           func() time.Time
	execSettled        func(owner, runID string, attempt int)

	failureLocks           runFailureLocks
	deleteRunFindings      func(owner, runID string, critic int) (int, error)
	clearCriticFindings    func(owner, runID string, critic int) error
	recordRunDrops         func(owner, runID string, drops map[string]int) error
	beginRunAttempt        func(owner, runID string, number int, at time.Time) (store.Run, error)
	restampRunAttemptStart func(owner, runID string, number int, at time.Time) error
	stampRunMode           func(owner, runID string, mode string) error
	writeRunDropCount      func(owner, runID, reason string, n int) error
	writeRunDropFailures   func(owner, runID string, shares map[int]int) error
	writeRunCoverage       func(owner, runID string, entries []store.CoverageEntry) error
	writeRunRetryPending   func(owner, runID string, pending bool) (store.Run, error)
	surveys                surveySource
	gateStore              gateRunStore
	// packPipe is the Lane D pack pipeline seam, installed
	// by AttachPackPipeline at the boot shell's construction
	// sites. Nil on a bare engine: its runs take the legacy
	// path unstamped, the pre-lane behavior.
	packPipe       packPipeline
	enginePrecheck func(ctx context.Context, owner, runID, sourceType, snapshotSource string, stillCurrent func() bool) (string, int, bool)
	readRun        func(purpose, owner, id string) (store.Run, error)
	runLogs        *logstore.Store

	panelRunBudgets         sync.Map
	panelRunLanguages       sync.Map
	panelRunRelMaps         sync.Map
	panelSectionLabels      sync.Map
	panelRunShots           sync.Map
	panelRunSettingsByRun   sync.Map
	engineHTTPCaptures      sync.Map
	precheckArtifactsByRepo sync.Map
}

// New builds the run core over its host, with the default
// seams in force: the panel runner builder, the gate
// promoter builder, and the crosscheck, each replaceable
// by tests through the Set seam methods below.
func New(host Host, cfg config.Config, log *diag.Logger, runs *store.Memory, hub *progress.Hub) *Engine {
	// The run log store (Wave 2 Lane J, 2026-12-09) is
	// built by its own module's attach from the same
	// config. An unknown backend value is the one attach
	// error: config validation refuses it at boot, and
	// here it is named at Error while the returned
	// memory-only store keeps the engine serving.
	runLogs, rlErr := logstore.Attach(cfg, log)
	if rlErr != nil && log != nil {
		log.Error("workbench", "run_log_backend_refused", "the configured run log backend is not one the store knows; run logs live in memory only until the config is fixed", "error", rlErr.Error())
	}
	if runLogs != nil {
		// The metrics exporter is attached after the
		// engine is built, so the observation reads the
		// host's exporter lazily at save time, the
		// AttachPackPipeline shape.
		runLogs.SetObserver(func(backend, outcome string) {
			if m := host.Metrics(); m != nil {
				m.ObserveRunLogSave(backend, outcome)
			}
		})
	}
	e := &Engine{
		host:            host,
		cfg:             cfg,
		log:             log,
		runs:            runs,
		hub:             hub,
		localThrash:     map[string]localThrashMark{},
		localStops:      map[string]int{},
		activeCancels:   map[string]runCancelEntry{},
		localPanelSlots: map[string]localPanelSlotEntry{},
		launches:        map[string]runLaunch{},
		runLogs:         runLogs,
	}
	e.launchBootRecovery = func() { go e.RecoverPendingRetries() }
	// A host that wants the engine back (the test stub
	// host, which builds its module adapters over the
	// engine) binds here; the production app aggregate
	// does not, it builds its services itself.
	if b, ok := host.(interface{ BindEngine(*Engine) }); ok {
		b.BindEngine(e)
	}
	return e
}

// AttachJudgeProbe installs the production judge probe:
// the retry path probes the run's judge endpoint before
// relaunching a failed attempt. It is wired by the boot
// shell only; a bare engine (direct test constructions)
// carries no probe and its retries launch unprobed, the
// pre-move behavior of a bare app literal.
func (e *Engine) AttachJudgeProbe() {
	e.probeJudge = e.probeJudgeEndpoint
}

// Config returns the engine's config.
func (e *Engine) Config() config.Config { return e.cfg }

// Log returns the engine's diagnostic logger.
func (e *Engine) Log() *diag.Logger { return e.log }

// Runs returns the run store.
func (e *Engine) Runs() *store.Memory { return e.runs }

// RunLogs returns the run log store the engine owns
// (internal/logstore, Wave 2 Lane J).
func (e *Engine) RunLogs() *logstore.Store { return e.runLogs }

// LaunchBootRecovery runs the boot recovery launch seam
// when one is wired.
func (e *Engine) LaunchBootRecovery() {
	if e.launchBootRecovery != nil {
		e.launchBootRecovery()
	}
}

// StorePanelRunShots registers a walk's screenshots in the
// per-run registry the panel reads.
func (e *Engine) StorePanelRunShots(runID string, shots []walk.Shot) {
	e.panelRunShots.Store(runID, shots)
}

// PanelRunRelMap reads a run's relational map from the
// per-run registry.
func (e *Engine) PanelRunRelMap(runID string) (*relmap.RelMap, bool) {
	v, ok := e.panelRunRelMaps.Load(runID)
	if !ok {
		return nil, false
	}
	rm, _ := v.(*relmap.RelMap)
	return rm, rm != nil
}

// StashEngineHTTPCapture holds a walk's header capture for
// the rule engine precheck.
func (e *Engine) StashEngineHTTPCapture(runID string, captures []walk.PageCapture, targetURLs ...string) *ruleengine.HTTPCapture {
	return e.stashEngineHTTPCapture(runID, captures, targetURLs...)
}

// DiffStartRefusal classifies a diff start refusal: 400
// for a caller-fixable refusal, 429 for the quota, 0 for
// anything else.
func (e *Engine) DiffStartRefusal(err error) int {
	switch {
	case errors.Is(err, ErrRunDiffExclusive), errors.Is(err, ErrRunDiffRefs), errors.Is(err, ErrRunDiffRepo), errors.Is(err, ErrRunDiffCompanion), errors.Is(err, ErrRunSourceType), errors.Is(err, ErrRunSourceEmpty), errors.Is(err, ErrRunSourceInvalid), errors.Is(err, ErrRunModel), errors.Is(err, ErrRunThinking):
		return http.StatusBadRequest
	case errors.Is(err, ErrRunQuotaExceeded):
		return http.StatusTooManyRequests
	}
	return 0
}

// ProbeJudgeWired reports whether the judge health probe
// seam is wired (it always is after New; the wiring test
// pins that the boot path builds the engine through New).
func (e *Engine) ProbeJudgeWired() bool { return e.probeJudge != nil }

// BootRecoveryWired reports whether the boot recovery
// launch seam is wired.
func (e *Engine) BootRecoveryWired() bool { return e.launchBootRecovery != nil }
