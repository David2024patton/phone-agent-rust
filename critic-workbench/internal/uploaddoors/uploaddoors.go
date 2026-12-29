package uploaddoors

// uploaddoors is the upload doors module (modularity lane,
// Lane 8, Critic 8): the upload create, list, get, and
// submit doors and the MCP upload gate start, split out of
// the flat workbench package behind the Host interface
// below.

import (
	"context"
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/pagination"
	"criticworkbench/internal/staging"
	"criticworkbench/internal/store"
)

// Host is the narrow slice of the workbench the upload
// doors need: request authentication, the diagnostic
// logger, the config, the upload staging service, the run
// store, activity logging, the website limit pair from the
// account module, the list pagination reader, and the run
// core's gate starter.
type Host interface {
	AuthenticateUser(r *http.Request) (auth.User, error)
	Log() *diag.Logger
	Config() config.Config
	Uploads() *staging.Service
	Runs() *store.Memory
	LogActivity(userID, kind, detail string)
	CheckWebsiteLimit(user auth.User, rawSource string) (string, bool)
	TrackWebsiteUse(user auth.User, rawSource string, isUpload bool)
	UserWebsiteLimit(user auth.User) int
	ParseListPage(w http.ResponseWriter, r *http.Request) (pagination.ListPage, bool)
	RunGate(ctx context.Context, owner, uploadID string)
	PanelConfigured(cfg config.Config) bool
}

// Service is the upload doors module.
type Service struct {
	host Host
}

// New builds the module over its host.
func New(host Host) *Service {
	return &Service{host: host}
}
