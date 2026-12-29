// Package judgeroute owns the server-wide judge route switch
// (2026-11-14, David's order after the hand-done MiMo switch:
// "There should be a switch that we can just switch everything
// real fast"). The switch is one stored setting with three
// positions, and it defines the SERVER route: any run whose
// account resolves to provider "server" judges through the
// position the switch is on. Accounts with their own explicit
// provider profile never consult it.
//
//	local       the local judge (config LocalBaseURL/LocalModel)
//	mimo_paygo  MiMo pay-as-you-go (MIMO_API_KEY_PAYGO)
//	mimo_plan   MiMo Token Plan (MIMO_API_KEY_PLAN)
//
// The setting lives in the ccw_setting table under the global
// scope, in the same RecordShape every settings record uses,
// so flipping it is one record write: no restart, no env file
// edit, no container recreate. This package holds no secret
// values in any output shape: resolution returns the key only
// to the dispatch path that builds the client, and the state
// view carries key-set booleans, never values.
package judgeroute

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/secrets"
)

// Route is one position of the judge route switch.
type Route string

const (
	// Local judges on the local model server.
	Local Route = "local"
	// MiMoPayGo judges on MiMo's pay-as-you-go route.
	MiMoPayGo Route = "mimo_paygo"
	// MiMoPlan judges on MiMo's Token Plan route.
	MiMoPlan Route = "mimo_plan"
)

// Default is the position in force when no setting has ever
// been saved. It is the pay-as-you-go position because that is
// the route the server was switched to by hand the night the
// switch was ordered, and because a MiMo position with no key
// of its own resolves through the legacy pair (see Inputs),
// which keeps a deployment that only ever set the legacy pair
// judging exactly as it did before the switch existed.
const Default = MiMoPayGo

// All lists every position, in the order the admin surface
// presents them.
func All() []Route { return []Route{Local, MiMoPayGo, MiMoPlan} }

// Valid reports whether r is one of the three positions.
func Valid(r Route) bool {
	switch r {
	case Local, MiMoPayGo, MiMoPlan:
		return true
	}
	return false
}

// Parse normalizes a caller-supplied position (trimmed,
// lowercased) and reports whether it names a real one.
func Parse(raw string) (Route, bool) {
	r := Route(strings.ToLower(strings.TrimSpace(raw)))
	return r, Valid(r)
}

// SettingKey is the ccw_setting key name the switch record
// lives under, in the global scope.
const SettingKey = "judge_route"

// RecordID is the switch record's key in ccw_setting: the
// global scope and the key name, joined the way every record
// in that table is keyed.
func RecordID() string { return secrets.ScopeGlobal + "--" + SettingKey }

// settingBody is the JSON stored in the record's Value field.
type settingBody struct {
	Route Route `json:"route"`
}

// Service reads and writes the switch over a record store.
// A nil Service, or one built over a nil store, is the
// unconfigured state: reads report the default position and
// writes refuse, mirroring how provider profiles behave with
// no database configured.
type Service struct {
	records secrets.RecordStore
	log     *diag.Logger
}

// New builds a Service over the workbench record store.
func New(records secrets.RecordStore, log *diag.Logger) *Service {
	return &Service{records: records, log: log}
}

// Configured reports whether the switch can persist.
func (s *Service) Configured() bool { return s != nil && s.records != nil }

// ErrCorruptSetting marks a saved judge route record that
// cannot be read as a position: the record does not decode,
// its value is empty, or it names a position this build does
// not know (data integrity lane item 8, Critic 3,
// 2026-12-06). It is distinct from "no record was ever saved"
// (the default position, no error) and from a store read
// failure (returned wrapped, never as this sentinel), so a
// caller can tell a corrupt setting apart from both and
// refuse loudly instead of silently judging on the default.
var ErrCorruptSetting = errors.New("judgeroute: the stored judge route setting is corrupt")

// CurrentChecked is Current with the failure modes named.
// A missing record returns (Default, false, nil). A corrupt
// saved record returns ErrCorruptSetting (wrapped): the
// caller decides whether to refuse; the lenient Current
// wrapper below keeps the old read-as-default behavior for
// display surfaces. A store read failure returns the wrapped
// read error. The diag lines for both failure modes are
// emitted here, so every caller gets them exactly once.
func (s *Service) CurrentChecked(ctx context.Context) (Route, bool, error) {
	if !s.Configured() {
		return Default, false, nil
	}
	raw, found, err := s.records.Get(ctx, secrets.Table, RecordID())
	if err != nil {
		s.log.Error("judgeroute", "judge_route_read_failed", "reading the judge route setting failed; the default position is in force", "error", err.Error())
		return Default, false, fmt.Errorf("judgeroute: read setting: %w", err)
	}
	if !found {
		return Default, false, nil
	}
	var rec secrets.RecordShape
	if err := json.Unmarshal(raw, &rec); err != nil || rec.Value == "" {
		s.log.Error("judgeroute", "judge_route_decode_failed", "the stored judge route did not decode; the default position is in force")
		return Default, true, fmt.Errorf("%w: the stored record does not decode", ErrCorruptSetting)
	}
	var body settingBody
	if err := json.Unmarshal([]byte(rec.Value), &body); err != nil || !Valid(body.Route) {
		s.log.Error("judgeroute", "judge_route_decode_failed", "the stored judge route names no known position; the default position is in force")
		return Default, true, fmt.Errorf("%w: the stored record names no known position", ErrCorruptSetting)
	}
	return body.Route, true, nil
}

// Current reads the stored position. The boolean reports
// whether a position was actually saved: an unsaved switch
// reads as Default with saved false, so callers can tell
// "never touched" from "deliberately set". A record that
// fails to decode, or names a position this build does not
// know, is logged and read as unsaved rather than served
// broken, the same discipline provider profiles use. That
// leniency is for display surfaces: the dispatch path reads
// through CurrentChecked and refuses on a corrupt setting
// (data integrity lane item 8), so no run silently judges on
// the default position behind a broken record.
func (s *Service) Current(ctx context.Context) (Route, bool) {
	route, saved, err := s.CurrentChecked(ctx)
	if err != nil {
		return Default, false
	}
	return route, saved
}

// Set validates and stores a new position, then emits the
// switch-change diag line naming the position and who moved
// it. Key values are never part of this path.
func (s *Service) Set(ctx context.Context, route Route, byUserID string) error {
	if !Valid(route) {
		return fmt.Errorf("judgeroute: %q is not a judge route position (local, mimo_paygo, mimo_plan)", string(route))
	}
	if !s.Configured() {
		return errors.New("judgeroute: judge route storage is not configured on this server")
	}
	body, err := json.Marshal(settingBody{Route: route})
	if err != nil {
		return fmt.Errorf("judgeroute: encode setting: %w", err)
	}
	rec := secrets.RecordShape{
		ID: RecordID(), Scope: secrets.ScopeGlobal, Key: SettingKey,
		Value: string(body), UpdatedBy: byUserID, UpdatedAt: time.Now().UTC(),
		FormatVersion: 1,
	}
	if err := s.records.Put(ctx, secrets.Table, RecordID(), rec); err != nil {
		return fmt.Errorf("judgeroute: store setting: %w", err)
	}
	s.log.Verdict("judgeroute", "judge_route_changed", "the server judge route switch moved", "route", string(route), "by_user_id", byUserID)
	return nil
}

// Inputs carries the server configuration one position
// resolves against: endpoints, models, and keys. Keys enter
// only here and leave only in a Resolved handed to the
// dispatch path; nothing in this package logs them or puts
// them in a view.
//
// LegacyKey and LegacyBaseURL are the pre-switch pair
// (MIMO_API_KEY and MIMO_BASE_URL, with the settings-store key
// already preferred over the env value by the caller). A MiMo
// position whose own key is unset resolves through the legacy
// pair as a pair: the legacy key at the legacy host. That is
// what keeps a deployment that never split its keys judging
// exactly as it did before the switch existed, and it is the
// documented fallback, never a silent mix of one route's key
// with another route's host.
type Inputs struct {
	LocalBaseURL string
	LocalModel   string
	MiMoModel    string

	PayGoBaseURL string
	PayGoKey     string
	PlanBaseURL  string
	PlanKey      string

	LegacyBaseURL string
	LegacyKey     string
}

// KeySource names where a resolved MiMo key came from, for
// diag lines: the position's own key, the legacy pair, or
// none. It never carries a value.
type KeySource string

const (
	KeySourceOwn       KeySource = "route"
	KeySourceLegacy    KeySource = "legacy"
	KeySourceNone      KeySource = "none"
	KeySourceNotNeeded KeySource = "not_needed"
)

// Resolved is one position resolved against Inputs: the
// endpoint, model, and key a client is built from. APIKey is
// the only secret-bearing field in this package and it exists
// for the dispatch path alone; views are built from State.
type Resolved struct {
	Route     Route
	Endpoint  string
	Model     string
	APIKey    string
	KeySet    bool
	KeySource KeySource
}

// Resolve resolves one position. The local position needs no
// key and reports KeySet true: it has everything it needs.
func Resolve(route Route, in Inputs) Resolved {
	switch route {
	case Local:
		return Resolved{
			Route: Local, Endpoint: in.LocalBaseURL, Model: in.LocalModel,
			KeySet: true, KeySource: KeySourceNotNeeded,
		}
	case MiMoPlan:
		return resolveMiMo(MiMoPlan, in.PlanBaseURL, in.PlanKey, in)
	default:
		return resolveMiMo(MiMoPayGo, in.PayGoBaseURL, in.PayGoKey, in)
	}
}

func resolveMiMo(route Route, baseURL, key string, in Inputs) Resolved {
	out := Resolved{Route: route, Model: in.MiMoModel, Endpoint: baseURL, KeySource: KeySourceNone}
	if key != "" {
		out.APIKey = key
		out.KeySet = true
		out.KeySource = KeySourceOwn
		return out
	}
	if in.LegacyKey != "" {
		// The pair falls back together: the legacy key is
		// only valid at the legacy host.
		out.APIKey = in.LegacyKey
		out.Endpoint = in.LegacyBaseURL
		out.KeySet = true
		out.KeySource = KeySourceLegacy
	}
	return out
}

// State is the admin view of one position: everything the
// switch surface shows, with the key reduced to set or unset.
type State struct {
	Route    Route  `json:"route"`
	Endpoint string `json:"endpoint"`
	Model    string `json:"model"`
	KeySet   bool   `json:"key_set"`
}

// States resolves every position into its admin view. The
// resolved keys are discarded here, on purpose: this is the
// only shape a read door serves.
func States(in Inputs) []State {
	out := make([]State, 0, len(All()))
	for _, r := range All() {
		res := Resolve(r, in)
		out = append(out, State{
			Route: res.Route, Endpoint: res.Endpoint,
			Model: res.Model, KeySet: res.KeySet,
		})
	}
	return out
}
