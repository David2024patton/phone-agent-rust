package main

import (
	"criticworkbench/internal/judgefit"
)

// Judge fit door adapters (Lane A, pack-fed program,
// 2026-12-09): the app satisfies judgefit.Host with the
// doors it already exposes for the other admin door
// families (RequireAdmin, Log, Config, LogActivity) plus
// the one new seam below, and the doors themselves are
// built lazily, the judgeDoors way.

// ObserveFitMetric feeds one judge fit or drift outcome to
// the app's metrics exporter (judge_fit_runs_total). It is
// nil-safe on every layer: a boot without telemetry simply
// drops the observation, like observeCallMetric.
func (a *app) ObserveFitMetric(judge, outcome string) {
	if a == nil || a.metrics == nil {
		return
	}
	a.metrics.ObserveFit(judge, outcome)
}

func (a *app) judgeFitDoors() *judgefit.Service {
	if a.jfit == nil {
		a.jfit = judgefit.New(a)
	}
	return a.jfit
}
