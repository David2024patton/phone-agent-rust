package logstore

import (
	"encoding/json"
	"fmt"

	"criticworkbench/internal/diag"
)

// TrimToBudget fits a run's persisted record into maxBytes
// by trimming from the MIDDLE (Lane 6 item 4, Critic 9,
// 2026-12-07; moved verbatim from internal/runexec in
// Lane J). The old shape dropped the oldest events first,
// so the persisted log of exactly the long, troubled runs
// that needed one had lost its beginning by the time
// anyone read it. Now the head of the log (how the run
// started) and the tail (how it ended, usually the failure
// that matters) both survive, and one marker event stands
// where the middle was dropped, naming how many events
// went. When not even one real event fits beside the
// marker, the marker alone is the record: the trim is
// still named, never silent.
func TrimToBudget(runID string, events []diag.Event, maxBytes int) []diag.Event {
	if len(events) == 0 {
		return nil
	}
	fits := func(evs []diag.Event) bool {
		b, err := json.Marshal(Record{RunID: runID, Events: evs})
		return err == nil && len(b) <= maxBytes
	}
	if fits(events) {
		return append([]diag.Event(nil), events...)
	}
	marker := func(dropped, atIdx int) diag.Event {
		at := events[len(events)-1].Time
		if atIdx >= 0 && atIdx < len(events) {
			at = events[atIdx].Time
		}
		return diag.Event{
			Time:    at,
			Level:   diag.LevelWarn,
			Kind:    diag.KindLog,
			Module:  "runs",
			Event:   "run_log_trimmed",
			Message: fmt.Sprintf("persisted run log trimmed to fit its budget: %d events dropped from the middle; the start and the end of the log are kept", dropped),
			RunID:   runID,
			Fields:  map[string]string{"dropped_events": fmt.Sprint(dropped)},
		}
	}
	head, tail := len(events)/2, len(events)-len(events)/2
	for head+tail > 0 {
		dropped := len(events) - head - tail
		candidate := make([]diag.Event, 0, head+tail+1)
		candidate = append(candidate, events[:head]...)
		candidate = append(candidate, marker(dropped, head))
		candidate = append(candidate, events[len(events)-tail:]...)
		if fits(candidate) {
			return candidate
		}
		// Shrink the kept set by a quarter each round,
		// taken from the middle edges in proportion, so
		// the search converges in a handful of encodings
		// even on a full-size log.
		cut := (head+tail)/4 + 1
		headCut := cut * head / (head + tail)
		head -= headCut
		tail -= cut - headCut
	}
	if m := marker(len(events), -1); fits([]diag.Event{m}) {
		return []diag.Event{m}
	}
	return nil
}
