package debugdoors

// debug_api.go is the real /debug handler (Lane 6 item 1,
// Critic 9, 2026-12-07). Until this lane, /debug was served by
// internal/web with placeholder counters: page hit counts plus
// runs_total and panels_total hardcoded to zero, while the diag
// module's real Snapshot, Events, and Ring had no call sites at
// all. The handler here serves the app logger's actual counter
// snapshot and the event ring's current contents. It is wired
// behind requireAdminHandler in buildServerApp, the same gate
// the placeholder already sat behind (audit 2026-10-29,
// finding 12): server diagnostics are not public surface.

import (
	"encoding/json"
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/web"
	"criticworkbench/internal/webapi"
)

// This package is the debug doors module (modularity lane,
// Lane 8, Critic 8): the /debug handler and the runtime
// log-level doors, split out of the flat workbench package
// behind the Host interface below. The app aggregate in
// cmd/workbench satisfies Host; the doors own no state of
// their own beyond the host they were built with.

// Host is the narrow slice of the workbench the debug doors
// need: the diagnostic logger, its per-request child, and
// the admin gate.
type Host interface {
	Log() *diag.Logger
	LogFor(r *http.Request) *diag.Logger
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
}

// Service is the debug doors module.
type Service struct {
	host Host
}

// New builds the debug doors over their host.
func New(host Host) *Service {
	return &Service{host: host}
}

// HandleDebug answers GET /debug with the diag channel's live
// state: the counter snapshot (events by level and kind since
// boot) and the ring's events, oldest first. The payload names
// the running version and build so a reader can tie the
// diagnostics to a release.
func (s *Service) HandleDebug(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodGet {
		webapi.WriteAPIError(w, http.StatusMethodNotAllowed, "", "method not allowed")
		return
	}
	events := s.host.Log().Events()
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"status":       "ok",
		"version":      web.Version,
		"build":        web.BuildNumber,
		"counters":     s.host.Log().Snapshot(),
		"events":       events,
		"events_count": len(events),
	})
}

// HandleGetLogLevel serves GET /api/admin/log-level (Lane 6
// item 6, Critic 9, 2026-12-07): the diagnostic output level
// as it stands now, which an admin may have moved since
// boot.
func (s *Service) HandleGetLogLevel(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"level": diag.LevelName(s.host.Log().Level())})
}

// HandlePutLogLevel serves PUT /api/admin/log-level: it
// moves the diagnostic output level at runtime through the
// logger's slog.LevelVar, with no restart. The ring and the
// counters are unaffected at every level: the level filters
// what is printed, never what is kept. A logger whose level
// is not adjustable (a foreign handler) answers 503 rather
// than pretending the change took.
func (s *Service) HandlePutLogLevel(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	var body struct {
		Level string `json:"level"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	level, err := diag.ParseLevel(body.Level)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "level must be one of debug, info, warn, error")
		return
	}
	if !s.host.Log().SetLevel(level) {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "log level is not adjustable on this server")
		return
	}
	s.host.LogFor(r).Warn("workbench", "log_level_changed", "diagnostic log level changed at runtime", "level", diag.LevelName(level))
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"level": diag.LevelName(level)})
}
