package ghdoors

// ghdoors is the GitHub doors module (modularity lane,
// Lane 8, Critic 8): the GitHub App installation doors, the
// webhook receiver, the pending review poster, and the
// results filing path, split out of the flat workbench
// package behind the Host interface below.

import (
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/export"
	"criticworkbench/internal/ghapp"
	"criticworkbench/internal/ghinstall"
	"criticworkbench/internal/prpending"
	"criticworkbench/internal/store"
)

// Host is the narrow slice of the workbench the GitHub
// doors need: request authentication, the diagnostic
// logger, the config, the two GitHub App minters, the
// installation registry, the pending registry, the run
// store, and the shared report builder.
type Host interface {
	AuthenticateUser(r *http.Request) (auth.User, error)
	Log() *diag.Logger
	Config() config.Config
	GHApp() *ghapp.Minter
	ResultsGHApp() *ghapp.Minter
	GHInstall() *ghinstall.Store
	PRPending() *prpending.Store
	Runs() *store.Memory
	ReportForRun(run store.Run) export.Report
}

// Service is the GitHub doors module.
type Service struct {
	host Host
}

// New builds the module over its host.
func New(host Host) *Service {
	return &Service{host: host}
}
