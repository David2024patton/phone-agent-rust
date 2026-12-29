package logstore

import (
	"errors"
	"fmt"
	"strings"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/surrealdb"
)

// ErrUnknownBackend is the named refusal for a run log
// backend value the switch does not know. Config
// validation refuses the same value at boot; Attach
// returns it on any construction path that skipped
// validation, so an unknown value can never quietly
// become some other backend.
var ErrUnknownBackend = errors.New("logstore: unknown run log backend")

// Attach builds the run log store from the deployment
// config, once at boot (the judgefit.Attach shape). The
// backend switch:
//
//   - "surreal" (the shipped default): when no database
//     is configured, the store is memory-only, exactly the
//     pre-lane posture; when the database client cannot be
//     built, the pre-lane Error line names it and the
//     store is memory-only. The store still reports its
//     backend as "surreal", chosen but unavailable.
//   - "files": the durable layer writes under config's
//     RunLogDir; a directory that cannot be built degrades
//     the same named way.
//   - "memory": no durable layer, by name.
//
// An unknown value returns a memory-only store AND
// ErrUnknownBackend: the store stays usable so the caller
// can log the refusal and keep serving, and the error is
// the caller's to surface, never swallowed here.
func Attach(cfg config.Config, log *diag.Logger) (*Store, error) {
	if log == nil {
		log = diag.Discard("logstore")
	}
	budget := DefaultBudgetBytes
	if cfg.RunLogBudgetBytes > 0 {
		budget = cfg.RunLogBudgetBytes
	}
	name := strings.ToLower(strings.TrimSpace(cfg.RunLogBackend))
	switch name {
	case BackendSurreal:
		s := NewStoreWithBackend(log, budget, nil, BackendSurreal)
		if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
			return s, nil
		}
		client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
		if err != nil {
			log.Error("workbench", "run_logs_persistence_unavailable", "run logs client could not be built; keeping logs in memory only", "error", err.Error())
			return s, nil
		}
		s.backend = NewSurrealBackend(client)
		return s, nil
	case BackendFiles:
		backend, err := NewFileBackend(cfg.RunLogDir)
		if err != nil {
			log.Error("workbench", "run_logs_persistence_unavailable", "run log files backend could not be built; keeping logs in memory only", "error", err.Error())
			return NewStoreWithBackend(log, budget, nil, BackendFiles), nil
		}
		return NewStoreWithBackend(log, budget, backend, BackendFiles), nil
	case BackendMemory, "":
		// An empty value on a hand-built config is the
		// zero posture: memory only, named as such. Config
		// loaded through Defaults always carries "surreal".
		// Attach emits nothing on the success paths: the
		// pre-lane attach was silent unless the database
		// client could not be built, and the store's
		// posture stays readable through Backend and
		// DurableConfigured.
		return NewStore(log, budget), nil
	default:
		return NewStore(log, budget), fmt.Errorf("%w: %q, must be surreal, files, or memory", ErrUnknownBackend, cfg.RunLogBackend)
	}
}
