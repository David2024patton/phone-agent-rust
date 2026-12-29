package main

// Engine doors wiring (modularity lane, Lane 8, Critic 8):
// the app aggregate satisfies the enginedoors.Host interface
// through the accessors here, and the doors are built over
// the app on first use so direct test constructions of the
// app carry the module too.

import (
	"criticworkbench/internal/config"
	"criticworkbench/internal/enginedoors"
	"criticworkbench/internal/ruleengine"
	"criticworkbench/internal/store"
)

// Config returns the server config.
func (a *app) Config() config.Config { return a.cfg }

// Engine returns the rule engine bridge, or nil when the
// engine never loaded on this server.
func (a *app) Engine() *ruleengine.Bridge { return a.engine }

// Runs returns the run store.
func (a *app) Runs() *store.Memory { return a.runs }

// engineDoors returns the engine doors module, built over
// the app on first use.
func (a *app) engineDoors() *enginedoors.Service {
	if a.eng == nil {
		a.eng = enginedoors.New(a)
	}
	return a.eng
}
