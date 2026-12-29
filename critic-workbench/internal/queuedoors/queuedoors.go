package queuedoors

// queuedoors is the review queue doors module (modularity
// lane, Lane 8, Critic 8): the queue read door, the queue
// start door, and the seen stamp door, split out of the
// flat workbench package behind the Host interface below.

import (
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/export"
	"criticworkbench/internal/prpending"
	"criticworkbench/internal/queue"
	"criticworkbench/internal/store"
)

// Host is the narrow slice of the workbench the queue
// doors need: request authentication, the diagnostic
// logger, the config, activity logging, the run store, the
// pending registry and seen store, the pending source test
// seam, and the run core's diff start, report assembly,
// and run view.
type Host interface {
	AuthenticateUser(r *http.Request) (auth.User, error)
	Log() *diag.Logger
	Config() config.Config
	LogActivity(userID, kind, detail string)
	Runs() *store.Memory
	PRPending() *prpending.Store
	QueueSeen() *queue.SeenStore
	PendingSource() PendingSource
	StartRunDiff(owner, sourceType, source, userID string, prNumber int, baseRef, headRef, model, thinking string) (store.Run, error)
	AssembleReport(run store.Run) export.Report
	ViewRun(run store.Run) any
	RepoKeyForSource(source string) string
	DiffStartRefusal(err error) int
}

// Service is the review queue doors module.
type Service struct {
	host Host
}

// New builds the module over its host.
func New(host Host) *Service {
	return &Service{host: host}
}
