package repostate

import (
	"sync"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/surrealdb"
)

// The package-wide repo state wiring, attached once at
// boot the way the pack pipeline switch is
// (internal/packroute): the switch, the state store, and
// the config they resolve against. The doors, the dispatch
// adapter, and the close path read them through AttachedSwitch(),
// States(), and Config(); tests swap them through SetStore.
var state struct {
	sync.RWMutex
	sw     *Switch
	states *StateStore
	cfg    config.Config
}

// AttachedSwitch returns the attached incremental checking switch.
// It is never nil after Attach or SetStore: an unconfigured
// switch reads as the config layer over the default
// posture.
func AttachedSwitch() *Switch {
	state.RLock()
	defer state.RUnlock()
	return state.sw
}

// States returns the attached state store, or a store whose
// Configured reports false when no database was configured
// at boot.
func States() *StateStore {
	state.RLock()
	defer state.RUnlock()
	return state.states
}

// Config returns the config captured at Attach, for the
// doors' posture view.
func Config() config.Config {
	state.RLock()
	defer state.RUnlock()
	return state.cfg
}

// SetStore swaps the package-wide switch, state store, and
// config. It is the boot wiring's setter and the tests'
// seam.
func SetStore(sw *Switch, states *StateStore, cfg config.Config) {
	state.Lock()
	defer state.Unlock()
	state.sw = sw
	state.states = states
	state.cfg = cfg
}

// Attach builds the switch and the state store from the
// deployment config, once at boot. Without a database both
// stay unconfigured: reads report the config layer over the
// default posture, the state doors report unconfigured, the
// dispatch's state seam refuses repo runs plainly (the pack
// path already refuses without a database at the judge
// shelf, earlier in the same Prepare), and the app boots
// and serves everything else unchanged.
func Attach(cfg config.Config, log *diag.Logger) {
	if log == nil {
		log = diag.Discard(Module)
	}
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn(Module, "repo_state_store_off", "no database is configured for the repo state store; incremental checking cannot persist and the posture is the config layer over the default (on)")
		SetStore(NewSwitch(nil, log), NewStateStore(nil, log), cfg)
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error(Module, "repo_state_store_off", "the repo state store could not be built; incremental checking cannot persist", "error", err.Error())
		SetStore(NewSwitch(nil, log), NewStateStore(nil, log), cfg)
		return
	}
	SetStore(NewSwitch(client, log), NewStateStore(client, log), cfg)
	log.Verdict(Module, "repo_state_on", "repo state store is wired", "enabled_default", cfg.IncrementalCheckingEnabled, "brief_budget_bytes", cfg.RepoBriefBudgetBytes)
}
