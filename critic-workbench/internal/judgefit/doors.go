package judgefit

import (
	"encoding/json"
	"errors"
	"net/http"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/webapi"
)

// The judge shelf's HTTP doors (Lane A, pack-fed program,
// 2026-12-09). All four are admin-only, following the judge
// route doors' shape: a narrow consumer-defined Host, a
// Service built once by the app, and every refusal through
// the one writeAPIError contract.
//
// Routes (registered in cmd/workbench):
//
//	POST /api/admin/judge-fits                 register or refresh a fit
//	GET  /api/admin/judge-fits                 list the shelf
//	GET  /api/admin/judge-fits/{id}            read one judge
//	POST /api/admin/judge-fits/{id}/drift-check  run a drift check
//
// Two error codes are new with this lane and join the
// published list at the landing: judge_fit_unconfigured
// (503: the scripts directory or the shelf storage is not
// configured on this server) and judge_fit_failed (502:
// judge_fit.py ran and refused, or its manifest could not
// be read).

// Host is everything the shelf doors need from the app,
// kept narrow the Lane 8 way: each door module names only
// the doors of the app it actually calls.
type Host interface {
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	LogActivity(userID, kind, detail string)
	Log() *diag.Logger
	Config() config.Config
	// ObserveFitMetric feeds one fit or drift outcome to
	// the metrics exporter (judge_fit_runs_total).
	ObserveFitMetric(judge, outcome string)
}

// Service is the shelf doors' handle, built once by the
// app through New.
type Service struct {
	host Host
}

// New builds the shelf doors over the app host.
func New(host Host) *Service {
	return &Service{host: host}
}

// shelf builds the working Shelf from the app's current
// config, so an operator's config change needs no restart
// of the doors themselves.
func (s *Service) shelf() *Shelf {
	cfg := s.host.Config()
	return NewShelf(Settings{
		ScriptsDir: cfg.AuditPackScriptsDir,
		Timeout:    cfg.AuditPackFitTimeout(),
	}, s.host.Log(), s.host.ObserveFitMetric)
}

// fitRequest is the register-or-refresh door's body, in
// the wire's snake_case. There is deliberately no
// instructions_file field: the token count arrives as a
// number the caller measured, never as a server path the
// script would open. A body that still carries the old
// field has it ignored by the decoder, like any unknown
// field.
type fitRequest struct {
	Kind                string `json:"kind"`
	BaseURL             string `json:"base_url"`
	Model               string `json:"model"`
	InstructionsTokens  int    `json:"instructions_tokens"`
	OutputReserveTokens int    `json:"output_reserve_tokens"`
	SpeedProbe          bool   `json:"speed_probe"`
}

func (rq fitRequest) spec() Spec {
	return Spec{
		Kind:                rq.Kind,
		BaseURL:             rq.BaseURL,
		Model:               rq.Model,
		InstructionsTokens:  rq.InstructionsTokens,
		OutputReserveTokens: rq.OutputReserveTokens,
		SpeedProbe:          rq.SpeedProbe,
	}
}

// FitView is one shelf record on the wire: snake_case,
// matching the Lane 7 contract. The fit numbers stay
// separate here exactly as they are stored: trained max,
// served, effective, slice budget, the provenance label,
// the binding constraint, and the drift state.
type FitView struct {
	ID                   string   `json:"id"`
	Kind                 string   `json:"kind"`
	BaseURL              string   `json:"base_url"`
	Model                string   `json:"model"`
	Judge                string   `json:"judge"`
	Server               string   `json:"server"`
	ContextSource        string   `json:"context_source"`
	ModelMaxContext      *int64   `json:"model_max_context"`
	ServedContext        *int64   `json:"served_context"`
	EffectiveContext     *int64   `json:"effective_context"`
	SliceBudget          *int64   `json:"slice_budget"`
	BindingLimit         string   `json:"binding_limit"`
	Verdict              string   `json:"verdict,omitempty"`
	InstructionsTokens   int64    `json:"instructions_tokens"`
	OutputReserveTokens  int64    `json:"output_reserve_tokens"`
	GPUPoolVRAMBytes     *int64   `json:"gpu_pool_vram_bytes"`
	GPUPoolFreeVRAMBytes *int64   `json:"gpu_pool_free_vram_bytes"`
	FittedAt             string   `json:"fitted_at"`
	HasPrevious          bool     `json:"has_previous"`
	PreviousFittedAt     string   `json:"previous_fitted_at,omitempty"`
	DriftState           string   `json:"drift_state"`
	DriftLines           []string `json:"drift_lines"`
	DriftCheckedAt       string   `json:"drift_checked_at,omitempty"`
	UpdatedBy            string   `json:"updated_by"`
}

// View renders a shelf record for the wire.
func View(rec FitRecord) FitView {
	v := FitView{
		ID:                   rec.ID,
		Kind:                 rec.Kind,
		BaseURL:              rec.BaseURL,
		Model:                rec.Model,
		Judge:                rec.Judge,
		Server:               rec.Server,
		ContextSource:        rec.ContextSource,
		ModelMaxContext:      rec.ModelMaxContext,
		ServedContext:        rec.ServedContext,
		EffectiveContext:     rec.EffectiveContext,
		SliceBudget:          rec.SliceBudget,
		BindingLimit:         rec.BindingLimit,
		Verdict:              rec.Verdict,
		InstructionsTokens:   rec.InstructionsTokens,
		OutputReserveTokens:  rec.OutputReserveTokens,
		GPUPoolVRAMBytes:     rec.GPUPoolVRAMBytes,
		GPUPoolFreeVRAMBytes: rec.GPUPoolFreeVRAMBytes,
		FittedAt:             rec.FittedAt.Format(time.RFC3339),
		HasPrevious:          rec.PreviousJSON != "",
		DriftState:           rec.DriftState,
		DriftLines:           rec.DriftLines,
		UpdatedBy:            rec.UpdatedBy,
	}
	if v.DriftLines == nil {
		v.DriftLines = []string{}
	}
	if !rec.PreviousFittedAt.IsZero() {
		v.PreviousFittedAt = rec.PreviousFittedAt.Format(time.RFC3339)
	}
	if !rec.DriftCheckedAt.IsZero() {
		v.DriftCheckedAt = rec.DriftCheckedAt.Format(time.RFC3339)
	}
	return v
}

// listView is the shelf list door's answer. Configured is
// the pack-fed stage's readiness: scripts present and
// storage attached, so a fit could actually run and be
// kept. An unconfigured shelf is a state to report, not an
// error, so the list door answers 200 with it.
type listView struct {
	Configured bool      `json:"configured"`
	Judges     []FitView `json:"judges"`
}

// HandleCreateFit registers a judge on the shelf, or
// refreshes the fit of one already there: the new manifest
// becomes current and the replaced one is kept as prior.
func (s *Service) HandleCreateFit(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	var rq fitRequest
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&rq); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "request body must be a JSON object")
		return
	}
	rec, err := s.shelf().Fit(r.Context(), rq.spec(), admin.ID)
	if err != nil {
		s.writeShelfError(w, err)
		return
	}
	s.host.LogActivity(admin.ID, "judge_fit_refresh", rec.ID)
	webapi.WriteJSON(w, http.StatusOK, View(rec))
}

// HandleListFits lists the shelf. With no storage attached
// the shelf is empty and unconfigured, which is the answer.
func (s *Service) HandleListFits(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	shelf := s.shelf()
	if !Store().Configured() {
		webapi.WriteJSON(w, http.StatusOK, listView{Configured: false, Judges: []FitView{}})
		return
	}
	recs, err := shelf.List(r.Context())
	if err != nil {
		s.writeShelfError(w, err)
		return
	}
	views := make([]FitView, 0, len(recs))
	for _, rec := range recs {
		views = append(views, View(rec))
	}
	webapi.WriteJSON(w, http.StatusOK, listView{Configured: shelf.Configured(), Judges: views})
}

// HandleGetFit reads one judge off the shelf by identity.
func (s *Service) HandleGetFit(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	rec, err := s.shelf().Get(r.Context(), r.PathValue("id"))
	if err != nil {
		s.writeShelfError(w, err)
		return
	}
	webapi.WriteJSON(w, http.StatusOK, View(rec))
}

// HandleDriftCheck runs a drift check for one shelved
// judge and answers with the updated record.
func (s *Service) HandleDriftCheck(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	rec, err := s.shelf().DriftCheck(r.Context(), r.PathValue("id"))
	if err != nil {
		s.writeShelfError(w, err)
		return
	}
	s.host.LogActivity(admin.ID, "judge_fit_drift_check", rec.ID+" "+rec.DriftState)
	webapi.WriteJSON(w, http.StatusOK, View(rec))
}

// writeShelfError maps the shelf's errors onto the wire
// contract in one place, so every door refuses the same
// way.
func (s *Service) writeShelfError(w http.ResponseWriter, err error) {
	switch {
	case errors.Is(err, ErrUnconfigured), errors.Is(err, ErrStoreUnconfigured):
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "judge_fit_unconfigured", err.Error())
	case errors.Is(err, ErrBadSpec):
		webapi.WriteAPIError(w, http.StatusBadRequest, "", err.Error())
	case errors.Is(err, ErrNotFound):
		webapi.WriteAPIError(w, http.StatusNotFound, "", err.Error())
	default:
		webapi.WriteAPIError(w, http.StatusBadGateway, "judge_fit_failed", err.Error())
	}
}
