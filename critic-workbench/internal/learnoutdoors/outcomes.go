package learnoutdoors

import (
	"context"
	"encoding/json"
	"net/http"
	"strings"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/outcomes"
	"criticworkbench/internal/surrealdb"
	"criticworkbench/internal/webapi"
)

const tableOutcome = "ccw_outcome"

func AttachOutcomes(cfg config.Config, log *diag.Logger) *outcomes.Store {
	st := outcomes.NewStore(log)
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "outcomes_persistence_off", "no workbench database configured; run outcomes live in memory only")
		return st
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "outcomes_persistence_unavailable", "workbench database configured but client could not be built; run outcomes live in memory only", "error", err.Error())
		return st
	}
	rows, err := client.GetAll(context.Background(), tableOutcome)
	if err != nil {
		log.Warn("workbench", "outcomes_hydration_failed", "could not hydrate outcomes from workbench database", "error", err.Error())
	} else {
		loaded := 0
		for _, raw := range rows {
			var rec outcomes.Record
			if json.Unmarshal(raw, &rec) == nil && rec.ID != "" {
				st.LoadRecord(rec)
				loaded++
			}
		}
		log.Verdict("workbench", "outcomes_persistence_on", "run outcomes persist in the workbench database", "loaded", loaded)
	}
	st.OnPut = func(rec outcomes.Record) error {
		return client.Put(context.Background(), tableOutcome, rec.ID, rec)
	}
	return st
}

func (s *Service) HandleCreateOutcome(w http.ResponseWriter, r *http.Request) {
	run, owner, ok := s.host.LookupRun(w, r)
	if !ok {
		return
	}
	var body struct {
		Kind      string `json:"kind"`
		FindingID string `json:"finding_id"`
		Reason    string `json:"reason"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 16<<10)).Decode(&body); err != nil {
		s.host.Log().Refuse("outcomes", "outcome_bad_request", "outcome create refused: invalid JSON", "owner", owner, "run_id", run.ID)
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	rec, err := s.host.Outcomes().RecordOutcome(owner, run.ID, outcomes.Kind(strings.ToLower(strings.TrimSpace(body.Kind))), body.FindingID, body.Reason, owner)
	if err != nil {
		s.host.Log().Refuse("outcomes", "outcome_refused", "outcome create refused", "owner", owner, "run_id", run.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusBadRequest, "", err.Error())
		return
	}
	// Dispute quarantine hook (spec section 6 step 6,
	// TODO T-I.11): a dispute on an engine finding counts
	// against its rule and can auto-quarantine a learned
	// rule. Best-effort: it never changes the outcome's
	// own response.
	s.host.NoteEngineDispute(owner, run.ID, rec)
	webapi.WriteJSON(w, http.StatusCreated, rec)
}

func (s *Service) HandleListOutcomes(w http.ResponseWriter, r *http.Request) {
	run, owner, ok := s.host.LookupRun(w, r)
	if !ok {
		return
	}
	if s.host.Outcomes() == nil {
		webapi.WriteJSON(w, http.StatusOK, map[string]any{
			"outcomes": []outcomes.Record{},
			"summary":  outcomes.Summary{},
		})
		return
	}
	recs := s.host.Outcomes().ListForRun(owner, run.ID)
	if recs == nil {
		recs = []outcomes.Record{}
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"outcomes": recs,
		"summary":  s.host.Outcomes().SummaryForRun(owner, run.ID),
	})
}
