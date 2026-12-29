package repostate

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/secrets"
)

// The incremental checking switch: the house switch pattern
// (internal/packroute, shape for shape). One stored setting
// in the global scope of ccw_setting under the key
// incremental_checking, over config's
// IncrementalCheckingEnabled as the deployment-level
// opt-out beneath it. The behavior ships ON per the owner's
// standing pack posture; the switch is the named opt-out,
// and an opted-out run's record says it ran full by opt-out
// naming the layer. It is never a silent skip.

// SettingKey is the ccw_setting key name the switch record
// lives under, in the global scope.
const SettingKey = "incremental_checking"

// RecordID is the switch record's key in ccw_setting.
func RecordID() string { return secrets.ScopeGlobal + "--" + SettingKey }

// DefaultEnabled is the posture in force when no setting
// has ever been saved: ON. Incremental checking works from
// day one; the switch exists to be turned off by name, not
// on.
const DefaultEnabled = true

// The opt-out layer names Posture returns: which layer
// holds the behavior off. Empty means it is on.
const (
	LayerNone   = ""
	LayerConfig = "config"
	LayerStored = "stored"
)

// ErrCorruptSetting marks a saved switch record that cannot
// be read (does not decode, or its value is empty). It is
// distinct from "never saved" (the default posture, no
// error) and from a store read failure, so a caller can
// refuse loudly instead of silently running on a guessed
// posture.
var ErrCorruptSetting = errors.New("repostate: the stored incremental checking setting is corrupt")

type switchBody struct {
	Enabled bool `json:"enabled"`
}

// Switch reads and writes the incremental checking switch
// over a record store. A nil Switch, or one over a nil
// store, is the unconfigured state: reads report the
// default posture and writes refuse, mirroring the pack
// pipeline switch.
type Switch struct {
	records secrets.RecordStore
	log     *diag.Logger
}

// NewSwitch builds the switch over the workbench record
// store.
func NewSwitch(records secrets.RecordStore, log *diag.Logger) *Switch {
	return &Switch{records: records, log: log}
}

// Configured reports whether the switch can persist.
func (s *Switch) Configured() bool { return s != nil && s.records != nil }

// CurrentChecked is Current with the failure modes named.
// A missing record returns (DefaultEnabled, false, nil). A
// corrupt saved record returns ErrCorruptSetting (wrapped).
// A store read failure returns the wrapped read error.
func (s *Switch) CurrentChecked(ctx context.Context) (bool, bool, error) {
	if !s.Configured() {
		return DefaultEnabled, false, nil
	}
	raw, found, err := s.records.Get(ctx, secrets.Table, RecordID())
	if err != nil {
		if s.log != nil {
			s.log.Error(Module, "incremental_checking_read_failed", "reading the incremental checking setting failed; checked callers refuse on this error, and only display surfaces fall back to the default posture", "error", err.Error())
		}
		return DefaultEnabled, false, fmt.Errorf("repostate: read incremental checking setting: %w", err)
	}
	if !found {
		return DefaultEnabled, false, nil
	}
	var rec secrets.RecordShape
	if err := json.Unmarshal(raw, &rec); err != nil || rec.Value == "" {
		if s.log != nil {
			s.log.Error(Module, "incremental_checking_decode_failed", "the stored incremental checking setting did not decode; checked callers refuse on this error, and only display surfaces fall back to the default posture")
		}
		return DefaultEnabled, true, fmt.Errorf("%w: the stored record does not decode", ErrCorruptSetting)
	}
	var body switchBody
	if err := json.Unmarshal([]byte(rec.Value), &body); err != nil {
		if s.log != nil {
			s.log.Error(Module, "incremental_checking_decode_failed", "the stored incremental checking setting did not decode; checked callers refuse on this error, and only display surfaces fall back to the default posture")
		}
		return DefaultEnabled, true, fmt.Errorf("%w: the stored record does not decode", ErrCorruptSetting)
	}
	return body.Enabled, true, nil
}

// Current reads the stored posture. The boolean reports
// whether a posture was actually saved, so callers can tell
// "never touched" (default ON) from "deliberately set". A
// corrupt record is logged and read as the default posture
// for display surfaces; the run path reads through
// CurrentChecked (via Posture) and refuses on corruption
// rather than guessing.
func (s *Switch) Current(ctx context.Context) (bool, bool) {
	enabled, saved, err := s.CurrentChecked(ctx)
	if err != nil {
		return DefaultEnabled, false
	}
	return enabled, saved
}

// Posture resolves the incremental posture across both
// layers: the deployment config opt-out beneath the stored
// switch. It returns the effective posture and the layer
// holding it off (LayerConfig or LayerStored; LayerNone
// when on). A corrupt stored record or a store read
// failure is an error: the run path is a checked caller and
// refuses rather than dispatching on a guessed posture.
func (s *Switch) Posture(ctx context.Context, configEnabled bool) (bool, string, error) {
	if !configEnabled {
		return false, LayerConfig, nil
	}
	enabled, _, err := s.CurrentChecked(ctx)
	if err != nil {
		return DefaultEnabled, LayerNone, err
	}
	if !enabled {
		return false, LayerStored, nil
	}
	return true, LayerNone, nil
}

// Set stores a new posture and emits the switch-change
// diag line naming who moved it.
func (s *Switch) Set(ctx context.Context, enabled bool, byUserID string) error {
	if !s.Configured() {
		return errors.New("repostate: incremental checking storage is not configured on this server")
	}
	body, err := json.Marshal(switchBody{Enabled: enabled})
	if err != nil {
		return fmt.Errorf("repostate: encode incremental checking setting: %w", err)
	}
	rec := secrets.RecordShape{
		ID: RecordID(), Scope: secrets.ScopeGlobal, Key: SettingKey,
		Value: string(body), UpdatedBy: byUserID, UpdatedAt: time.Now().UTC(),
		FormatVersion: 1,
	}
	if err := s.records.Put(ctx, secrets.Table, RecordID(), rec); err != nil {
		return fmt.Errorf("repostate: store incremental checking setting: %w", err)
	}
	if s.log != nil {
		s.log.Verdict(Module, "incremental_checking_changed", "the incremental checking switch moved", "enabled", enabled, "by_user_id", byUserID)
	}
	return nil
}
