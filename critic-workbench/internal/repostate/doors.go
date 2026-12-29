package repostate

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

// The repo state doors: the admin surface over the state
// records, the brief, and the incremental switch. GET
// /api/admin/repo-state serves one repo's state record (by
// the repo identity), GET /api/admin/repo-state/brief
// serves the brief alone, and GET and PUT
// /api/admin/incremental-checking serve and move the
// switch posture, all in the sibling doors' shape
// (internal/packroute, internal/traindata).
//
// Error codes (the parent publishes them at landing):
// repo_state_unconfigured (503, no state store attached),
// repo_state_not_found (404, the named repo has no state
// record), repo_state_bad_request (400, the repo identity
// is missing or not shaped like owner/repo, or a PUT body
// carries no enabled boolean), and
// incremental_checking_unconfigured (503, a PUT with no
// switch storage attached).

// Host is what the repo state doors need from the app: the
// admin gate, the activity log, the diag logger, and the
// config the posture view resolves from.
type Host interface {
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	LogActivity(userID, kind, detail string)
	Log() *diag.Logger
	Config() config.Config
}

// Doors is the repo state doors' handler set. The app
// builds one lazily and registers its handlers.
type Doors struct {
	host Host
}

// NewDoors builds the doors over the app's host surface.
func NewDoors(host Host) *Doors {
	return &Doors{host: host}
}

// StateView is the wire shape of the state door: the
// record's headline facts (never the brief body; the brief
// has its own door) plus the incremental posture in force.
type StateView struct {
	RepoKey         string    `json:"repo_key"`
	BaselineCommit  string    `json:"baseline_commit,omitempty"`
	WatermarkCommit string    `json:"watermark_commit,omitempty"`
	BriefVersion    int       `json:"brief_version"`
	InventoryFiles  int       `json:"inventory_files"`
	InventoryAt     time.Time `json:"inventory_at,omitempty"`
	RunsAdvanced    int       `json:"runs_advanced"`
	RunIDs          []string  `json:"run_ids,omitempty"`
	CreatedAt       time.Time `json:"created_at"`
	UpdatedAt       time.Time `json:"updated_at"`
	Enabled         bool      `json:"incremental_enabled"`
	OffLayer        string    `json:"incremental_off_layer,omitempty"`
}

// BriefView is the wire shape of the brief door: the
// brief text and the version a run record names.
type BriefView struct {
	RepoKey      string `json:"repo_key"`
	BriefVersion int    `json:"brief_version"`
	Brief        string `json:"brief"`
}

// repoKeyParam reads and canonicalizes the repo query
// parameter, writing the refusal when it is missing or not
// shaped like owner/repo.
func (d *Doors) repoKeyParam(w http.ResponseWriter, r *http.Request) (string, bool) {
	raw := r.URL.Query().Get("repo")
	key, ok := CanonicalKey(raw)
	if !ok {
		webapi.WriteAPIError(w, http.StatusBadRequest, "repo_state_bad_request", "the repo query parameter must name a repo identity shaped like owner/repo")
		return "", false
	}
	return key, true
}

// loadState loads the named repo's state for a door,
// writing the unconfigured and not-found refusals itself.
func (d *Doors) loadState(w http.ResponseWriter, r *http.Request, key string) (State, bool) {
	states := States()
	if states == nil || !states.Configured() {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "repo_state_unconfigured", "repo state storage is not configured on this server")
		return State{}, false
	}
	st, found, err := states.Load(r.Context(), key)
	if err != nil {
		d.host.Log().Error(Module, "repo_state_read_failed", "reading a repo state for the door failed", "repo", key, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "reading the repo state failed")
		return State{}, false
	}
	if !found {
		webapi.WriteAPIError(w, http.StatusNotFound, "repo_state_not_found", "no state record exists for repo "+key+"; a repo gains one at its first pack-fed run")
		return State{}, false
	}
	return st, true
}

// HandleGetRepoState serves GET /api/admin/repo-state?repo=
// owner/repo: the repo's state record headline.
func (d *Doors) HandleGetRepoState(w http.ResponseWriter, r *http.Request) {
	if _, ok := d.host.RequireAdmin(w, r); !ok {
		return
	}
	key, ok := d.repoKeyParam(w, r)
	if !ok {
		return
	}
	st, ok := d.loadState(w, r, key)
	if !ok {
		return
	}
	enabled, layer := true, LayerNone
	if sw := AttachedSwitch(); sw != nil {
		if on, offLayer, err := sw.Posture(r.Context(), d.host.Config().IncrementalCheckingEnabled); err == nil {
			enabled, layer = on, offLayer
		}
	}
	webapi.WriteJSON(w, http.StatusOK, StateView{
		RepoKey:         st.RepoKey,
		BaselineCommit:  st.BaselineCommit,
		WatermarkCommit: st.WatermarkCommit,
		BriefVersion:    st.BriefVersion,
		InventoryFiles:  len(st.Inventory),
		InventoryAt:     st.InventoryAt,
		RunsAdvanced:    st.RunsAdvanced,
		RunIDs:          st.RunIDs,
		CreatedAt:       st.CreatedAt,
		UpdatedAt:       st.UpdatedAt,
		Enabled:         enabled,
		OffLayer:        layer,
	})
}

// HandleGetRepoBrief serves GET
// /api/admin/repo-state/brief?repo=owner/repo: the living
// brief alone, text and version.
func (d *Doors) HandleGetRepoBrief(w http.ResponseWriter, r *http.Request) {
	if _, ok := d.host.RequireAdmin(w, r); !ok {
		return
	}
	key, ok := d.repoKeyParam(w, r)
	if !ok {
		return
	}
	st, ok := d.loadState(w, r, key)
	if !ok {
		return
	}
	webapi.WriteJSON(w, http.StatusOK, BriefView{
		RepoKey:      st.RepoKey,
		BriefVersion: st.BriefVersion,
		Brief:        st.Brief,
	})
}

// PostureView is the wire shape of the incremental checking
// posture door, in the sibling switches' shape: the posture
// in force, the layer holding it off when it is off, and
// the two layers' own states.
type PostureView struct {
	Enabled           bool   `json:"enabled"`
	OffLayer          string `json:"off_layer,omitempty"`
	ConfigEnabled     bool   `json:"config_enabled"`
	StoredSaved       bool   `json:"stored_saved"`
	StorageConfigured bool   `json:"storage_configured"`
}

// HandleGetIncremental serves GET
// /api/admin/incremental-checking: the posture in force. A
// corrupt stored switch setting is named plainly (the PUT
// door repairs it by overwriting), never served as the
// default position.
func (d *Doors) HandleGetIncremental(w http.ResponseWriter, r *http.Request) {
	if _, ok := d.host.RequireAdmin(w, r); !ok {
		return
	}
	d.writePostureView(w, r)
}

// writePostureView serves the posture view to a caller the
// door has already admitted (the GET door directly, the PUT
// door after a successful switch move).
func (d *Doors) writePostureView(w http.ResponseWriter, r *http.Request) {
	sw := AttachedSwitch()
	cfg := d.host.Config()
	enabled, layer, err := sw.Posture(r.Context(), cfg.IncrementalCheckingEnabled)
	if err != nil {
		if errors.Is(err, ErrCorruptSetting) {
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "the incremental checking setting is corrupt: the saved switch position cannot be read; set the incremental checking switch again to repair it")
			return
		}
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "reading the incremental checking posture failed")
		return
	}
	_, saved := sw.Current(r.Context())
	webapi.WriteJSON(w, http.StatusOK, PostureView{
		Enabled:           enabled,
		OffLayer:          layer,
		ConfigEnabled:     cfg.IncrementalCheckingEnabled,
		StoredSaved:       saved,
		StorageConfigured: sw.Configured(),
	})
}

// HandlePutIncremental serves PUT
// /api/admin/incremental-checking: move the stored
// incremental switch. The switch ships ON; moving it off
// is the named opt-out, and every whole-repo run while it
// is off packs exactly as before the lane, with the opt-out
// named on its record.
func (d *Doors) HandlePutIncremental(w http.ResponseWriter, r *http.Request) {
	admin, ok := d.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	var body struct {
		Enabled *bool `json:"enabled"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil || body.Enabled == nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "repo_state_bad_request", "body must carry an enabled boolean")
		return
	}
	sw := AttachedSwitch()
	if sw == nil || !sw.Configured() {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "incremental_checking_unconfigured", "incremental checking switch storage is not configured on this server")
		return
	}
	if err := sw.Set(r.Context(), *body.Enabled, admin.ID); err != nil {
		d.host.Log().Error(Module, "incremental_checking_save_failed", "moving the incremental checking switch failed", "enabled", *body.Enabled, "by_user_id", admin.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "moving the incremental checking switch failed")
		return
	}
	detail := "incremental checking switch set off (named opt-out)"
	if *body.Enabled {
		detail = "incremental checking switch set on"
	}
	d.host.LogActivity(admin.ID, "incremental_checking_set", detail)
	d.writePostureView(w, r)
}
