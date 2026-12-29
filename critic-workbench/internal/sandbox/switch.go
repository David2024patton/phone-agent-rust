package sandbox

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/secrets"
)

// The stage switch: the settings surface for David's
// corrected ruling (2026-12-09). The stage is ON by default
// on every run; this switch is the named opt-out, one stored
// setting in the global scope of ccw_setting, in the same
// RecordShape every settings record uses (the judge route
// switch is the model). Flipping it is one record write: no
// restart, no env edit. The deployment-level opt-out beneath
// it is config's SandboxEnabled; either layer off means the
// stage bypasses, and a bypass is always recorded with the
// layer and reason named, never a silent skip.

// SettingKey is the ccw_setting key name the switch record
// lives under, in the global scope.
const SettingKey = "sandbox_stage"

// RecordID is the switch record's key in ccw_setting.
func RecordID() string { return secrets.ScopeGlobal + "--" + SettingKey }

// DefaultEnabled is the posture in force when no setting
// has ever been saved: ON. The stage works from day one;
// the switch exists to be turned off by name, not on.
const DefaultEnabled = true

// ErrCorruptSetting marks a saved switch record that cannot
// be read (does not decode, or its value is empty). It is
// distinct from "never saved" (the default posture, no
// error) and from a store read failure, so a caller can
// refuse loudly instead of silently running on a guessed
// posture.
var ErrCorruptSetting = errors.New("sandbox: the stored sandbox stage setting is corrupt")

type switchBody struct {
	Enabled bool `json:"enabled"`
}

// Switch reads and writes the stage switch over a record
// store. A nil Switch, or one over a nil store, is the
// unconfigured state: reads report the default posture and
// writes refuse, mirroring the judge route switch.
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
			s.log.Error(Module, "sandbox_stage_read_failed", "reading the sandbox stage setting failed; checked callers refuse on this error, and only display surfaces fall back to the default posture", "error", err.Error())
		}
		return DefaultEnabled, false, fmt.Errorf("sandbox: read stage setting: %w", err)
	}
	if !found {
		return DefaultEnabled, false, nil
	}
	var rec secrets.RecordShape
	if err := json.Unmarshal(raw, &rec); err != nil || rec.Value == "" {
		if s.log != nil {
			s.log.Error(Module, "sandbox_stage_decode_failed", "the stored sandbox stage setting did not decode; checked callers refuse on this error, and only display surfaces fall back to the default posture")
		}
		return DefaultEnabled, true, fmt.Errorf("%w: the stored record does not decode", ErrCorruptSetting)
	}
	var body switchBody
	if err := json.Unmarshal([]byte(rec.Value), &body); err != nil {
		if s.log != nil {
			s.log.Error(Module, "sandbox_stage_decode_failed", "the stored sandbox stage setting did not decode; checked callers refuse on this error, and only display surfaces fall back to the default posture")
		}
		return DefaultEnabled, true, fmt.Errorf("%w: the stored record does not decode", ErrCorruptSetting)
	}
	return body.Enabled, true, nil
}

// Current reads the stored posture. The boolean reports
// whether a posture was actually saved, so callers can tell
// "never touched" (default ON) from "deliberately set". A
// corrupt record is logged and read as the default posture
// for display surfaces; the stage's own gate reads through
// CurrentChecked and refuses on corruption rather than
// guessing.
func (s *Switch) Current(ctx context.Context) (bool, bool) {
	enabled, saved, err := s.CurrentChecked(ctx)
	if err != nil {
		return DefaultEnabled, false
	}
	return enabled, saved
}

// Set stores a new posture and emits the switch-change diag
// line naming who moved it.
func (s *Switch) Set(ctx context.Context, enabled bool, byUserID string) error {
	if !s.Configured() {
		return errors.New("sandbox: sandbox stage storage is not configured on this server")
	}
	body, err := json.Marshal(switchBody{Enabled: enabled})
	if err != nil {
		return fmt.Errorf("sandbox: encode stage setting: %w", err)
	}
	rec := secrets.RecordShape{
		ID: RecordID(), Scope: secrets.ScopeGlobal, Key: SettingKey,
		Value: string(body), UpdatedBy: byUserID, UpdatedAt: time.Now().UTC(),
		FormatVersion: 1,
	}
	if err := s.records.Put(ctx, secrets.Table, RecordID(), rec); err != nil {
		return fmt.Errorf("sandbox: store stage setting: %w", err)
	}
	if s.log != nil {
		s.log.Verdict(Module, "sandbox_stage_changed", "the sandbox stage switch moved", "enabled", enabled, "by_user_id", byUserID)
	}
	return nil
}
