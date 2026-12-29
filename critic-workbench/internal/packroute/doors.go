package packroute

import (
	"encoding/json"
	"errors"
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/webapi"
)

// The pack pipeline doors: the admin surface over the
// switch. GET /api/admin/pack-pipeline serves the posture in
// force and which layer holds it; PUT /api/admin/pack-pipeline
// moves the stored switch (the named opt-out). The doors
// follow the sandbox stage doors' shape.

// Host is what the pipeline doors need from the app: the
// admin gate, the activity log, the diag logger, and the
// config the posture view resolves from.
type Host interface {
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	LogActivity(userID, kind, detail string)
	Log() *diag.Logger
	Config() config.Config
}

// Service is the pack pipeline doors' handler set. The app
// builds one lazily and registers its handlers.
type Service struct {
	host Host
}

// New builds the doors over the app's host surface.
func New(host Host) *Service {
	return &Service{host: host}
}

// View is the wire shape of the pipeline posture door: the
// posture in force, the layer holding it off when it is off,
// and the two layers' own states. No secret material exists
// on this surface at all.
type View struct {
	Enabled           bool   `json:"enabled"`
	OffLayer          string `json:"off_layer,omitempty"`
	ConfigEnabled     bool   `json:"config_enabled"`
	StoredSaved       bool   `json:"stored_saved"`
	StorageConfigured bool   `json:"storage_configured"`
}

// HandleGetPackPipeline serves GET /api/admin/pack-pipeline:
// the pipeline posture. A corrupt stored switch setting is
// named plainly (the PUT door repairs it by overwriting),
// never served as the default position.
func (s *Service) HandleGetPackPipeline(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	s.writePipelineView(w, r)
}

// writePipelineView serves the posture view to a caller the
// door has already admitted (the GET door directly, the PUT
// door after a successful switch move).
func (s *Service) writePipelineView(w http.ResponseWriter, r *http.Request) {
	sw := Store()
	cfg := s.host.Config()
	enabled, layer, err := sw.Posture(r.Context(), cfg.PackPipelineEnabled)
	if err != nil {
		if errors.Is(err, ErrCorruptSetting) {
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "the pack pipeline setting is corrupt: the saved switch position cannot be read; set the pack pipeline switch again to repair it")
			return
		}
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "reading the pack pipeline posture failed")
		return
	}
	_, saved := sw.Current(r.Context())
	webapi.WriteJSON(w, http.StatusOK, View{
		Enabled:           enabled,
		OffLayer:          layer,
		ConfigEnabled:     cfg.PackPipelineEnabled,
		StoredSaved:       saved,
		StorageConfigured: sw.Configured(),
	})
}

// HandlePutPackPipeline serves PUT /api/admin/pack-pipeline:
// move the stored pipeline switch. The switch ships ON;
// moving it off is the named opt-out, and every repo run
// while it is off takes the legacy path with the opt-out
// named on its record.
func (s *Service) HandlePutPackPipeline(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	var body struct {
		Enabled *bool `json:"enabled"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil || body.Enabled == nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "body must carry an enabled boolean")
		return
	}
	sw := Store()
	if sw == nil || !sw.Configured() {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "pack_pipeline_unconfigured", "pack pipeline switch storage is not configured on this server")
		return
	}
	if err := sw.Set(r.Context(), *body.Enabled, admin.ID); err != nil {
		s.host.Log().Error(Module, "pack_pipeline_save_failed", "moving the pack pipeline switch failed", "enabled", *body.Enabled, "by_user_id", admin.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "moving the pack pipeline switch failed")
		return
	}
	detail := "pack pipeline switch set off (named opt-out)"
	if *body.Enabled {
		detail = "pack pipeline switch set on"
	}
	s.host.LogActivity(admin.ID, "pack_pipeline_set", detail)
	s.writePipelineView(w, r)
}
