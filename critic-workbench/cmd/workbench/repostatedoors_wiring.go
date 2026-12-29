package main

import (
	"criticworkbench/internal/repostate"
)

// Repo state door adapters (Wave 2 Lanes K and L,
// 2026-12-09): the app satisfies repostate.Host with the
// doors it already exposes for the other admin door
// families (RequireAdmin, Log, Config, LogActivity), and
// the doors themselves are built lazily, the pack pipeline
// doors' way.

func (a *app) repoStateDoors() *repostate.Doors {
	if a.repost == nil {
		a.repost = repostate.NewDoors(a)
	}
	return a.repost
}
