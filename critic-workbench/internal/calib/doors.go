package calib

import (
	"encoding/json"
	"errors"
	"net/http"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/judgefit"
	"criticworkbench/internal/packbuild"
	"criticworkbench/internal/webapi"
)

// Host is what the calibration doors need from the app:
// the admin gate, the activity log, the diag logger, the
// config the gate's settings resolve from, and the metrics
// seam. The app satisfies it through the accessors in its
// calib wiring file, the judge shelf doors' shape.
type Host interface {
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	LogActivity(userID, kind, detail string)
	Log() *diag.Logger
	Config() config.Config
	ObserveCalibMetric(judge, outcome string)
}

// Service is the calibration doors' handler set. The app
// builds one lazily and registers its handlers.
type Service struct {
	host Host
}

// New builds the doors over the app's host surface.
func New(host Host) *Service {
	return &Service{host: host}
}

// gate builds the working gate from the host's current
// config: the shared scripts directory, the calibration
// timeout, and the bundle store rooted at the configured
// bundle directory.
func (s *Service) gate() *Gate {
	cfg := s.host.Config()
	return NewGate(Settings{
		ScriptsDir: cfg.AuditPackScriptsDir,
		Timeout:    cfg.AuditPackCalibTimeout(),
	}, packbuild.NewFileStore(cfg.PackBundleDir), s.host.Log(), s.host.ObserveCalibMetric)
}

// CalibView is one verdict on the wire: snake_case fields,
// the current verdict's headline values, and the prior
// verdict nested when one exists.
type CalibView struct {
	ID                string        `json:"id"`
	Judge             string        `json:"judge"`
	Kind              string        `json:"kind"`
	BaseURL           string        `json:"base_url"`
	Model             string        `json:"model"`
	Verdict           string        `json:"verdict"`
	Factor            float64       `json:"factor"`
	SkipReason        string        `json:"skip_reason,omitempty"`
	LocalTokens       int64         `json:"local_tokens"`
	ServerTokens      int64         `json:"server_tokens"`
	DifferencePercent float64       `json:"difference_percent"`
	BundleID          string        `json:"bundle_id"`
	PackFile          string        `json:"pack_file"`
	SourceStamp       string        `json:"source_stamp"`
	CountingBefore    string        `json:"counting_before"`
	CalibratedAt      time.Time     `json:"calibrated_at"`
	Previous          *PreviousView `json:"previous,omitempty"`
	UpdatedBy         string        `json:"updated_by"`
}

// PreviousView is the verdict the current one replaced,
// headline fields only; the raw output stays on the record.
type PreviousView struct {
	Verdict      string    `json:"verdict"`
	Factor       float64   `json:"factor"`
	SkipReason   string    `json:"skip_reason,omitempty"`
	BundleID     string    `json:"bundle_id"`
	CalibratedAt time.Time `json:"calibrated_at"`
}

func viewOf(rec CalibRecord) CalibView {
	v := CalibView{
		ID:                rec.ID,
		Judge:             rec.Judge,
		Kind:              rec.Kind,
		BaseURL:           rec.BaseURL,
		Model:             rec.Model,
		Verdict:           rec.Verdict,
		Factor:            rec.Factor,
		SkipReason:        rec.SkipReason,
		LocalTokens:       rec.LocalTokens,
		ServerTokens:      rec.ServerTokens,
		DifferencePercent: rec.DifferencePercent,
		BundleID:          rec.BundleID,
		PackFile:          rec.PackFile,
		SourceStamp:       rec.SourceStamp,
		CountingBefore:    rec.CountingBefore,
		CalibratedAt:      rec.CalibratedAt,
		UpdatedBy:         rec.UpdatedBy,
	}
	if rec.PreviousVerdict != "" {
		v.Previous = &PreviousView{
			Verdict:      rec.PreviousVerdict,
			Factor:       rec.PreviousFactor,
			SkipReason:   rec.PreviousSkipReason,
			BundleID:     rec.PreviousBundleID,
			CalibratedAt: rec.PreviousCalibratedAt,
		}
	}
	return v
}

// createRequest is the calibration trigger's body: the
// judge by its shelf identity, and the bundle whose first
// pack supplies the sample.
type createRequest struct {
	JudgeID  string `json:"judge_id"`
	BundleID string `json:"bundle_id"`
}

// HandleCreateCalibration runs one calibration and answers
// with the recorded verdict. Admin only.
func (s *Service) HandleCreateCalibration(w http.ResponseWriter, r *http.Request) {
	user, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	var req createRequest
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "the request body is not valid JSON")
		return
	}
	if req.JudgeID == "" {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "judge_id is required")
		return
	}
	if req.BundleID == "" {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bundle_id is required")
		return
	}
	rec, err := s.gate().Calibrate(r.Context(), req.JudgeID, req.BundleID, user.ID)
	if err != nil {
		writeCalibError(s.host.Log(), w, err)
		return
	}
	s.host.LogActivity(user.ID, "pack_calibration", "calibrated judge "+rec.ID+" ("+rec.Verdict+") against bundle "+rec.BundleID)
	webapi.WriteJSON(w, http.StatusOK, viewOf(rec))
}

// HandleGetCalibration answers the current verdict for one
// judge, named by its shelf identity in the path. Admin
// only.
func (s *Service) HandleGetCalibration(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	rec, err := s.gate().Get(r.Context(), r.PathValue("id"))
	if err != nil {
		writeCalibError(s.host.Log(), w, err)
		return
	}
	webapi.WriteJSON(w, http.StatusOK, viewOf(rec))
}

// HandleListCalibrations answers every recorded verdict.
// With no store attached it still answers, reporting the
// gate unconfigured, the judge shelf list door's shape.
// Admin only.
func (s *Service) HandleListCalibrations(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	if !Store().Configured() {
		webapi.WriteJSON(w, http.StatusOK, map[string]any{"configured": false, "calibrations": []CalibView{}})
		return
	}
	recs, err := s.gate().List(r.Context())
	if err != nil {
		writeCalibError(s.host.Log(), w, err)
		return
	}
	views := make([]CalibView, 0, len(recs))
	for _, rec := range recs {
		views = append(views, viewOf(rec))
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"configured": true, "calibrations": views})
}

// writeCalibError maps the gate's errors onto the API
// contract. The lane's named codes are calib_unconfigured
// (503: the toolkit or either store is not configured on
// this server) and calib_failed (502: the script ran and
// failed, or its output broke the contract). Everything
// else follows the contract's default codes for its
// status, the judge shelf doors' shape.
func writeCalibError(log *diag.Logger, w http.ResponseWriter, err error) {
	switch {
	case errors.Is(err, ErrUnconfigured), errors.Is(err, ErrStoreUnconfigured), errors.Is(err, judgefit.ErrStoreUnconfigured):
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "calib_unconfigured", err.Error())
	case errors.Is(err, ErrNotFound), errors.Is(err, judgefit.ErrNotFound), errors.Is(err, packbuild.ErrBundleNotFound):
		webapi.WriteAPIError(w, http.StatusNotFound, "", err.Error())
	case errors.Is(err, ErrNoPack):
		webapi.WriteAPIError(w, http.StatusBadRequest, "", err.Error())
	case errors.Is(err, ErrCalibrateFailed):
		webapi.WriteAPIError(w, http.StatusBadGateway, "calib_failed", err.Error())
	default:
		if log != nil {
			log.Error("calib", "calibration_door_failed", "a calibration door failed with an unmapped error", "error", err.Error())
		}
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", err.Error())
	}
}
