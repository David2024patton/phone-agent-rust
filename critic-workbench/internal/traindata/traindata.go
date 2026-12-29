package traindata

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/secrets"
)

// traindata is the training dataset export module (Wave 2
// Lane H, 2026-12-09): it sweeps the critic-log records an
// operator keeps in the configured source directory and
// writes a JSONL dataset file holding ONLY the rows those
// records mark train_ready, each row in the critic log's
// train triple shape (docs/critic-log: a messages array of
// system, user, assistant, the Glimmer dataset shape).
//
// What marks a row ready is the record's own marks, never
// this module's invention: train_ready true, fix_status
// "fixed", and recheck "zero", with a well-formed train
// triple. The running workbench holds no fix or recheck
// state for the findings it produces (store.Finding carries
// no such fields), so a sweep over an empty source exports
// zero rows honestly. The feeder is Lane K: its per-repo
// delta rechecks write the critic-log records that carry
// the marks, and this module picks them up on the next
// sweep.
//
// Two triggers run a sweep: panel run close (automatic,
// through NotifyRunClosed, behind the switch below) and the
// admin door (on demand). The switch is the house pattern,
// the packroute shape: ON by default, a named opt-out in
// two layers, the stored ccw_setting record (key
// train_export, global scope) over config's
// TrainExportEnabled deployment opt-out. Either layer off
// silences the run-close trigger and refuses the door's
// export by name; it is never a silent skip.

// Module is the diag module name for this package's lines.
const Module = "traindata"

// SettingKey is the ccw_setting key name the switch record
// lives under, in the global scope.
const SettingKey = "train_export"

// RecordID is the switch record's key in ccw_setting.
func RecordID() string { return secrets.ScopeGlobal + "--" + SettingKey }

// DefaultEnabled is the posture in force when no setting
// has ever been saved: ON. The export works from day one;
// the switch exists to be turned off by name, not on.
const DefaultEnabled = true

// The opt-out layer names Posture returns: which layer holds
// the export off. Empty means the export is on.
const (
	LayerNone   = ""
	LayerConfig = "config"
	LayerStored = "stored"
)

// ErrCorruptSetting marks a saved switch record that cannot
// be read (does not decode, or its value is empty). It is
// distinct from "never saved" (the default posture, no
// error) and from a store read failure, so a caller can
// refuse loudly instead of silently exporting on a guessed
// posture.
var ErrCorruptSetting = errors.New("traindata: the stored train export setting is corrupt")

type switchBody struct {
	Enabled bool `json:"enabled"`
}

// Switch reads and writes the export switch over a record
// store. A nil Switch, or one over a nil store, is the
// unconfigured state: reads report the default posture and
// writes refuse, mirroring the packroute switch.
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
			s.log.Error(Module, "train_export_read_failed", "reading the train export setting failed; checked callers refuse on this error, and only display surfaces fall back to the default posture", "error", err.Error())
		}
		return DefaultEnabled, false, fmt.Errorf("traindata: read export setting: %w", err)
	}
	if !found {
		return DefaultEnabled, false, nil
	}
	var rec secrets.RecordShape
	if err := json.Unmarshal(raw, &rec); err != nil || rec.Value == "" {
		if s.log != nil {
			s.log.Error(Module, "train_export_decode_failed", "the stored train export setting did not decode; checked callers refuse on this error, and only display surfaces fall back to the default posture")
		}
		return DefaultEnabled, true, fmt.Errorf("%w: the stored record does not decode", ErrCorruptSetting)
	}
	var body switchBody
	if err := json.Unmarshal([]byte(rec.Value), &body); err != nil {
		if s.log != nil {
			s.log.Error(Module, "train_export_decode_failed", "the stored train export setting did not decode; checked callers refuse on this error, and only display surfaces fall back to the default posture")
		}
		return DefaultEnabled, true, fmt.Errorf("%w: the stored record does not decode", ErrCorruptSetting)
	}
	return body.Enabled, true, nil
}

// Current reads the stored posture. The boolean reports
// whether a posture was actually saved, so callers can tell
// "never touched" (default ON) from "deliberately set". A
// corrupt record is logged and read as the default posture
// for display surfaces; checked callers read through
// CurrentChecked (via Posture) and refuse on corruption
// rather than guessing.
func (s *Switch) Current(ctx context.Context) (bool, bool) {
	enabled, saved, err := s.CurrentChecked(ctx)
	if err != nil {
		return DefaultEnabled, false
	}
	return enabled, saved
}

// Posture resolves the export posture across both layers:
// the deployment config opt-out beneath the stored switch.
// It returns the effective posture and the layer holding it
// off (LayerConfig or LayerStored; LayerNone when on). A
// corrupt stored record or a store read failure is an error:
// checked callers refuse rather than exporting, or silently
// skipping, on a guessed posture.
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

// Set stores a new posture and emits the switch-change diag
// line naming who moved it.
func (s *Switch) Set(ctx context.Context, enabled bool, byUserID string) error {
	if !s.Configured() {
		return errors.New("traindata: train export storage is not configured on this server")
	}
	body, err := json.Marshal(switchBody{Enabled: enabled})
	if err != nil {
		return fmt.Errorf("traindata: encode export setting: %w", err)
	}
	rec := secrets.RecordShape{
		ID: RecordID(), Scope: secrets.ScopeGlobal, Key: SettingKey,
		Value: string(body), UpdatedBy: byUserID, UpdatedAt: time.Now().UTC(),
		FormatVersion: 1,
	}
	if err := s.records.Put(ctx, secrets.Table, RecordID(), rec); err != nil {
		return fmt.Errorf("traindata: store export setting: %w", err)
	}
	if s.log != nil {
		s.log.Verdict(Module, "train_export_changed", "the train export switch moved", "enabled", enabled, "by_user_id", byUserID)
	}
	return nil
}
