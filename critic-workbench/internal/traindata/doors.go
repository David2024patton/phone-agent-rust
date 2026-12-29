package traindata

import (
	"encoding/json"
	"errors"
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/webapi"
)

// The train export doors: the admin surface over the
// switch and the sweep. GET /api/admin/train-export serves
// the posture in force; PUT /api/admin/train-export moves
// the stored switch (the named opt-out); POST
// /api/admin/train-export/export runs a sweep now and
// answers the dataset's location facts and the row counts.
// The doors follow the pack pipeline doors' shape.

// Host is what the export doors need from the app: the
// admin gate, the activity log, the diag logger, and the
// config the posture view resolves from.
type Host interface {
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	LogActivity(userID, kind, detail string)
	Log() *diag.Logger
	Config() config.Config
}

// Service is the train export doors' handler set. The app
// builds one lazily and registers its handlers.
type Service struct {
	host Host
}

// New builds the doors over the app's host surface.
func New(host Host) *Service {
	return &Service{host: host}
}

// View is the wire shape of the export posture door: the
// posture in force, the layer holding it off when it is
// off, the two layers' own states, and the directories the
// sweep reads and writes. No secret material exists on this
// surface at all.
type View struct {
	Enabled           bool   `json:"enabled"`
	OffLayer          string `json:"off_layer,omitempty"`
	ConfigEnabled     bool   `json:"config_enabled"`
	StoredSaved       bool   `json:"stored_saved"`
	StorageConfigured bool   `json:"storage_configured"`
	SourceDir         string `json:"source_dir"`
	DatasetDir        string `json:"dataset_dir"`
}

// HandleGetTrainExport serves GET /api/admin/train-export:
// the export posture. A corrupt stored switch setting is
// named plainly (the PUT door repairs it by overwriting),
// never served as the default position.
func (s *Service) HandleGetTrainExport(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	s.writeExportView(w, r)
}

// writeExportView serves the posture view to a caller the
// door has already admitted (the GET door directly, the PUT
// door after a successful switch move).
func (s *Service) writeExportView(w http.ResponseWriter, r *http.Request) {
	sw := Store()
	cfg := s.host.Config()
	enabled, layer, err := sw.Posture(r.Context(), cfg.TrainExportEnabled)
	if err != nil {
		if errors.Is(err, ErrCorruptSetting) {
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "the train export setting is corrupt: the saved switch position cannot be read; set the train export switch again to repair it")
			return
		}
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "reading the train export posture failed")
		return
	}
	_, saved := sw.Current(r.Context())
	webapi.WriteJSON(w, http.StatusOK, View{
		Enabled:           enabled,
		OffLayer:          layer,
		ConfigEnabled:     cfg.TrainExportEnabled,
		StoredSaved:       saved,
		StorageConfigured: sw.Configured(),
		SourceDir:         cfg.TrainSourceDir,
		DatasetDir:        cfg.TrainDatasetDir,
	})
}

// HandlePutTrainExport serves PUT /api/admin/train-export:
// move the stored export switch. The switch ships ON;
// moving it off is the named opt-out, and while it is off
// run closes sweep nothing and the export door refuses by
// name.
func (s *Service) HandlePutTrainExport(w http.ResponseWriter, r *http.Request) {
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
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "train_export_unconfigured", "train export switch storage is not configured on this server")
		return
	}
	if err := sw.Set(r.Context(), *body.Enabled, admin.ID); err != nil {
		s.host.Log().Error(Module, "train_export_save_failed", "moving the train export switch failed", "enabled", *body.Enabled, "by_user_id", admin.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "moving the train export switch failed")
		return
	}
	detail := "train export switch set off (named opt-out)"
	if *body.Enabled {
		detail = "train export switch set on"
	}
	s.host.LogActivity(admin.ID, "train_export_set", detail)
	s.writeExportView(w, r)
}

// HandlePostTrainExport serves POST
// /api/admin/train-export/export: run a sweep now and
// answer the dataset's location facts and the row counts
// (written, skipped as not ready, skipped as malformed).
// An opted-out posture refuses plainly, naming the layer;
// an empty source answers honest zeros with a real (empty)
// dataset path.
func (s *Service) HandlePostTrainExport(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	sw := Store()
	cfg := s.host.Config()
	enabled, layer, err := sw.Posture(r.Context(), cfg.TrainExportEnabled)
	if err != nil {
		if errors.Is(err, ErrCorruptSetting) {
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "the train export setting is corrupt: the saved switch position cannot be read; set the train export switch again to repair it")
			return
		}
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "reading the train export posture failed")
		return
	}
	if !enabled {
		webapi.WriteAPIError(w, http.StatusConflict, "train_export_off", "train export is off (opted out at the "+layer+" layer); no dataset was written")
		return
	}
	res, err := Export(r.Context(), cfg.TrainSourceDir, cfg.TrainDatasetDir)
	if err != nil {
		s.host.Log().Error(Module, "train_export_sweep_failed", "the on-demand training dataset sweep failed", "by_user_id", admin.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "the training dataset sweep failed")
		return
	}
	notifyObserver(res)
	s.host.Log().Verdict(Module, "train_export_swept", "training dataset written on demand",
		"dataset_path", res.DatasetPath, "written", res.Written,
		"skipped_not_ready", res.SkippedNotReady, "skipped_malformed", res.SkippedMalformed,
		"source_files", res.SourceFiles, "by_user_id", admin.ID)
	s.host.LogActivity(admin.ID, "train_export_run", "training dataset written: "+res.DatasetPath)
	webapi.WriteJSON(w, http.StatusOK, res)
}
