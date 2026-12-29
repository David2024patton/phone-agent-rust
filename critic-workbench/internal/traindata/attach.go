package traindata

import (
	"sync"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/surrealdb"
)

// The package-wide export switch and config, attached once
// at boot the way the pack pipeline switch is
// (internal/packroute). The doors read them through Store()
// and Config(); the run-close trigger reads them through
// attachedState(); tests swap them through SetStore.
var state struct {
	sync.RWMutex
	sw  *Switch
	cfg config.Config
	log *diag.Logger
	set bool
}

// Store returns the attached export switch, or nil when no
// Attach or SetStore has run. A nil switch reads as the
// config layer alone.
func Store() *Switch {
	state.RLock()
	defer state.RUnlock()
	return state.sw
}

// Config returns the config captured at Attach, for the
// doors' posture view.
func Config() config.Config {
	state.RLock()
	defer state.RUnlock()
	return state.cfg
}

// SetStore swaps the package-wide switch and its config. It
// is the boot wiring's setter and the tests' seam.
func SetStore(sw *Switch, cfg config.Config) {
	state.Lock()
	defer state.Unlock()
	state.sw = sw
	state.cfg = cfg
	if state.log == nil {
		state.log = diag.Discard(Module)
	}
	state.set = true
}

// Attach builds the export switch from the deployment
// config, once at boot. Without a database the switch stays
// unconfigured: reads report the config layer over the
// default posture, the opt-out door refuses writes plainly,
// and the app boots and serves everything else unchanged.
func Attach(cfg config.Config, log *diag.Logger) {
	if log == nil {
		log = diag.Discard(Module)
	}
	state.Lock()
	state.log = log
	state.Unlock()
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn(Module, "train_export_store_off", "no database is configured for the train export switch; the stored opt-out cannot persist and the posture is the config layer over the default (on)")
		SetStore(NewSwitch(nil, log), cfg)
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error(Module, "train_export_store_off", "the train export switch store could not be built; the stored opt-out cannot persist", "error", err.Error())
		SetStore(NewSwitch(nil, log), cfg)
		return
	}
	SetStore(NewSwitch(client, log), cfg)
	log.Verdict(Module, "train_export_on", "train export switch is wired", "enabled_default", cfg.TrainExportEnabled)
}
