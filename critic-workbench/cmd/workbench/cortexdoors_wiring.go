package main

// Cortex doors wiring (modularity lane, Lane 8, Critic 8):
// the app aggregate satisfies the cortexdoors.Host interface
// through the accessors here, and the doors are built over
// the app on first use.

import (
	"criticworkbench/internal/cortexclient"
	"criticworkbench/internal/cortexdoors"
)

// Cortex returns the Cortex API client.
func (a *app) Cortex() *cortexclient.Client { return a.cortex }

// ErrPeopleNoStore returns the no-database marker the
// directory reads refuse with.
func (a *app) ErrPeopleNoStore() error { return errPeopleNoStore }

// cortexDoors returns the Cortex doors module, built over
// the app on first use.
func (a *app) cortexDoors() *cortexdoors.Service {
	if a.ctxd == nil {
		a.ctxd = cortexdoors.New(a)
	}
	return a.ctxd
}
