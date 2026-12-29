package main

// Walk, learnings/outcomes, and queue doors wiring
// (modularity lane, Lane 8, Critic 8): the app aggregate
// satisfies the three modules' Host interfaces through the
// accessors here, and the doors are built over the app on
// first use.

import (
	"context"
	"net/http"

	"criticworkbench/internal/export"
	"criticworkbench/internal/ghapp"
	"criticworkbench/internal/ghdoors"
	"criticworkbench/internal/ghinstall"
	"criticworkbench/internal/learnings"
	"criticworkbench/internal/learnoutdoors"
	"criticworkbench/internal/outcomes"
	"criticworkbench/internal/prpending"
	"criticworkbench/internal/queue"
	"criticworkbench/internal/queuedoors"
	"criticworkbench/internal/relmap"
	"criticworkbench/internal/ruleengine"
	"criticworkbench/internal/runexec"
	"criticworkbench/internal/store"
	"criticworkbench/internal/walk"
	"criticworkbench/internal/walkdoors"
)

// LookupRun is the run lookup door helper the walk and
// outcomes doors share: it answers the 404 itself.
func (a *app) LookupRun(w http.ResponseWriter, r *http.Request) (store.Run, string, bool) {
	return a.runExec().LookupRun(w, r)
}

// Walker returns the walker sidecar client.
func (a *app) Walker() *walk.Client { return a.walker }

// Learnings returns the per-repo learnings store.
func (a *app) Learnings() *learnings.Store { return a.learnings }

// Outcomes returns the run outcomes store, building it on
// first use the way the outcomes door always did when a
// direct construction left it unwired.
func (a *app) Outcomes() *outcomes.Store {
	if a.outcomes == nil {
		a.outcomes = outcomes.NewStore(a.log)
	}
	return a.outcomes
}

// ParseGitHubRepoRef parses a GitHub repo reference through
// the fetch path's parser.
func (a *app) ParseGitHubRepoRef(rawURL string) (string, string, string, bool) {
	return runexec.ParseGitHubRepoRef(rawURL)
}

// RepoKeyForSource derives the repo key for a run source
// through the run core.
func (a *app) RepoKeyForSource(source string) string { return runexec.RepoKeyForSource(source) }

// StorePanelRunShots registers a walk's screenshots with
// the run core's per-run registry.
func (a *app) StorePanelRunShots(runID string, shots []walk.Shot) {
	a.runExec().StorePanelRunShots(runID, shots)
}

// PanelRunRelMap reads a run's relational map from the run
// core's per-run registry.
func (a *app) PanelRunRelMap(runID string) (*relmap.RelMap, bool) {
	return a.runExec().PanelRunRelMap(runID)
}

// StashEngineHTTPCapture holds a walk's header capture for
// the rule engine precheck.
func (a *app) StashEngineHTTPCapture(runID string, captures []walk.PageCapture, targetURLs ...string) *ruleengine.HTTPCapture {
	return a.runExec().StashEngineHTTPCapture(runID, captures, targetURLs...)
}

// NoteEngineDispute records an engine dispute note through
// the engine learning path.
func (a *app) NoteEngineDispute(owner, runID string, rec outcomes.Record) {
	a.runExec().NoteEngineDispute(owner, runID, rec)
}

// PRPending returns the pending pull request registry.
func (a *app) PRPending() *prpending.Store { return a.prpending }

// QueueSeen returns the review queue seen stamp registry.
func (a *app) QueueSeen() *queue.SeenStore { return a.queueSeen }

// PendingSource returns the queue's pending source test
// seam, or nil for the registry adapter.
func (a *app) PendingSource() queuedoors.PendingSource { return a.pendingSrc }

// StartRunDiff starts a diff run through the run core.
func (a *app) StartRunDiff(owner, sourceType, source, userID string, prNumber int, baseRef, headRef, model, thinking string) (store.Run, error) {
	return a.runExec().StartRunDiff(owner, sourceType, source, userID, prNumber, baseRef, headRef, model, thinking)
}

// AssembleReport assembles a run's export report through
// the GitHub module's results path.
func (a *app) AssembleReport(run store.Run) export.Report { return a.ghDoors().AssembleReport(run) }

// GHApp returns the server's GitHub App minter.
func (a *app) GHApp() *ghapp.Minter { return a.ghapp }

// ResultsGHApp returns the results GitHub App minter.
func (a *app) ResultsGHApp() *ghapp.Minter { return a.resultsGhapp }

// GHInstall returns the installation registry.
func (a *app) GHInstall() *ghinstall.Store { return a.ghinstall }

// ghDoors returns the GitHub doors module, built over the
// app on first use.
func (a *app) ghDoors() *ghdoors.Service {
	if a.ghd == nil {
		a.ghd = ghdoors.New(a)
	}
	return a.ghd
}

// ViewRun renders a run's wire view through the run core.
func (a *app) ViewRun(run store.Run) any { return a.runExec().ViewRun(run) }

// DiffStartRefusal classifies a diff start refusal
// through the run core that owns the sentinel set.
func (a *app) DiffStartRefusal(err error) int {
	return a.runExec().DiffStartRefusal(err)
}

// walkDoors returns the walk doors module, built over the
// app on first use.
func (a *app) walkDoors() *walkdoors.Service {
	if a.walkd == nil {
		a.walkd = walkdoors.New(a, a.shots)
	}
	return a.walkd
}

// learnOutDoors returns the learnings and outcomes doors
// module, built over the app on first use.
func (a *app) learnOutDoors() *learnoutdoors.Service {
	if a.learnd == nil {
		a.learnd = learnoutdoors.New(a)
	}
	return a.learnd
}

// queueDoors returns the review queue doors module, built
// over the app on first use.
func (a *app) queueDoors() *queuedoors.Service {
	if a.queued == nil {
		a.queued = queuedoors.New(a)
	}
	return a.queued
}

// learningsFor reads an owner's learnings for a repo
// through the learnings module, under the name the run
// core uses.
func (a *app) learningsFor(owner, repoKey string) []learnings.Record {
	return a.learnOutDoors().LearningsFor(owner, repoKey)
}

// learningsSectionFor renders the learnings prompt section
// through the learnings module.
func (a *app) learningsSectionFor(owner, sourceType, source, companionType, companionSource string) string {
	return a.learnOutDoors().LearningsSectionFor(owner, sourceType, source, companionType, companionSource)
}

// walkFactsForExport reads a run's walk facts for export
// through the walk module.
func (a *app) walkFactsForExport(ctx context.Context, owner, runID string) (export.WalkFacts, bool, error) {
	return a.walkDoors().WalkFactsForExport(ctx, owner, runID)
}
