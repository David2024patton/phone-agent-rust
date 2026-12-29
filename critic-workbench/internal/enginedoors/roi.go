package enginedoors

// Engine ROI aggregation (TODO T-I.16, spec section 6.1):
// what the deterministic half of the workbench earns, per
// run and in total. Every figure comes from records the
// workbench already keeps:
//
//   - Engine findings: the run's findings carrying an
//     engine rule id. Those catches cost zero LLM tokens:
//     the precheck promoted them before the panel ran and
//     the suppression list kept the critics from spending
//     tokens re-reporting them.
//   - Panel tokens: the run's token log totals, the same
//     numbers the run detail shows.
//   - Precheck time: the EnginePrecheckMS stamp the
//     precheck writes on every pass (T-I.16). A run
//     without the stamp (engine off, or predating it)
//     reports precheck_recorded false and stays out of
//     the precheck total; the total says how many runs it
//     covers.
//   - Panel time: the run's recorded duration.
//
// Tokens saved is an ESTIMATE and is labeled one wherever
// it appears: engine findings multiplied by the stated
// config constant CRITIC_ENGINE_TOKENS_SAVED_PER_FINDING,
// the rough output-token cost of a critic reporting and
// verifying one finding the panel never has to touch.
// The response carries the constant and its basis next to
// every estimate so no reader can mistake it for a
// measurement. Seconds are measured, never estimated.

import (
	"net/http"
	"sort"
	"strconv"
	"time"

	"criticworkbench/internal/store"
	"criticworkbench/internal/webapi"
)

// ROIRunView is one run's ROI row.
type ROIRunView struct {
	RunID                string `json:"run_id"`
	Owner                string `json:"owner"`
	Title                string `json:"title"`
	Status               string `json:"status"`
	EngineFindings       int    `json:"engine_findings"`
	PanelInputTokens     int    `json:"panel_input_tokens"`
	PanelOutputTokens    int    `json:"panel_output_tokens"`
	EstimatedTokensSaved int    `json:"estimated_tokens_saved"`
	PrecheckMS           int    `json:"precheck_ms"`
	PrecheckRecorded     bool   `json:"precheck_recorded"`
	PanelSeconds         int    `json:"panel_seconds"`
	CompletedAt          string `json:"completed_at,omitempty"`
}

// ROITotals aggregates every run, not only the
// returned rows: the rows are a capped view, the totals
// are the whole history the store holds.
type ROITotals struct {
	Runs                   int `json:"runs"`
	RunsWithEngineFindings int `json:"runs_with_engine_findings"`
	EngineFindings         int `json:"engine_findings"`
	PanelInputTokens       int `json:"panel_input_tokens"`
	PanelOutputTokens      int `json:"panel_output_tokens"`
	EstimatedTokensSaved   int `json:"estimated_tokens_saved"`
	PrecheckMS             int `json:"precheck_ms"`
	PrecheckRecordedRuns   int `json:"precheck_recorded_runs"`
	PanelSeconds           int `json:"panel_seconds"`
}

// ROIReport is the ROI door's whole response.
type ROIReport struct {
	Runs                  []ROIRunView `json:"runs"`
	Totals                ROITotals    `json:"totals"`
	TokensSavedPerFinding int          `json:"tokens_saved_per_finding"`
	EstimateBasis         string       `json:"estimate_basis"`
}

// engineROIEstimateBasis names the estimate's derivation
// in the response itself, beside the numbers it produced.
const engineROIEstimateBasis = "Estimated, not measured: engine findings multiplied by the configured tokens-saved-per-finding constant (the rough output-token cost of a critic reporting and verifying one finding the panel never has to touch, because the engine's suppression list already carries it). Precheck and panel seconds are measured from run records."

// engineROI aggregates the ROI report across every
// owner's runs. Rows come back newest first, capped at
// limit (a non-positive limit takes the default); totals
// always cover all runs.
func (s *Service) EngineROI(limit int) ROIReport {
	if limit <= 0 {
		limit = 100
	}
	if limit > 500 {
		limit = 500
	}
	per := s.host.Config().EngineTokensSavedPerFinding
	if per < 0 {
		per = 0
	}
	now := time.Now().UTC()
	var runs []store.Run
	for _, owner := range s.host.Runs().Owners() {
		runs = append(runs, s.host.Runs().ListRuns(owner)...)
	}
	sort.Slice(runs, func(i, j int) bool {
		if !runs[i].CreatedAt.Equal(runs[j].CreatedAt) {
			return runs[i].CreatedAt.After(runs[j].CreatedAt)
		}
		return runs[i].ID > runs[j].ID
	})
	rep := ROIReport{
		Runs:                  []ROIRunView{},
		TokensSavedPerFinding: per,
		EstimateBasis:         engineROIEstimateBasis,
	}
	for _, run := range runs {
		engineFindings := 0
		for _, f := range s.host.Runs().ListFindings(run.Owner, run.ID) {
			if f.EngineRuleID != "" {
				engineFindings++
			}
		}
		in, out := s.host.Runs().TokenTotals(run.Owner, run.ID)
		view := ROIRunView{
			RunID:                run.ID,
			Owner:                run.Owner,
			Title:                run.Title,
			Status:               run.Status,
			EngineFindings:       engineFindings,
			PanelInputTokens:     in,
			PanelOutputTokens:    out,
			EstimatedTokensSaved: engineFindings * per,
			PrecheckMS:           run.EnginePrecheckMS,
			PrecheckRecorded:     run.EnginePrecheckMS > 0,
			PanelSeconds:         run.ElapsedSeconds(now),
		}
		if !run.CompletedAt.IsZero() {
			view.CompletedAt = run.CompletedAt.UTC().Format(time.RFC3339)
		}
		rep.Totals.Runs++
		if engineFindings > 0 {
			rep.Totals.RunsWithEngineFindings++
		}
		rep.Totals.EngineFindings += engineFindings
		rep.Totals.PanelInputTokens += in
		rep.Totals.PanelOutputTokens += out
		rep.Totals.EstimatedTokensSaved += view.EstimatedTokensSaved
		if view.PrecheckRecorded {
			rep.Totals.PrecheckMS += run.EnginePrecheckMS
			rep.Totals.PrecheckRecordedRuns++
		}
		rep.Totals.PanelSeconds += view.PanelSeconds
		if len(rep.Runs) < limit {
			rep.Runs = append(rep.Runs, view)
		}
	}
	return rep
}

// handleEngineROI serves GET /api/admin/engine/roi:
// per-run ROI rows (newest first) and whole-history
// totals, behind the same admin gate as the other engine
// doors. It reads run records only, so it answers even
// when the engine itself never loaded on this server.
func (s *Service) HandleEngineROI(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	limit := 0
	if raw := r.URL.Query().Get("limit"); raw != "" {
		if n, err := strconv.Atoi(raw); err == nil {
			limit = n
		}
	}
	webapi.WriteJSON(w, http.StatusOK, s.EngineROI(limit))
}
