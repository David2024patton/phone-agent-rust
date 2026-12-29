package main

// Account doors wiring (modularity lane, Lane 8, Critic 8):
// the app aggregate satisfies the acctdoors.Host interface
// through the accessors here, and the doors are built over
// the app on first use so direct test constructions of the
// app carry the module too.

import (
	"context"
	"errors"
	"strings"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/auth"
	"criticworkbench/internal/grants"
	"criticworkbench/internal/limit"
	"criticworkbench/internal/mailer"
	"criticworkbench/internal/persist"
	"criticworkbench/internal/surrealdb"
)

// Auth returns the auth store.
func (a *app) Auth() *auth.Store { return a.auth }

// Mailer returns the boot mailer (the code mailer).
func (a *app) Mailer() mailer.Mailer { return a.mailer }

// Grants returns the AlphaFlux grant checker.
func (a *app) Grants() grants.Checker { return a.grants }

// LoginLimiter returns the password login attempt budget.
func (a *app) LoginLimiter() *limit.Limiter { return a.loginLimiter }

// acctDoors returns the account doors module, built over the
// app on first use. The build runs under acctOnce: concurrent
// first callers all wait for the one build and all receive
// the same fully initialized service.
func (a *app) acctDoors() *acctdoors.Service {
	a.acctOnce.Do(func() {
		a.acct = acctdoors.New(a)
	})
	return a.acct
}

// logActivity records one entry in a user's activity log
// through the account module (the helper every surface
// shares; activity.go's contract: it never fails the
// caller's action).
func (a *app) logActivity(userID, kind, detail string) {
	a.acctDoors().LogActivity(userID, kind, detail)
}

// profiles returns the profile and avatar service through
// the account module.
func (a *app) profiles() *acctdoors.ProfileService {
	return a.acctDoors().Profiles()
}

// profileForRead, websitesFor, mePayload, and
// userWebsiteLimit are the account module's helpers under
// the names the not-yet-moved dashboard door already uses.
func (a *app) profileForRead(user auth.User) (acctdoors.Profile, error) {
	return a.acctDoors().ProfileForRead(user)
}

func (a *app) websitesFor(userID string) []acctdoors.WebsiteEntry {
	return a.acctDoors().WebsitesFor(userID)
}

func (a *app) mePayload(user auth.User, p acctdoors.Profile) map[string]any {
	return a.acctDoors().MePayload(user, p)
}

func (a *app) userWebsiteLimit(u auth.User) int {
	return a.acctDoors().UserWebsiteLimit(u)
}

// errPeopleNoStore marks "no workbench database is
// configured" for the directory and graph reads.
var errPeopleNoStore = errors.New("people: no workbench database configured")

// directoryClient builds the workbench database client from
// config, the gate runner's pattern (surrealdb.New does not
// dial, so a client per read is cheap and keeps no stale
// state). It returns errPeopleNoStore when no database is
// configured.
func (a *app) DirectoryClient() (persist.RecordStore, error) {
	if strings.TrimSpace(a.cfg.SurrealURL) == "" || strings.TrimSpace(a.cfg.SurrealUser) == "" {
		return nil, errPeopleNoStore
	}
	return surrealdb.New(a.cfg.SurrealURL, a.cfg.SurrealNS, a.cfg.SurrealDB, a.cfg.SurrealUser, a.cfg.SurrealPass, a.log)
}

// buildPeople assembles the people directory through the
// account module, under the name the graph door uses.
func (a *app) BuildPeople(caller auth.User) ([]acctdoors.PersonEntry, error) {
	return a.acctDoors().BuildPeople(caller)
}

// codeMailer returns the account module's code mailer.
func (a *app) codeMailer() mailer.Mailer {
	return a.acctDoors().CodeMailer()
}

// issueAndSendCode mints and sends a sign-in code through
// the account module, under the name the mail settings door
// uses.
func (a *app) issueAndSendCode(ctx context.Context, email, purpose string) bool {
	return a.acctDoors().IssueAndSendCode(ctx, email, purpose)
}

// checkWebsiteLimit resolves a source against the website
// cap through the account module, under the name the run
// doors use.
func (a *app) checkWebsiteLimit(u auth.User, rawSource string) (string, bool) {
	return a.acctDoors().CheckWebsiteLimit(u, rawSource)
}

// Activity kinds the run and upload doors record, aliased
// from the account module that owns the log.
const (
	ActivitySignup        = acctdoors.ActivitySignup
	ActivityLogin         = acctdoors.ActivityLogin
	ActivityRunCreated    = acctdoors.ActivityRunCreated
	ActivityUploadCreated = acctdoors.ActivityUploadCreated
	ActivityGateVerdict   = acctdoors.ActivityGateVerdict
	ActivityWebsiteAdded  = acctdoors.ActivityWebsiteAdded
	ActivityAvatarSet     = acctdoors.ActivityAvatarSet
	ActivitySecretSet     = acctdoors.ActivitySecretSet
)

// trackWebsiteUse registers a source's domain and counts
// the use through the account module.
func (a *app) trackWebsiteUse(u auth.User, rawSource string, isUpload bool) {
	a.acctDoors().TrackWebsiteUse(u, rawSource, isUpload)
}
