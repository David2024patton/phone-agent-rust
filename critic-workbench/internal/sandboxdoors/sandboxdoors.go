package sandboxdoors

// sandboxdoors is the sandbox stage doors module (Lane F,
// 2026-12-09): the admin doors over the microVM sandbox
// gate-run stage (internal/sandbox): the stage state door
// (GET /api/admin/sandbox-stage), the opt-out switch door
// (PUT /api/admin/sandbox-stage), and the gate-run record
// door (GET /api/admin/sandbox-gate-runs). It follows the
// judgedoors shape: a module-level Attach builds the stage
// once at boot over the workbench database, and the doors
// are methods on a Service behind the Host interface below.
//
// The stage itself is wired here, not in the run path: Lane
// D binds gate runs to findings and calls the stage from run
// execution. Until then the stage is reachable through the
// package-level Stage accessor and exercised by its own
// tests; the doors report its posture honestly either way.

import (
	"encoding/json"
	"errors"
	"net/http"
	"sync"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/sandbox"
	"criticworkbench/internal/surrealdb"
	"criticworkbench/internal/webapi"
)

// state is the one sandbox stage for the whole server: the
// stage is a server-wide facility, wired once at boot by
// Attach.
var state struct {
	mu      sync.RWMutex
	stage   *sandbox.Stage
	sw      *sandbox.Switch
	records *sandbox.Records
	cfg     config.Config
}

// observerSlot lets the cmd wiring hand the stage the app's
// metrics adapter after Attach built the stage: the adapter
// the stage holds reads the current slot at call time.
var observerSlot struct {
	mu  sync.RWMutex
	obs sandbox.Observer
}

// observerAdapter is the sandbox.Observer the stage is built
// with; it forwards to whatever the wiring installed.
type observerAdapter struct{}

func (observerAdapter) ObserveSandboxGate(engine, gate, outcome string, elapsed time.Duration) {
	observerSlot.mu.RLock()
	obs := observerSlot.obs
	observerSlot.mu.RUnlock()
	if obs != nil {
		obs.ObserveSandboxGate(engine, gate, outcome, elapsed)
	}
}

// SetObserver installs the metrics observer (cmd wiring).
func SetObserver(obs sandbox.Observer) {
	observerSlot.mu.Lock()
	defer observerSlot.mu.Unlock()
	observerSlot.obs = obs
}

// Attach builds the sandbox stage over the workbench
// database, mirroring the judgedoors attach. No database
// configured leaves the switch and the record store
// unconfigured: the stage still builds, its posture reads
// the defaults (ON), its records stay in memory only, and
// the switch door refuses writes plainly. An engine that
// cannot be built (the named firecracker fallback) is not a
// boot failure: the stage records candidate runs unavailable
// with the reason, which is the honest degrade.
func Attach(cfg config.Config, log *diag.Logger) {
	var client *surrealdb.Client
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "sandbox_stage_storage_off", "no workbench database configured; the sandbox stage switch and gate-run records cannot persist")
	} else {
		c, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
		if err != nil {
			log.Error("workbench", "sandbox_stage_storage_unavailable", "workbench database configured but the client could not be built; the sandbox stage cannot persist", "error", err.Error())
		} else {
			client = c
		}
	}
	var sw *sandbox.Switch
	var records *sandbox.Records
	if client != nil {
		sw = sandbox.NewSwitch(client, log)
		records = sandbox.NewRecords(client)
	} else {
		sw = sandbox.NewSwitch(nil, log)
		records = sandbox.NewRecords(nil)
	}
	engine, engineErr := sandbox.EngineForConfig(cfg, nil)
	baker := sandbox.NewCLIBaker(cfg.SandboxMSBPath)
	stage := sandbox.NewStage(engine, engineErr, baker, records, sw, cfg.SandboxEnabled, sandbox.OptionsFromConfig(cfg), log, observerAdapter{})
	state.mu.Lock()
	state.stage = stage
	state.sw = sw
	state.records = records
	state.cfg = cfg
	state.mu.Unlock()
	if engineErr != nil {
		log.Warn("workbench", "sandbox_engine_unavailable", "the sandbox engine named in config is not available in this build; candidate runs will record unavailable with the reason", "engine", cfg.SandboxEngine, "error", engineErr.Error())
		return
	}
	log.Verdict("workbench", "sandbox_stage_on", "sandbox gate-run stage is wired", "engine", cfg.SandboxEngine, "image", cfg.SandboxToolchainImage, "enabled_default", cfg.SandboxEnabled)
}

// Stage returns the boot-wired stage, or nil before Attach.
// Lane D's run-path binding reads the stage here.
func Stage() *sandbox.Stage {
	state.mu.RLock()
	defer state.mu.RUnlock()
	return state.stage
}

// Host is the narrow slice of the workbench the sandbox
// doors need: the admin gate, the activity log, the
// diagnostic logger, and the server config.
type Host interface {
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	LogActivity(userID, kind, detail string)
	Log() *diag.Logger
	Config() config.Config
}

// Service is the sandbox doors module.
type Service struct {
	host Host
}

// New builds the sandbox doors over their host.
func New(host Host) *Service {
	return &Service{host: host}
}

// View is the wire shape of the stage state door: the
// posture in force, which layer holds it, and the engine
// the stage would run. No secret material exists on this
// surface at all.
type View struct {
	Enabled         bool   `json:"enabled"`
	PostureReason   string `json:"posture_reason,omitempty"`
	ConfigEnabled   bool   `json:"config_enabled"`
	StoredSaved     bool   `json:"stored_saved"`
	StorageAttached bool   `json:"storage_configured"`
	Engine          string `json:"engine"`
	EngineVersion   string `json:"engine_version,omitempty"`
	ToolchainImage  string `json:"toolchain_image"`
}

// HandleGetSandboxStage serves GET /api/admin/sandbox-stage:
// the stage's posture and engine state. A corrupt stored
// switch setting is named plainly (the PUT door repairs it
// by overwriting), never served as the default position.
func (s *Service) HandleGetSandboxStage(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	s.writeStageView(w, r)
}

// writeStageView serves the stage view to a caller the door
// has already admitted (the GET door directly, the PUT door
// after a successful switch move).
func (s *Service) writeStageView(w http.ResponseWriter, r *http.Request) {
	stage := Stage()
	if stage == nil {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "the sandbox stage is not wired on this server")
		return
	}
	enabled, reason, err := stage.Posture(r.Context())
	if err != nil {
		if errors.Is(err, sandbox.ErrCorruptSetting) {
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "the sandbox stage setting is corrupt: the saved switch position cannot be read; set the sandbox stage switch again to repair it")
			return
		}
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "reading the sandbox stage posture failed")
		return
	}
	state.mu.RLock()
	cfg := state.cfg
	sw := state.sw
	records := state.records
	state.mu.RUnlock()
	_, saved := sw.Current(r.Context())
	view := View{
		Enabled:         enabled,
		PostureReason:   reason,
		ConfigEnabled:   cfg.SandboxEnabled,
		StoredSaved:     saved,
		StorageAttached: records.Configured(),
		Engine:          stage.EngineName(),
		ToolchainImage:  cfg.SandboxToolchainImage,
	}
	if v, verr := stage.EngineVersion(r.Context()); verr == nil {
		view.EngineVersion = v
	}
	webapi.WriteJSON(w, http.StatusOK, view)
}

// HandlePutSandboxStage serves PUT /api/admin/sandbox-stage:
// move the stage switch. The switch ships ON; moving it off
// is the named opt-out, and every candidate run while it is
// off records a labeled bypass rather than skipping quietly.
func (s *Service) HandlePutSandboxStage(w http.ResponseWriter, r *http.Request) {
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
	state.mu.RLock()
	sw := state.sw
	state.mu.RUnlock()
	if sw == nil || !sw.Configured() {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "sandbox stage switch storage is not configured on this server")
		return
	}
	if err := sw.Set(r.Context(), *body.Enabled, admin.ID); err != nil {
		s.host.Log().Error(sandbox.Module, "sandbox_stage_save_failed", "moving the sandbox stage switch failed", "enabled", *body.Enabled, "by_user_id", admin.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "moving the sandbox stage switch failed")
		return
	}
	detail := "sandbox stage switch set off (named opt-out)"
	if *body.Enabled {
		detail = "sandbox stage switch set on"
	}
	s.host.LogActivity(admin.ID, "sandbox_stage_set", detail)
	s.writeStageView(w, r)
}

// HandleListSandboxGateRuns serves GET
// /api/admin/sandbox-gate-runs?run_id=<panel run id>: the
// gate-run records bound to one panel run, oldest first.
// Until Lane D binds runs, a run id with no sandbox work
// returns an empty list, not an error.
func (s *Service) HandleListSandboxGateRuns(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	runID := r.URL.Query().Get("run_id")
	if runID == "" {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "run_id is required")
		return
	}
	state.mu.RLock()
	records := state.records
	state.mu.RUnlock()
	if records == nil || !records.Configured() {
		webapi.WriteJSON(w, http.StatusOK, map[string]any{"configured": false, "records": []sandbox.GateRunRecord{}})
		return
	}
	list, err := records.ListForRun(r.Context(), runID)
	if err != nil {
		s.host.Log().Error(sandbox.Module, "sandbox_gate_runs_list_failed", "listing sandbox gate runs failed", "run_id", runID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "listing sandbox gate runs failed")
		return
	}
	if list == nil {
		list = []sandbox.GateRunRecord{}
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"configured": true, "records": list})
}
