package packroute

import (
	"sync"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/surrealdb"
)

// The package-wide pipeline switch, attached once at boot
// the way the judge shelf store is (internal/judgefit). The
// doors and the run path read it through Store(); tests swap
// it through SetStore.
var state struct {
	sync.RWMutex
	sw  *Switch
	cfg config.Config
}

// Store returns the attached pipeline switch, or nil when no
// database was configured at boot. A nil switch reads as the
// config layer alone: the stored layer simply does not
// exist yet.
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
}

// Attach builds the pipeline switch from the deployment
// config, once at boot. Without a database the switch stays
// unconfigured: reads report the config layer over the
// default posture, the opt-out door refuses writes plainly,
// and the app boots and serves everything else unchanged.
func Attach(cfg config.Config, log *diag.Logger) {
	if log == nil {
		log = diag.Discard(Module)
	}
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn(Module, "pack_pipeline_store_off", "no database is configured for the pack pipeline switch; the stored opt-out cannot persist and the posture is the config layer over the default (on)")
		SetStore(NewSwitch(nil, log), cfg)
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error(Module, "pack_pipeline_store_off", "the pack pipeline switch store could not be built; the stored opt-out cannot persist", "error", err.Error())
		SetStore(NewSwitch(nil, log), cfg)
		return
	}
	SetStore(NewSwitch(client, log), cfg)
	log.Verdict(Module, "pack_pipeline_on", "pack pipeline switch is wired", "enabled_default", cfg.PackPipelineEnabled)
}
