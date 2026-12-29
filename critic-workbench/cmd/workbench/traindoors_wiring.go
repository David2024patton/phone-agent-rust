package main

import (
	"criticworkbench/internal/traindata"
)

// Train export door adapters (Wave 2 Lane H, 2026-12-09):
// the app satisfies traindata.Host with the doors it already
// exposes for the other admin door families (RequireAdmin,
// Log, Config, LogActivity), and the doors themselves are
// built lazily, the pack pipeline doors' way. Building them
// also installs the metrics observer the export module
// reports sweep counts through, so the module's Attach in
// main.go never has to know about the app.

func (a *app) trainExportDoors() *traindata.Service {
	if a.traind == nil {
		traindata.SetObserver(trainObserver{a: a})
		a.traind = traindata.New(a)
	}
	return a.traind
}

// trainObserver adapts the app's metrics exporter to the
// export module's Observer seam.
type trainObserver struct{ a *app }

func (o trainObserver) ObserveTrainExport(outcome string, count int) {
	if o.a == nil || o.a.metrics == nil {
		return
	}
	o.a.metrics.ObserveTrainExport(outcome, count)
}
