package main

// Sandbox doors wiring (Lane F, 2026-12-09): the app
// aggregate satisfies the sandboxdoors.Host interface (the
// RequireAdmin, LogActivity, Log, and Config methods already
// exist for the other doors modules), the doors are built
// over the app on first use, and the metrics adapter that
// feeds the sandbox gate histogram is installed here so the
// stage Attach in main.go never has to know about the app.

import (
	"time"

	"criticworkbench/internal/sandboxdoors"
)

// sandboxDoors returns the sandbox doors module, built over
// the app on first use. Building it also installs the
// metrics observer the boot-wired stage reports gate timings
// through.
func (a *app) sandboxDoors() *sandboxdoors.Service {
	if a.sbxd == nil {
		sandboxdoors.SetObserver(sandboxObserver{a: a})
		a.sbxd = sandboxdoors.New(a)
	}
	return a.sbxd
}

// sandboxObserver adapts the app's metrics exporter to the
// sandbox stage's Observer seam.
type sandboxObserver struct{ a *app }

func (o sandboxObserver) ObserveSandboxGate(engine, gate, outcome string, elapsed time.Duration) {
	o.a.observeSandboxGateMetric(engine, gate, outcome, elapsed)
}

// observeSandboxGateMetric records one sandbox gate execution
// on the metrics histogram when the export is live. Nil-safe
// on every layer, like observeCallMetric.
func (a *app) observeSandboxGateMetric(engine, gate, outcome string, elapsed time.Duration) {
	if a == nil || a.metrics == nil {
		return
	}
	a.metrics.ObserveSandboxGate(engine, gate, outcome, elapsed)
}
