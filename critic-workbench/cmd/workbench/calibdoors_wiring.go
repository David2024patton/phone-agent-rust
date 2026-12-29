package main

import (
	"criticworkbench/internal/calib"
)

// Calibration door adapters (Lane C, pack-fed program,
// 2026-12-09): the app satisfies calib.Host with the doors
// it already exposes for the other admin door families
// (RequireAdmin, Log, Config, LogActivity) plus the one
// new seam below, and the doors themselves are built
// lazily, the judge fit doors' way.

// ObserveCalibMetric feeds one calibration outcome to the
// app's metrics exporter (pack_calibration_runs_total). It
// is nil-safe on every layer: a boot without telemetry
// simply drops the observation, like ObserveFitMetric.
func (a *app) ObserveCalibMetric(judge, outcome string) {
	if a == nil || a.metrics == nil {
		return
	}
	a.metrics.ObserveCalib(judge, outcome)
}

func (a *app) calibDoors() *calib.Service {
	if a.cald == nil {
		a.cald = calib.New(a)
	}
	return a.cald
}
