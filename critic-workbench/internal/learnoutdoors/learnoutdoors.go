package learnoutdoors

// learnoutdoors is the learnings and outcomes doors module
// (modularity lane, Lane 8, Critic 8): the per-repo
// learnings doors and section rendering, and the run
// outcomes doors, split out of the flat workbench package
// behind the Host interface below.

import (
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/learnings"
	"criticworkbench/internal/outcomes"
	"criticworkbench/internal/store"
)

// Host is the narrow slice of the workbench these doors
// need: request authentication, the diagnostic logger, the
// config, the run store, the learnings and outcomes
// stores, the run lookup door helper, and the engine
// dispute note the outcome door records.
type Host interface {
	AuthenticateUser(r *http.Request) (auth.User, error)
	Log() *diag.Logger
	Config() config.Config
	Runs() *store.Memory
	Learnings() *learnings.Store
	Outcomes() *outcomes.Store
	LookupRun(w http.ResponseWriter, r *http.Request) (store.Run, string, bool)
	NoteEngineDispute(owner, runID string, rec outcomes.Record)
	ParseGitHubRepoRef(rawURL string) (string, string, string, bool)
	RepoKeyForSource(source string) string
}

// Service is the learnings and outcomes doors module.
type Service struct {
	host Host
}

// New builds the module over its host.
func New(host Host) *Service {
	return &Service{host: host}
}
