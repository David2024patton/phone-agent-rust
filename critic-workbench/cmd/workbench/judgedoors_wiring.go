package main

// Judge doors wiring (modularity lane, Lane 8, Critic 8):
// the app aggregate satisfies the judgedoors.Host interface,
// the doors are built over the app on first use, and the
// route resolution plumbing that dispatch shares with the
// doors lives here until the run execution core moves to
// its own module.

import (
	"context"
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/judgedoors"
	"criticworkbench/internal/judgeroute"
)

// AuthenticateUser is the request authentication the doors
// share with the MCP door (it is the app method of the same
// name in main.go, exported for the module hosts).
func (a *app) AuthenticateUser(r *http.Request) (auth.User, error) {
	return a.authenticateUser(r)
}

// LogActivity records one entry in the caller's activity
// log (activity.go), exported for the module hosts.
func (a *app) LogActivity(userID, kind, detail string) {
	a.logActivity(userID, kind, detail)
}

// currentJudgeRoute reads the switch position in force
// through the run core.
func (a *app) currentJudgeRoute(ctx context.Context) judgeroute.Route {
	return a.runExec().CurrentJudgeRoute(ctx)
}

// judgeDoors returns the judge doors module, built over the
// app on first use.
func (a *app) judgeDoors() *judgedoors.Service {
	if a.judge == nil {
		a.judge = judgedoors.New(a)
	}
	return a.judge
}
