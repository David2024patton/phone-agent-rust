package enginedoors

// engine_admin_api.go serves the rule engine's owner
// visibility and control doors (spec section 6.1, TODO
// T-I.12):
//
//	GET    /api/admin/engine/rules        every seed and learned
//	                                        rule with origin, status,
//	                                        hits, disputes, dispute
//	                                        rate, and its
//	                                        verification proof
//	PATCH  /api/admin/engine/rules/{id}   move one rule between
//	                                        active, quarantined,
//	                                        and disabled
//	DELETE /api/admin/engine/rules/{id}   remove a learned rule;
//	                                        a seed rule tombstones
//	                                        instead (see the store)
//	GET    /api/admin/engine/stats        counts by origin and
//	                                        status, total hits and
//	                                        disputes, learned count
//	GET    /api/admin/engine/bundle.json  the active rules as one
//	                                        downloadable JSON bundle
//
// All five doors are admin-only, behind the same
// requireAdmin gate as every /api/admin door. Changes ride
// the rule store's OnPut persistence hook, so a flip or a
// delete is one record write the next precheck reads: no
// restart, no env edit. When the engine never loaded on
// this server (no wasm, hash mismatch), the doors refuse
// plainly with a 503 instead of serving an empty rule set
// that would read as "no rules exist".

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"net/http"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/ruleengine"
	"criticworkbench/internal/store"
	"criticworkbench/internal/webapi"
)

// Host is the narrow slice of the workbench the engine doors
// need: the admin gate, the activity log, the diagnostic
// logger, the server config, the rule engine bridge, and the
// run store the ROI report reads.
type Host interface {
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	LogActivity(userID, kind, detail string)
	Log() *diag.Logger
	Config() config.Config
	Engine() *ruleengine.Bridge
	Runs() *store.Memory
}

// Service is the engine doors module. It owns the threat
// feed sync's run state (feedSyncMu, feedSyncRunning,
// feedSyncLast), which the flat package carried as fields on
// the app struct.
type Service struct {
	host Host

	feedSyncMu      sync.Mutex
	feedSyncRunning bool
	feedSyncLast    *ruleengine.FeedSyncReport
}

// New builds the engine doors over their host.
func New(host Host) *Service {
	return &Service{host: host}
}

// RuleView is the wire shape of one rule in the list
// door. DisputeRate is disputes over hits, 0 when the rule
// has never hit. MatchedQuote is the verification proof the
// learning loop stamped inside a learned rule's own JSON;
// VerifiedRunID prefers the record's own field and falls
// back to that same stamped block.
type RuleView struct {
	ID            string  `json:"id"`
	Title         string  `json:"title,omitempty"`
	Origin        string  `json:"origin"`
	Status        string  `json:"status"`
	Deleted       bool    `json:"deleted,omitempty"`
	HitsTotal     int     `json:"hits_total"`
	DisputesTotal int     `json:"disputes_total"`
	DisputeRate   float64 `json:"dispute_rate"`
	VerifiedRunID string  `json:"verified_run_id,omitempty"`
	MatchedQuote  string  `json:"matched_quote,omitempty"`
	CreatedAt     string  `json:"created_at,omitempty"`
	UpdatedAt     string  `json:"updated_at,omitempty"`
	LastHitAt     string  `json:"last_hit_at,omitempty"`
}

// RuleVerification mirrors the verification block a
// learned rule carries inside its own JSON (see
// internal/ruleengine/learn.go), read here only to surface
// the proof; the block itself is written by the learner.
type RuleVerification struct {
	Verification struct {
		VerifiedOnRunID string `json:"verified_on_run_id"`
		MatchedQuote    string `json:"matched_quote,omitempty"`
	} `json:"verification"`
}

func ruleViewOf(rec ruleengine.Record) RuleView {
	view := RuleView{
		ID:            rec.ID,
		Origin:        rec.Origin,
		Status:        rec.Status,
		Deleted:       rec.Deleted,
		HitsTotal:     rec.HitsTotal,
		DisputesTotal: rec.DisputesTotal,
		VerifiedRunID: rec.VerifiedRunID,
	}
	if rec.HitsTotal > 0 {
		view.DisputeRate = float64(rec.DisputesTotal) / float64(rec.HitsTotal)
	}
	var probe struct {
		Title string `json:"title"`
	}
	_ = json.Unmarshal(rec.RuleJSON, &probe)
	view.Title = probe.Title
	var ver RuleVerification
	if err := json.Unmarshal(rec.RuleJSON, &ver); err == nil {
		if view.VerifiedRunID == "" {
			view.VerifiedRunID = ver.Verification.VerifiedOnRunID
		}
		view.MatchedQuote = ver.Verification.MatchedQuote
	}
	if !rec.CreatedAt.IsZero() {
		view.CreatedAt = rec.CreatedAt.UTC().Format(time.RFC3339)
	}
	if !rec.UpdatedAt.IsZero() {
		view.UpdatedAt = rec.UpdatedAt.UTC().Format(time.RFC3339)
	}
	if !rec.LastHitAt.IsZero() {
		view.LastHitAt = rec.LastHitAt.UTC().Format(time.RFC3339)
	}
	return view
}

// engineRuleStore resolves the live rule store, or writes
// the plain 503 refusal and returns nil when the engine is
// not available on this server.
func (s *Service) ruleStore(w http.ResponseWriter) *ruleengine.Store {
	if s.host.Engine() == nil {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "the rule engine is not available on this server")
		return nil
	}
	return s.host.Engine().Store()
}

func (s *Service) HandleListEngineRules(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	st := s.ruleStore(w)
	if st == nil {
		return
	}
	recs := st.List()
	views := make([]RuleView, 0, len(recs))
	for _, rec := range recs {
		views = append(views, ruleViewOf(rec))
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"rules": views})
}

// engineRuleStatuses is the closed set the PATCH door
// accepts: the three statuses the store and the eval path
// understand.
var engineRuleStatuses = map[string]bool{
	"active": true, "quarantined": true, "disabled": true,
}

func (s *Service) HandlePatchEngineRule(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	st := s.ruleStore(w)
	if st == nil {
		return
	}
	var body struct {
		Status string `json:"status"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	status := strings.TrimSpace(body.Status)
	if !engineRuleStatuses[status] {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "status must be one of active, quarantined, disabled")
		return
	}
	id := r.PathValue("id")
	rec, found := st.SetStatus(id, status, time.Now().UTC())
	if !found {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "no engine rule carries that id")
		return
	}
	s.host.LogActivity(admin.ID, "engine_rule_status", "engine rule "+id+" set to "+status)
	webapi.WriteJSON(w, http.StatusOK, ruleViewOf(rec))
}

func (s *Service) HandleDeleteEngineRule(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	st := s.ruleStore(w)
	if st == nil {
		return
	}
	id := r.PathValue("id")
	out, found := st.Delete(id, time.Now().UTC())
	if !found {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "no engine rule carries that id")
		return
	}
	resp := map[string]any{"id": id, "removed": out.Removed, "tombstoned": out.Tombstoned}
	if out.Tombstoned {
		// The honest shape of a seed delete: the rule is
		// disabled and tombstoned, and stays that way
		// across restarts; it is not gone from the store.
		resp["status"] = out.Record.Status
		resp["note"] = "seed rules are tombstoned on delete (disabled, marked deleted) so a restart cannot reseed them back to active"
		s.host.LogActivity(admin.ID, "engine_rule_delete", "engine seed rule "+id+" tombstoned by delete")
	} else {
		s.host.LogActivity(admin.ID, "engine_rule_delete", "engine rule "+id+" deleted")
	}
	webapi.WriteJSON(w, http.StatusOK, resp)
}

func (s *Service) HandleEngineStats(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	st := s.ruleStore(w)
	if st == nil {
		return
	}
	webapi.WriteJSON(w, http.StatusOK, st.Stats())
}

// Bundle is the downloadable bundle document: the
// active rules' own JSON, in rule id order, with the
// SHA-256 of the exact rules array bytes so a consumer can
// verify what it downloaded (the bundle sync contract,
// spec 2.5).
type Bundle struct {
	Schema       string            `json:"schema"`
	Version      int               `json:"version"`
	GeneratedAt  string            `json:"generated_at"`
	BundleSHA256 string            `json:"bundle_sha256"`
	Rules        []json.RawMessage `json:"rules"`
}

func (s *Service) HandleEngineBundle(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	st := s.ruleStore(w)
	if st == nil {
		return
	}
	// The bundle carries each active rule's stored JSON
	// byte for byte (List is already in rule id order), so
	// fields the host does not interpret, the verification
	// proof included, survive the download untouched.
	raws := make([]json.RawMessage, 0)
	for _, rec := range st.List() {
		if rec.Status != "active" || rec.Deleted {
			continue
		}
		raws = append(raws, rec.RuleJSON)
	}
	rulesBytes, err := json.Marshal(raws)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "building the engine rule bundle failed")
		return
	}
	sum := sha256.Sum256(rulesBytes)
	bundle := Bundle{
		Schema:       "ccw-engine-rules",
		Version:      1,
		GeneratedAt:  time.Now().UTC().Format(time.RFC3339),
		BundleSHA256: hex.EncodeToString(sum[:]),
		Rules:        raws,
	}
	out, err := json.MarshalIndent(bundle, "", "  ")
	if err != nil {
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "building the engine rule bundle failed")
		return
	}
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Content-Disposition", `attachment; filename="engine-rules-bundle.json"`)
	_, _ = w.Write(append(out, '\n'))
}
