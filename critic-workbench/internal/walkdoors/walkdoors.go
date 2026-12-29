package walkdoors

// walkdoors is the walk doors module (modularity lane,
// Lane 8, Critic 8): the run screenshot doors and the walk
// execution and export facts behind them, split out of the
// flat workbench package behind the Host interface below.
// The module owns the screenshot store (ShotService), which
// the wiring attaches at boot and hands in.

import (
	"net/http"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/relmap"
	"criticworkbench/internal/ruleengine"
	"criticworkbench/internal/store"
	"criticworkbench/internal/walk"
)

// Host is the narrow slice of the workbench the walk doors
// need: the diagnostic logger, the config, the run store,
// the run lookup door helper, and the walker sidecar
// client.
type Host interface {
	Log() *diag.Logger
	Config() config.Config
	Runs() *store.Memory
	LookupRun(w http.ResponseWriter, r *http.Request) (store.Run, string, bool)
	Walker() *walk.Client
	StorePanelRunShots(runID string, shots []walk.Shot)
	PanelRunRelMap(runID string) (*relmap.RelMap, bool)
	StashEngineHTTPCapture(runID string, captures []walk.PageCapture, targetURLs ...string) *ruleengine.HTTPCapture
}

// Service is the walk doors module.
type Service struct {
	host  Host
	shots *ShotService
}

// New builds the walk doors over their host and the boot
// attached screenshot store.
func New(host Host, shots *ShotService) *Service {
	return &Service{host: host, shots: shots}
}

// Shots returns the screenshot store the module owns.
func (s *Service) Shots() *ShotService { return s.shots }
