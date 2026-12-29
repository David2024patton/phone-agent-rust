package main

import (
	"criticworkbench/internal/packroute"
)

// Pack pipeline door adapters (Lane D, pack-fed program,
// 2026-12-09): the app satisfies packroute.Host with the
// doors it already exposes for the other admin door
// families (RequireAdmin, Log, Config, LogActivity), and
// the doors themselves are built lazily, the calibration
// doors' way.

func (a *app) packPipelineDoors() *packroute.Service {
	if a.packr == nil {
		a.packr = packroute.New(a)
	}
	return a.packr
}
