package traindata

import (
	"encoding/json"
	"strings"
)

// record.go is the sweep's reader for one critic-log line:
// the classification of a source record as a dataset row,
// a not-ready skip, or a malformed skip. The readiness rule
// is the critic log format's own (docs/critic-log): a
// record is train_ready only when its fix_status is "fixed"
// and its recheck is "zero", and the record's train field
// is the Glimmer triple. This module adds one strictness of
// its own: the marks must agree. A record claiming
// train_ready while its fix_status or recheck disagrees is
// not ready, not written; a record claiming ready whose
// train triple is missing or misshapen is malformed,
// counted and skipped, never fatal and never written.

// Message is one entry of the train triple.
type Message struct {
	Role    string `json:"role"`
	Content string `json:"content"`
}

// Row is one dataset line: the train triple first, then the
// finding's provenance fields, copied from the source
// record when present and non-empty. The Lane D pack fields
// (pack bundle, slices, source commit, judge fit,
// calibration, counting label) ride the row the same way,
// so a dataset row can be traced back to the pack that
// produced its finding.
type Row struct {
	Messages []Message `json:"messages"`

	TS       string `json:"ts,omitempty"`
	Repo     string `json:"repo,omitempty"`
	Panel    string `json:"panel,omitempty"`
	Critic   string `json:"critic,omitempty"`
	Severity string `json:"severity,omitempty"`
	Category string `json:"category,omitempty"`
	Target   string `json:"target,omitempty"`

	FixCommit string `json:"fix_commit,omitempty"`

	PackBundleID       string          `json:"pack_bundle_id,omitempty"`
	PackSlices         json.RawMessage `json:"pack_slices,omitempty"`
	PackSourceCommit   string          `json:"pack_source_commit,omitempty"`
	JudgeFitID         string          `json:"judge_fit_id,omitempty"`
	CalibrationVerdict string          `json:"calibration_verdict,omitempty"`
	CalibrationFactor  json.RawMessage `json:"calibration_factor,omitempty"`
	CountingLabel      string          `json:"counting_label,omitempty"`
}

// rowClass is the classification of one source line.
type rowClass int

const (
	classReady rowClass = iota
	classNotReady
	classMalformed
)

// trainBlock is the record's train field, the Glimmer
// triple container.
type trainBlock struct {
	Messages []Message `json:"messages"`
}

// validTriple reports whether a train block is the exact
// Glimmer shape: three messages, roles system, user,
// assistant in order, every content non-empty.
func validTriple(b *trainBlock) bool {
	if b == nil || len(b.Messages) != 3 {
		return false
	}
	roles := []string{"system", "user", "assistant"}
	for i, m := range b.Messages {
		if m.Role != roles[i] || strings.TrimSpace(m.Content) == "" {
			return false
		}
	}
	return true
}

// rawString reads one string field out of a raw record.
// A missing or non-string field reads as empty.
func rawString(fields map[string]json.RawMessage, key string) string {
	raw, ok := fields[key]
	if !ok {
		return ""
	}
	var s string
	if err := json.Unmarshal(raw, &s); err != nil {
		return ""
	}
	return s
}

// rawPresent copies one field's raw value when it is
// present and not JSON null, for fields whose shape the
// dataset does not interpret (pack slices, the calibration
// factor).
func rawPresent(fields map[string]json.RawMessage, key string) json.RawMessage {
	raw, ok := fields[key]
	if !ok || string(raw) == "null" {
		return nil
	}
	return raw
}

// classify reads one non-blank source line and returns its
// class and, for a ready record, the dataset row.
func classify(line []byte) (Row, rowClass) {
	var fields map[string]json.RawMessage
	if err := json.Unmarshal(line, &fields); err != nil {
		return Row{}, classMalformed
	}
	// The ready claim: the record's own train_ready mark.
	// Anything else (absent, false, misshapen) is simply
	// not ready.
	var claimed bool
	if raw, ok := fields["train_ready"]; ok {
		_ = json.Unmarshal(raw, &claimed)
	}
	if !claimed {
		return Row{}, classNotReady
	}
	// The marks must agree: train_ready is only true when
	// the fix landed and the recheck came back clean. A
	// record whose marks disagree is not ready.
	if rawString(fields, "fix_status") != "fixed" || rawString(fields, "recheck") != "zero" {
		return Row{}, classNotReady
	}
	// A record claiming ready with a missing or misshapen
	// triple is malformed: counted, skipped, never written.
	var block trainBlock
	rawTrain, ok := fields["train"]
	if !ok || json.Unmarshal(rawTrain, &block) != nil || !validTriple(&block) {
		return Row{}, classMalformed
	}
	row := Row{
		Messages: block.Messages,
		TS:       rawString(fields, "ts"),
		Repo:     rawString(fields, "repo"),
		Panel:    rawString(fields, "panel"),
		Critic:   rawString(fields, "critic"),
		Severity: rawString(fields, "severity"),
		Category: rawString(fields, "category"),
		Target:   rawString(fields, "target"),

		FixCommit: rawString(fields, "fix_commit"),

		PackBundleID:       rawString(fields, "pack_bundle_id"),
		PackSlices:         rawPresent(fields, "pack_slices"),
		PackSourceCommit:   rawString(fields, "pack_source_commit"),
		JudgeFitID:         rawString(fields, "judge_fit_id"),
		CalibrationVerdict: rawString(fields, "calibration_verdict"),
		CalibrationFactor:  rawPresent(fields, "calibration_factor"),
		CountingLabel:      rawString(fields, "counting_label"),
	}
	return row, classReady
}
