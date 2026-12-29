package calib

import (
	"sync"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/surrealdb"
)

// The package-wide calibration store, attached once at
// boot the way the judge shelf store is. The doors and
// Lane D read it through Store(); tests swap it through
// SetStore.
var state struct {
	sync.RWMutex
	store *CalibStore
}

// Store returns the attached calibration store, or nil
// when no database was configured at boot.
func Store() *CalibStore {
	state.RLock()
	defer state.RUnlock()
	return state.store
}

// SetStore swaps the package-wide calibration store. It is
// the boot wiring's setter and the tests' seam.
func SetStore(s *CalibStore) {
	state.Lock()
	defer state.Unlock()
	state.store = s
}

// Attach builds the calibration store from the deployment
// config, once at boot. Without a database the store stays
// nil and the doors report the gate unconfigured; the app
// boots and serves everything else unchanged.
func Attach(cfg config.Config, log *diag.Logger) {
	if log == nil {
		log = diag.Discard("calib")
	}
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("calib", "calibration_store_off", "no database is configured for the calibration gate; the calibration doors report unconfigured and no verdict can be stored")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("calib", "calibration_store_off", "the calibration store could not be built; the calibration doors report unconfigured", "error", err.Error())
		return
	}
	SetStore(NewCalibStore(client, log))
}
