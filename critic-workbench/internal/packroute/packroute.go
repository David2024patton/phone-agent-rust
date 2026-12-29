package packroute

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/secrets"
)

// packroute is the pack pipeline switch module (Lane D,
// pack-fed program, 2026-12-09): the settings surface for
// David's ruling that the pack pipeline (judge fit, pack
// build, calibration, slice dispatch) is the default run
// path for repo targets. The pipeline is ON by default on
// every run; this switch is the named opt-out, one stored
// setting in the global scope of ccw_setting, in the same
// RecordShape every settings record uses. The sandbox stage
// switch (internal/sandbox) is the model, shape for shape:
// the deployment-level opt-out beneath the stored setting is
// config's PackPipelineEnabled; either layer off routes repo
// runs to the legacy material path, and the run's pack record
// names the layer that opted out. It is never a silent skip:
// a run the pipeline routes to legacy carries the reason on
// its record, and a run the pipeline refuses settles with the
// refusal named.
//
// URL and file (text) targets are not repo-shaped and always
// take the legacy path; the switch governs repo targets only.

// Module is the diag module name for this package's lines.
const Module = "packroute"

// SettingKey is the ccw_setting key name the switch record
// lives under, in the global scope.
const SettingKey = "pack_pipeline"

// RecordID is the switch record's key in ccw_setting.
func RecordID() string { return secrets.ScopeGlobal + "--" + SettingKey }

// DefaultEnabled is the posture in force when no setting
// has ever been saved: ON. The pipeline works from day one;
// the switch exists to be turned off by name, not on.
const DefaultEnabled = true

// The opt-out layer names Posture returns: which layer holds
// the pipeline off. Empty means the pipeline is on.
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
var ErrCorruptSetting = errors.New("packroute: the stored pack pipeline setting is corrupt")

type switchBody struct {
	Enabled bool `json:"enabled"`
}

// Switch reads and writes the pipeline switch over a record
// store. A nil Switch, or one over a nil store, is the
// unconfigured state: reads report the default posture and
// writes refuse, mirroring the sandbox stage switch.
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
			s.log.Error(Module, "pack_pipeline_read_failed", "reading the pack pipeline setting failed; checked callers refuse on this error, and only display surfaces fall back to the default posture", "error", err.Error())
		}
		return DefaultEnabled, false, fmt.Errorf("packroute: read pipeline setting: %w", err)
	}
	if !found {
		return DefaultEnabled, false, nil
	}
	var rec secrets.RecordShape
	if err := json.Unmarshal(raw, &rec); err != nil || rec.Value == "" {
		if s.log != nil {
			s.log.Error(Module, "pack_pipeline_decode_failed", "the stored pack pipeline setting did not decode; checked callers refuse on this error, and only display surfaces fall back to the default posture")
		}
		return DefaultEnabled, true, fmt.Errorf("%w: the stored record does not decode", ErrCorruptSetting)
	}
	var body switchBody
	if err := json.Unmarshal([]byte(rec.Value), &body); err != nil {
		if s.log != nil {
			s.log.Error(Module, "pack_pipeline_decode_failed", "the stored pack pipeline setting did not decode; checked callers refuse on this error, and only display surfaces fall back to the default posture")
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

// Posture resolves the pipeline posture across both layers:
// the deployment config opt-out beneath the stored switch.
// It returns the effective posture and the layer holding it
// off (LayerConfig or LayerStored; LayerNone when on). A
// corrupt stored record or a store read failure is an error:
// the run path is a checked caller and refuses rather than
// dispatching, or silently routing to legacy, on a guessed
// posture.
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
		return errors.New("packroute: pack pipeline storage is not configured on this server")
	}
	body, err := json.Marshal(switchBody{Enabled: enabled})
	if err != nil {
		return fmt.Errorf("packroute: encode pipeline setting: %w", err)
	}
	rec := secrets.RecordShape{
		ID: RecordID(), Scope: secrets.ScopeGlobal, Key: SettingKey,
		Value: string(body), UpdatedBy: byUserID, UpdatedAt: time.Now().UTC(),
		FormatVersion: 1,
	}
	if err := s.records.Put(ctx, secrets.Table, RecordID(), rec); err != nil {
		return fmt.Errorf("packroute: store pipeline setting: %w", err)
	}
	if s.log != nil {
		s.log.Verdict(Module, "pack_pipeline_changed", "the pack pipeline switch moved", "enabled", enabled, "by_user_id", byUserID)
	}
	return nil
}
