package main

// Pack doors wiring (pack-fed program Lane B, 2026-12-09):
// the app aggregate satisfies the packbuild.Host interface
// through the accessors the sibling wiring files already
// provide (RequireAdmin and LogActivity from the judge and
// debug doors wiring, Log from the debug doors wiring,
// Config from the engine doors wiring, Metrics from the
// runexec wiring), and the doors are built over the app on
// first use so direct test constructions of the app carry
// the module too. The pack doors run their own RequireAdmin
// inside the handlers (the packbuild.Host shape), so the
// routes register unwrapped, like the account doors.

import (
	"criticworkbench/internal/packbuild"
)

// packDoors returns the pack doors module, built over the
// app on first use.
func (a *app) packDoors() *packbuild.Service {
	if a.packd == nil {
		a.packd = packbuild.New(a)
	}
	return a.packd
}
