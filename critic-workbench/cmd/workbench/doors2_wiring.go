package main

// Upload, dashboard, and survey wiring (modularity lane,
// Lane 8, Critic 8): the app aggregate satisfies the three
// modules' Host interfaces through the accessors here, and
// the modules are built over the app on first use.

import (
	"context"
	"net/http"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/dashdoors"
	"criticworkbench/internal/export"
	"criticworkbench/internal/pagination"
	"criticworkbench/internal/relmap"
	"criticworkbench/internal/runexec"
	"criticworkbench/internal/staging"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surveysvc"
	"criticworkbench/internal/uploaddoors"
)

// Uploads returns the upload staging service.
func (a *app) Uploads() *staging.Service { return a.uploads }

// RunGate starts an upload's gate run through the run core.
func (a *app) RunGate(ctx context.Context, owner, uploadID string) {
	a.runExec().RunGate(ctx, owner, uploadID)
}

// CheckWebsiteLimit reports a user's website limit refusal
// through the account module.
func (a *app) CheckWebsiteLimit(user auth.User, rawSource string) (string, bool) {
	return a.checkWebsiteLimit(user, rawSource)
}

// PanelConfigured reports whether the panel can call its
// judge, through the run core's seam.
func (a *app) PanelConfigured(cfg config.Config) bool { return runexec.PanelConfigured(cfg) }

// RepoAPIBase returns the GitHub API base the fetch path
// uses.
func (a *app) RepoAPIBase() string { return runexec.RepoAPIBase }

// RenderRelationSection renders a survey's relation
// section through the precheck path.
func (a *app) RenderRelationSection(sv *relmap.Survey) string {
	return runexec.RenderRelationSection(sv)
}

// ShortSHA shortens a commit SHA through the diff path.
func (a *app) ShortSHA(sha string) string { return runexec.ShortSHA(sha) }

// ReportForRun builds a run's export report through the
// shared report builder.
func (a *app) ReportForRun(run store.Run) export.Report { return a.runExec().ReportForRun(run) }

// TrackWebsiteUse records website use through the account
// module.
func (a *app) TrackWebsiteUse(user auth.User, rawSource string, isUpload bool) {
	a.trackWebsiteUse(user, rawSource, isUpload)
}

// UserWebsiteLimit returns a user's website limit through
// the account module.
func (a *app) UserWebsiteLimit(user auth.User) int { return a.userWebsiteLimit(user) }

// ParseListPage reads a list page request through the
// pagination module.
func (a *app) ParseListPage(w http.ResponseWriter, r *http.Request) (pagination.ListPage, bool) {
	return pagination.ParseListPage(a.log, w, r)
}

// ProfileForRead reads a profile through the account
// module.
func (a *app) ProfileForRead(user auth.User) (acctdoors.Profile, error) {
	return a.profileForRead(user)
}

// WebsitesFor lists a user's websites through the account
// module.
func (a *app) WebsitesFor(userID string) []acctdoors.WebsiteEntry { return a.websitesFor(userID) }

// MePayload builds the caller's payload through the
// account module.
func (a *app) MePayload(user auth.User, p acctdoors.Profile) map[string]any {
	return a.mePayload(user, p)
}

// ActivityFor lists a user's activity through the account
// module.
func (a *app) ActivityFor(userID string, limit int) []acctdoors.ActivityEntry {
	return acctdoors.UserData.ActivityFor(userID, limit)
}

// AppAuthForRepo resolves a repo's app auth header through
// the fetch path.
func (a *app) AppAuthForRepo(ctx context.Context, wbOwner, owner, repo string) string {
	return a.runExec().AppAuthForRepo(ctx, wbOwner, owner, repo)
}

// MarkStage records a run stage transition through the run
// core.
func (a *app) MarkStage(owner, runID, id, status, detail string) {
	a.runExec().MarkStage(owner, runID, id, status, detail)
}

// GitHubTokenFor reads a user's stored GitHub token through
// the settings module.
func (a *app) GitHubTokenFor(ctx context.Context, userID string) (string, bool) {
	return a.settingsDoors().GitHubTokenFor(ctx, userID)
}

// GitHubAuthHeader builds a user's GitHub auth header
// through the settings module.
func (a *app) GitHubAuthHeader(ctx context.Context, userID string) string {
	return a.settingsDoors().GitHubAuthHeader(ctx, userID)
}

// uploadDoors returns the upload doors module, built over
// the app on first use.
func (a *app) uploadDoors() *uploaddoors.Service {
	if a.upld == nil {
		a.upld = uploaddoors.New(a)
	}
	return a.upld
}

// dashDoors returns the dashboard door module, built over
// the app on first use.
func (a *app) dashDoors() *dashdoors.Service {
	if a.dashd == nil {
		a.dashd = dashdoors.New(a)
	}
	return a.dashd
}

// surveySvc returns the repo survey module, built over the
// app on first use.
func (a *app) surveySvc() *surveysvc.Service {
	if a.survey == nil {
		a.survey = surveysvc.New(a, a.surveyCache)
	}
	return a.survey
}

// surveyBackend resolves the survey store through the
// survey module, under the name the survey tests use.
func (a *app) surveyBackend() *surveysvc.SurveyStore { return a.surveySvc().Backend() }

// surveyForRun reads a run's survey through the survey
// module, under the name the run core uses.
func (a *app) surveyForRun(ctx context.Context, owner, repoKey, commitSHA string, allowWrite bool, build func() (*relmap.Survey, error)) (*relmap.Survey, bool, error) {
	return a.surveySvc().SurveyForRun(ctx, owner, repoKey, commitSHA, allowWrite, build)
}
