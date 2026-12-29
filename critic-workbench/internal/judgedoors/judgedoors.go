package judgedoors

// judgedoors is the judge route doors module (modularity
// lane, Lane 8, Critic 8): the server-wide judge route switch
// doors (GET and PUT /api/admin/judge-route) and the panel
// status door (GET /api/panel/status), split out of the flat
// workbench package behind the Host interface below.
//
// The switch state itself lives in the Switch struct: the
// judge switch is one server-wide position by design, wired
// once at boot by Attach, and the module owns it in a struct
// with methods instead of the bare store pointer the flat
// package carried. Tests swap the store through SetStore,
// the same seam discipline the flat package's variable had.

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"sync"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/surrealdb"
	"criticworkbench/internal/webapi"
)

// Switch is the judge route switch's owned state: the store
// the position persists in, guarded for the boot wiring and
// the test seam that replace it.
type Switch struct {
	mu    sync.RWMutex
	store *judgeroute.Service
}

// state is the one switch for the whole server: the judge
// route is a server-wide position, so the module holds
// exactly one.
var state = &Switch{}

// Attach builds the switch store over the workbench
// database, mirroring the provider profile attach. No
// database configured leaves the store nil: reads then
// report the default position and writes refuse plainly.
func Attach(cfg config.Config, log *diag.Logger) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "judge_route_off", "no workbench database configured; the judge route switch cannot persist and stays on its default position")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "judge_route_unavailable", "workbench database configured but the client could not be built; the judge route switch cannot persist", "error", err.Error())
		return
	}
	store := judgeroute.New(client, log)
	state.SetStore(store)
	route, saved := store.Current(context.Background())
	log.Verdict("workbench", "judge_route_on", "judge route switch storage is configured", "route", string(route), "saved", saved)
}

// SetStore replaces the switch store. Boot wiring calls it
// through Attach; tests call it to stand the switch on a fake
// store, restoring the previous store when they finish.
func (s *Switch) SetStore(store *judgeroute.Service) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.store = store
}

// Store returns the switch store, or nil when no database is
// configured.
func (s *Switch) Store() *judgeroute.Service {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return s.store
}

// Current reads the switch position in force, the default
// position when no store is wired.
func (s *Switch) Current(ctx context.Context) judgeroute.Route {
	store := s.Store()
	if store == nil {
		return judgeroute.Default
	}
	route, _ := store.Current(ctx)
	return route
}

// CurrentChecked is the strict read: it surfaces a corrupt
// saved setting as judgeroute.ErrCorruptSetting.
func (s *Switch) CurrentChecked(ctx context.Context) (judgeroute.Route, bool, error) {
	store := s.Store()
	if store == nil {
		return judgeroute.Default, false, nil
	}
	return store.CurrentChecked(ctx)
}

// Configured reports whether the switch can persist.
func (s *Switch) Configured() bool {
	store := s.Store()
	return store != nil && store.Configured()
}

// Set moves the switch and persists the new position.
func (s *Switch) Set(ctx context.Context, route judgeroute.Route, byUserID string) error {
	store := s.Store()
	if store == nil {
		return errors.New("judge route storage is not configured")
	}
	return store.Set(ctx, route, byUserID)
}

// Current is the package-level read of the one switch.
func Current(ctx context.Context) judgeroute.Route { return state.Current(ctx) }

// CurrentChecked is the package-level strict read of the one
// switch.
func CurrentChecked(ctx context.Context) (judgeroute.Route, bool, error) {
	return state.CurrentChecked(ctx)
}

// Configured reports whether the one switch can persist.
func Configured() bool { return state.Configured() }

// Store returns the one switch's store (test seam and boot
// wiring read it here).
func Store() *judgeroute.Service { return state.Store() }

// SetStore replaces the one switch's store (boot wiring and
// the test seam).
func SetStore(store *judgeroute.Service) { state.SetStore(store) }

// Set moves the one switch (the test seam writes through it
// after SetStore).
func Set(ctx context.Context, route judgeroute.Route, byUserID string) error {
	return state.Set(ctx, route, byUserID)
}

// Inputs assembles the resolution inputs from the server
// config. The legacy pair is the pre-switch MIMO_API_KEY /
// MIMO_BASE_URL, with the settings-store key already
// preferred over the env value by the caller, the same
// precedence buildPanelRunner has always applied; judgeroute
// documents the pair as the fallback a MiMo position with no
// key of its own resolves through.
func Inputs(cfg config.Config, legacyKey string) judgeroute.Inputs {
	return judgeroute.Inputs{
		LocalBaseURL:  cfg.LocalBaseURL,
		LocalModel:    cfg.LocalModel,
		MiMoModel:     cfg.MiMoModel,
		PayGoBaseURL:  cfg.MiMoPayGoBaseURL,
		PayGoKey:      cfg.MiMoPayGoAPIKey,
		PlanBaseURL:   cfg.MiMoPlanBaseURL,
		PlanKey:       cfg.MiMoPlanAPIKey,
		LegacyBaseURL: cfg.MiMoBaseURL,
		LegacyKey:     legacyKey,
	}
}

// View is the wire shape of both judge route doors: the
// current position and every position's state.
type View struct {
	Route  string             `json:"route"`
	Routes []judgeroute.State `json:"routes"`
}

// ViewFor builds the door view for the switch as it stands.
func ViewFor(ctx context.Context, inputs judgeroute.Inputs) View {
	return View{
		Route:  string(Current(ctx)),
		Routes: judgeroute.States(inputs),
	}
}

// Host is the narrow slice of the workbench the judge doors
// need: the admin gate, the request authentication, the
// activity log, the diagnostic logger, and the resolution
// inputs the app assembles from its config and settings.
type Host interface {
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	AuthenticateUser(r *http.Request) (auth.User, error)
	LogActivity(userID, kind, detail string)
	Log() *diag.Logger
	JudgeRouteInputs(ctx context.Context) judgeroute.Inputs
}

// Service is the judge doors module.
type Service struct {
	host Host
}

// New builds the judge doors over their host.
func New(host Host) *Service {
	return &Service{host: host}
}

// HandleGetJudgeRoute serves GET /api/admin/judge-route: the
// current position plus every position's endpoint, model,
// and key-set state (never a key value).
func (s *Service) HandleGetJudgeRoute(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	// Corrupt setting (data integrity lane item 8): the admin
	// door that exists to repair the switch names the
	// corruption plainly instead of serving the default
	// position as if it were the saved one. Setting a new
	// position (the PUT door) overwrites the broken record.
	if Store() != nil {
		if _, _, err := CurrentChecked(r.Context()); err != nil && errors.Is(err, judgeroute.ErrCorruptSetting) {
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "the judge route setting is corrupt: the saved switch position cannot be read; set the judge route again to repair it")
			return
		}
	}
	webapi.WriteJSON(w, http.StatusOK, ViewFor(r.Context(), s.host.JudgeRouteInputs(r.Context())))
}

// HandlePutJudgeRoute serves PUT /api/admin/judge-route:
// move the switch to the named position.
func (s *Service) HandlePutJudgeRoute(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	var body struct {
		Route string `json:"route"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	route, valid := judgeroute.Parse(body.Route)
	if !valid {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "route must be one of local, mimo_paygo, mimo_plan")
		return
	}
	if !Configured() {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "judge route storage is not configured on this server")
		return
	}
	if err := Set(r.Context(), route, admin.ID); err != nil {
		s.host.Log().Error("judgeroute", "judge_route_save_failed", "moving the judge route switch failed", "route", string(route), "by_user_id", admin.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "moving the judge route switch failed")
		return
	}
	s.host.LogActivity(admin.ID, "judge_route_set", "judge route set to "+string(route))
	webapi.WriteJSON(w, http.StatusOK, ViewFor(r.Context(), s.host.JudgeRouteInputs(r.Context())))
}

// HandlePanelStatus serves GET /api/panel/status: whether
// the critic panel can judge right now, and which model it
// would run. The answer resolves through the judge route
// switch (API contracts lane item 33, Critic 5, 2026-12-07):
// the position in force decides what "configured" means and
// which model is reported. panel_configured is the one field
// (the "configured" alias that rode along for one release was
// removed as shim S2 of the modularity lane). No key material
// is ever returned.
func (s *Service) HandlePanelStatus(w http.ResponseWriter, r *http.Request) {
	if _, err := s.host.AuthenticateUser(r); err != nil {
		s.host.Log().Refuse("api", "panel_status_auth_refused", "panel status refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	position := Current(r.Context())
	res := judgeroute.Resolve(position, s.host.JudgeRouteInputs(r.Context()))
	// Configured means the resolved route can actually judge:
	// it has an endpoint, and (on the keyed MiMo positions) a
	// key. The local position needs no key; Resolve reports
	// KeySet true for it, so the endpoint is its whole test.
	configured := res.KeySet && res.Endpoint != ""
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"panel_configured": configured,
		"route":            string(position),
		"model":            res.Model,
	})
}
