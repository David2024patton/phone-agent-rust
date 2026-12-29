package runexec

import (
	"fmt"
	"net/http"
	"sort"
	"strings"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/store"
	"criticworkbench/internal/webapi"
)

// The per-run log record itself (its shape, its budget
// trim, and every storage read and write of it) lives in
// internal/logstore (Wave 2 Lane J, 2026-12-09). This file
// keeps only the door that serves it and the stage-board
// timeline the door falls back to.

// handleGetRunLogs serves GET /api/runs/{id}/logs (owner/admin only).
func (e *Engine) HandleGetRunLogs(w http.ResponseWriter, r *http.Request) {
	admin, ok := e.h().RequireAdmin(w, r)
	if !ok {
		return
	}
	id := r.PathValue("id")
	if id == "" {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "run id required")
		return
	}
	run, err := e.runs.GetRun(string(admin.Owner), id)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "run not found")
		return
	}

	source := "live"
	var events []diag.Event
	if e.log != nil {
		events = e.log.EventsForRun(run.ID)
	}
	if len(events) == 0 && e.runLogs != nil {
		if persisted := e.runLogs.Load(run.ID); len(persisted) > 0 {
			events = persisted
			source = "persisted"
		}
	}
	if len(events) == 0 {
		events = synthesizeRunTimeline(run)
		source = "persisted_stages"
	}
	if events == nil {
		events = []diag.Event{}
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"run_id": run.ID,
		"source": source,
		"count":  len(events),
		"events": events,
	})
}

func synthesizeRunTimeline(run store.Run) []diag.Event {
	var out []diag.Event
	if !run.CreatedAt.IsZero() {
		fields := map[string]string{
			"source_type": run.SourceType,
		}
		if run.Source != "" {
			fields["source"] = run.Source
		}
		if run.Mode != "" {
			fields["mode"] = run.Mode
		}
		if run.Depth != "" {
			fields["depth"] = run.Depth
		}
		out = append(out, diag.Event{
			Time:    run.CreatedAt,
			Level:   diag.LevelInfo,
			Kind:    diag.KindLog,
			Module:  "runs",
			Event:   "run_created",
			Message: "run created",
			RunID:   run.ID,
			Fields:  fields,
		})
	}
	if run.RiskLane != nil {
		at := run.CreatedAt
		for _, st := range run.Stages {
			if st.ID == store.StageRoute && !st.UpdatedAt.IsZero() {
				at = st.UpdatedAt
				break
			}
		}
		out = append(out, diag.Event{
			Time:    at,
			Level:   diag.LevelInfo,
			Kind:    diag.KindVerdict,
			Module:  "risk",
			Event:   "lane_routed",
			Message: fmt.Sprintf("score %d/100 (%s) -> %s", run.RiskLane.Score, run.RiskLane.Band, run.RiskLane.Lane),
			RunID:   run.ID,
			Fields: map[string]string{
				"band":   run.RiskLane.Band,
				"lane":   run.RiskLane.Lane,
				"mode":   run.RiskLane.EffectiveMode,
				"shadow": fmt.Sprint(run.RiskLane.Shadow),
			},
		})
	}
	for _, st := range run.Stages {
		if st.UpdatedAt.IsZero() && st.Status == store.StageWaiting {
			continue
		}
		lvl := diag.LevelInfo
		if st.Status == store.StageFailed {
			lvl = diag.LevelError
		}
		msg := strings.TrimSpace(st.Detail)
		if msg == "" {
			msg = st.Status
		}
		out = append(out, diag.Event{
			Time:    st.UpdatedAt,
			Level:   lvl,
			Kind:    diag.KindLog,
			Module:  "stage",
			Event:   "stage_" + st.ID,
			Message: msg,
			RunID:   run.ID,
			Fields: map[string]string{
				"stage":  st.ID,
				"status": st.Status,
			},
		})
	}
	if run.GapAudit != nil {
		at := run.CompletedAt
		if at.IsZero() && !run.ResultEmailedAt.IsZero() {
			at = run.ResultEmailedAt
		}
		out = append(out, diag.Event{
			Time:    at,
			Level:   diag.LevelInfo,
			Kind:    diag.KindVerdict,
			Module:  "gapaudit",
			Event:   "gap_audit_done",
			Message: fmt.Sprintf("rounds=%d added=%d stop=%s", run.GapAudit.Rounds, run.GapAudit.Added, run.GapAudit.StopReason),
			RunID:   run.ID,
		})
	}
	for _, att := range run.AttemptHistory {
		out = append(out, diag.Event{
			Time:    att.EndedAt,
			Level:   diag.LevelWarn,
			Kind:    diag.KindRefusal,
			Module:  "retry",
			Event:   fmt.Sprintf("attempt_%d_failed", att.Number),
			Message: att.Reason,
			RunID:   run.ID,
			Fields: map[string]string{
				"stage": att.Stage,
				"model": att.Model,
			},
		})
	}
	if !run.CompletedAt.IsZero() || run.Status == store.StatusDone || run.Status == store.StatusFailed {
		at := run.CompletedAt
		if at.IsZero() {
			at = run.ResultEmailedAt
		}
		lvl := diag.LevelInfo
		if run.Status == store.StatusFailed {
			lvl = diag.LevelError
		}
		out = append(out, diag.Event{
			Time:    at,
			Level:   lvl,
			Kind:    diag.KindVerdict,
			Module:  "runs",
			Event:   "run_" + run.Status,
			Message: fmt.Sprintf("status=%s findings=%d", run.Status, run.FindingsTotal),
			RunID:   run.ID,
		})
	}
	sort.SliceStable(out, func(i, j int) bool {
		return out[i].Time.Before(out[j].Time)
	})
	return out
}
