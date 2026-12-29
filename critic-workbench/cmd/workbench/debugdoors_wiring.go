package main

// Host accessors for the debug doors module (modularity
// lane, Lane 8, Critic 8): the app aggregate satisfies the
// debugdoors.Host interface, and the doors are built over
// the app on first use so direct test constructions of the
// app carry the module too.

import (
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/debugdoors"
	"criticworkbench/internal/diag"
)

// Log returns the app's diagnostic logger.
func (a *app) Log() *diag.Logger { return a.log }

// LogFor returns the per-request diagnostic logger.
func (a *app) LogFor(r *http.Request) *diag.Logger { return a.logFor(r) }

// RequireAdmin is the admin gate the admin doors share.
func (a *app) RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool) {
	return a.requireAdmin(w, r)
}

// debugDoors returns the debug doors module, built over the
// app on first use.
func (a *app) debugDoors() *debugdoors.Service {
	if a.dbg == nil {
		a.dbg = debugdoors.New(a)
	}
	return a.dbg
}
