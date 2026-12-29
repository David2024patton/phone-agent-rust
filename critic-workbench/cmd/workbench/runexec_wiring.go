package main

// Run execution wiring (modularity lane, Lane 8, Critic 8):
// the app aggregate satisfies the runexec.Host interface
// through the accessors here, and the engine is built in
// buildServer and stored on the app.

import (
	"context"
	"criticworkbench/internal/export"
	"criticworkbench/internal/ghreview"
	"criticworkbench/internal/idempotency"
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/learnings"
	"criticworkbench/internal/metrics"
	"criticworkbench/internal/relmap"
	"criticworkbench/internal/rulebook"
	"criticworkbench/internal/ruleengine"
	"criticworkbench/internal/runexec"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surveysvc"
	"time"
)

// Rulebook returns the critic rulebook.
func (a *app) Rulebook() *rulebook.Rulebook { return a.rulebook }

// RuleEngine returns the rule engine bridge.
func (a *app) RuleEngine() *ruleengine.Bridge { return a.engine }

// EngineSnapshots returns the engine snapshot store.
func (a *app) EngineSnapshots() *ruleengine.SnapshotStore { return a.engineSnapshots }

// Metrics returns the telemetry exporter.
func (a *app) Metrics() *metrics.Exporter { return a.metrics }

// Idem returns the idempotency store.
func (a *app) Idem() *idempotency.Store { return a.idem }

// Uploads is declared with the upload doors wiring.

// ObserveCallMetric records one judge call on the
// telemetry exporter.
func (a *app) ObserveCallMetric(route, model, outcome string, elapsed time.Duration) {
	a.observeCallMetric(route, model, outcome, elapsed)
}

// The run core's sibling behaviors, each served by the
// module that owns it: the run core names the behavior,
// never the sibling service.

// MiMoKey resolves the stored MiMo API key through the
// settings doors.
func (a *app) MiMoKey(ctx context.Context) (string, bool) {
	return a.settingsDoors().MiMoKey(ctx)
}

// GitHubTokenFor and GitHubAuthHeader already stand on
// the app in doors2_wiring.go with these exact shapes
// (they serve the survey and walk hosts), delegating to
// the settings doors the same way; the run core's Host
// is satisfied by those standing methods.

// DoWalk runs the live walk for one URL run through the
// walk doors.
func (a *app) DoWalk(owner, runID, rawURL string) {
	a.walkDoors().DoWalk(owner, runID, rawURL)
}

// WalkFactsForExport reads a run's walk facts through the
// walk doors.
func (a *app) WalkFactsForExport(ctx context.Context, owner, runID string) (export.WalkFacts, bool, error) {
	return a.walkDoors().WalkFactsForExport(ctx, owner, runID)
}

// SurveyForRun reads or builds a repo's survey through
// the survey module.
func (a *app) SurveyForRun(ctx context.Context, owner, repoKey, commitSHA string, allowWrite bool, build func() (*relmap.Survey, error)) (*relmap.Survey, bool, error) {
	return a.surveySvc().SurveyForRun(ctx, owner, repoKey, commitSHA, allowWrite, build)
}

// BuildSurvey builds a repo's survey through the survey
// module's build seam.
func (a *app) BuildSurvey(owner, userID, repoSource, commitSHA string) (*relmap.Survey, error) {
	return surveysvc.SurveyBuildSurvey(a.surveySvc(), owner, userID, repoSource, commitSHA)
}

// SurveySection renders a run's survey section through
// the survey module.
func (a *app) SurveySection(owner, userID, runID, repoSource string) string {
	return a.surveySvc().SurveySection(owner, userID, runID, repoSource)
}

// MarkBaselineStage names a run's baseline stage through
// the survey module.
func (a *app) MarkBaselineStage(owner, runID string) {
	a.surveySvc().MarkBaselineStage(owner, runID)
}

// StampBaselineIfClean stamps a clean run's baseline
// through the survey module.
func (a *app) StampBaselineIfClean(owner, runID string) {
	a.surveySvc().StampBaselineIfClean(owner, runID)
}

// LearningsFor reads an owner's learnings for one repo
// through the learnings doors.
func (a *app) LearningsFor(owner, repoKey string) []learnings.Record {
	return a.learnOutDoors().LearningsFor(owner, repoKey)
}

// LearningsSectionFor renders a run's learnings section
// through the learnings doors.
func (a *app) LearningsSectionFor(owner, sourceType, source, companionType, companionSource string) string {
	return a.learnOutDoors().LearningsSectionFor(owner, sourceType, source, companionType, companionSource)
}

// AssembleReport already stands on the app in
// doors_wiring.go with this exact shape, delegating to
// the GitHub doors the same way; it satisfies the run
// core's Host as it stands.

// PostReviewForPendingRun posts a diff run's review
// through the GitHub doors.
func (a *app) PostReviewForPendingRun(ctx context.Context, pendingID, runID, summary string, comments []ghreview.ReviewComment) error {
	return a.ghDoors().PostReviewForPendingRun(ctx, pendingID, runID, summary, comments)
}

// FileRunResults files a finished run's results through
// the GitHub doors.
func (a *app) FileRunResults(owner, runID string) {
	a.ghDoors().FileRunResults(owner, runID)
}

// JudgeRouteInputs assembles the judge route resolution
// inputs through the run core.
func (a *app) JudgeRouteInputs(ctx context.Context) judgeroute.Inputs {
	return a.runExec().JudgeRouteInputs(ctx)
}

// finishRunPanelWithContent finishes a run's panel through
// the run core with caller-supplied content.
func (a *app) finishRunPanelWithContent(owner, runID, content string) (store.Run, []int, error) {
	return a.runExec().FinishRunPanelWithContent(owner, runID, content)
}

// emailRunResult sends the results email through the run
// core.
func (a *app) emailRunResult(owner, runID string) {
	a.runExec().EmailRunResult(owner, runID)
}

// extraResultRecipients reads the stored extra recipients
// list through the run core.
func (a *app) extraResultRecipients(ctx context.Context) []string {
	return a.runExec().ExtraResultRecipients(ctx)
}

// metaForRun builds the report metadata for a run through
// the run core.
func (a *app) metaForRun(run store.Run) export.Meta {
	return a.runExec().MetaForRun(run)
}

// preflightRun runs the preflight guard through the run
// core.
func (a *app) preflightRun(owner, sourceType, source, companionType, companionSource string) error {
	return a.runExec().PreflightRun(owner, sourceType, source, companionType, companionSource)
}

// noteServerRouteFallback emits the fallback diag line
// through the run core.
func (a *app) noteServerRouteFallback(ctx context.Context, owner, userID string) {
	a.runExec().NoteServerRouteFallback(ctx, owner, userID)
}

// startRun starts a run through the run core (the MCP
// identity tests drive this seam's exact shape).
func (a *app) startRun(owner, sourceType, source, userID, sourcePath, model, thinking string) (store.Run, error) {
	return a.runExec().StartRun(owner, sourceType, source, userID, sourcePath, model, thinking)
}

// runExec returns the run execution engine, building it
// over the app on first use for direct test constructions
// (buildServer builds it eagerly).
func (a *app) runExec() *runexec.Engine {
	if a.rex == nil {
		a.rex = runexec.New(a, a.cfg, a.log, a.runs, a.hub)
		a.rex.AttachJudgeProbe()
		a.rex.AttachPackPipeline()
	}
	return a.rex
}
