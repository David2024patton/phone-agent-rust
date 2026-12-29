package judgefit

import (
	"sync"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/surrealdb"
)

// The package-wide shelf store, attached once at boot the
// way the judge route store is (internal/judgedoors). The
// doors and Lane D read it through Store(); tests swap it
// through SetStore.
var state struct {
	sync.RWMutex
	store *ShelfStore
}

// Store returns the attached shelf store, or nil when no
// database was configured at boot.
func Store() *ShelfStore {
	state.RLock()
	defer state.RUnlock()
	return state.store
}

// SetStore swaps the package-wide shelf store. It is the
// boot wiring's setter and the tests' seam.
func SetStore(s *ShelfStore) {
	state.Lock()
	defer state.Unlock()
	state.store = s
}

// Attach builds the shelf store from the deployment
// config, once at boot. Without a database the store stays
// nil and the doors report the shelf unconfigured; the app
// boots and serves everything else unchanged.
func Attach(cfg config.Config, log *diag.Logger) {
	if log == nil {
		log = diag.Discard("judgefit")
	}
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("judgefit", "judge_fit_store_off", "no database is configured for the judge shelf; the judge fit doors report unconfigured and no fit can be stored")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("judgefit", "judge_fit_store_off", "the judge shelf store could not be built; the judge fit doors report unconfigured", "error", err.Error())
		return
	}
	SetStore(NewShelfStore(client, log))
}
