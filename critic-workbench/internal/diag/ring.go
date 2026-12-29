package diag

import (
	"fmt"
	"sync"
	"time"
)

// RingCapacity is the number of most recent events kept for /debug.
//
// The bounds in this file were raised by Lane 6 item 5
// (Critic 9, 2026-12-07) from 256 global and 500 per run.
// Justification: an event serializes to roughly 250 bytes,
// so 2048 global events cost about half a megabyte and a
// busy panel run, which emits a few hundred events per
// critic pass at the old bound, no longer wraps its own
// beginning away before anyone reads it; 2000 per run
// covers a long run's full stream against the persisted
// per-run log budget (140 KB), which is the copy that
// outlives the process; 64 tracked runs covers a day of
// concurrent runs at the default daily cap without
// evicting a live run's list. Overflow is no longer
// silent: the ring counts what it drops, and reads surface
// a ring_truncated marker naming the count (see Snapshot).
const RingCapacity = 2048

const (
	maxTrackedRuns  = 64
	maxEventsPerRun = 2000
)

// Event is one recorded diagnostic event. It is the in-memory form
// of a structured log line, kept in the Ring for debug reads.
type Event struct {
	Time    time.Time         `json:"time"`
	Level   string            `json:"level"`
	Kind    string            `json:"kind"`
	Module  string            `json:"module"`
	Event   string            `json:"event"`
	Message string            `json:"message"`
	RunID   string            `json:"run_id,omitempty"`
	Fields  map[string]string `json:"fields,omitempty"`
}

// Ring is a goroutine-safe circular buffer holding the last
// RingCapacity events, oldest first when read back, plus a bounded
// per-run event buffer keyed by RunID.
type Ring struct {
	mu       sync.Mutex
	buf      [RingCapacity]Event
	head     int // index of the next write
	count    int
	perRun   map[string][]Event
	runOrder []string
	// dropped counts the events the global buffer has
	// overwritten (Lane 6 item 5). perRunDropped does the
	// same per run for head trims; an evicted run folds
	// only its per-run count into dropped and its entry is
	// deleted, so the map stays bounded by maxTrackedRuns.
	// The evicted run's surviving events are NOT folded:
	// they still sit in the global buffer, and the
	// overwrite path in Add counts each one when it
	// actually goes (Lane 6 fix round 1, gate finding 1:
	// folding the survivors too counted each of them
	// twice, once at eviction and once at overwrite).
	dropped       int64
	perRunDropped map[string]int64
}

// NewRing returns an empty Ring.
func NewRing() *Ring {
	return &Ring{}
}

// Add records one event, overwriting the oldest event when full.
func (r *Ring) Add(e Event) {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.count == RingCapacity {
		r.dropped++
	}
	r.buf[r.head] = e
	r.head = (r.head + 1) % RingCapacity
	if r.count < RingCapacity {
		r.count++
	}
	if e.RunID != "" {
		if r.perRun == nil {
			r.perRun = make(map[string][]Event)
		}
		if r.perRunDropped == nil {
			r.perRunDropped = make(map[string]int64)
		}
		list, exists := r.perRun[e.RunID]
		if !exists {
			if len(r.runOrder) >= maxTrackedRuns {
				evict := r.runOrder[0]
				r.runOrder = r.runOrder[1:]
				r.dropped += r.perRunDropped[evict]
				delete(r.perRun, evict)
				delete(r.perRunDropped, evict)
			}
			r.runOrder = append(r.runOrder, e.RunID)
		}
		list = append(list, cloneEvent(e))
		if len(list) > maxEventsPerRun {
			over := len(list) - maxEventsPerRun
			r.perRunDropped[e.RunID] += int64(over)
			list = append([]Event(nil), list[over:]...)
		}
		r.perRun[e.RunID] = list
	}
}

// SnapshotForRun returns a deep copy of the recorded events for runID, oldest first.
// When the run's list has trimmed its head, a ring_truncated
// marker naming the dropped count stands at the front (Lane
// 6 item 5): a reader can always tell the copy is partial,
// and how partial.
func (r *Ring) SnapshotForRun(runID string) []Event {
	if r == nil || runID == "" {
		return nil
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	list := r.perRun[runID]
	if len(list) == 0 {
		return nil
	}
	out := make([]Event, 0, len(list)+1)
	if dropped := r.perRunDropped[runID]; dropped > 0 {
		out = append(out, truncationMarker(runID, "run", dropped, list[0].Time))
	}
	for _, e := range list {
		out = append(out, cloneEvent(e))
	}
	return out
}

// Dropped reports how many events the global buffer has
// overwritten since the ring was created (Lane 6 item 5).
func (r *Ring) Dropped() int64 {
	if r == nil {
		return 0
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.dropped
}

// DroppedForRun reports how many of one run's events its
// per-run list has trimmed from the head.
func (r *Ring) DroppedForRun(runID string) int64 {
	if r == nil || runID == "" {
		return 0
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.perRunDropped[runID]
}

// truncationMarker builds the marker event a read surfaces
// when its scope has dropped events. Markers are built at
// read time, never stored: a stored marker would consume a
// slot and be dropped in its turn, and the count it carried
// would go stale.
func truncationMarker(runID, scope string, dropped int64, at time.Time) Event {
	return Event{
		Time:    at,
		Level:   LevelWarn,
		Kind:    KindLog,
		Module:  "diag",
		Event:   "ring_truncated",
		Message: fmt.Sprintf("the diagnostic ring dropped %d events in %s scope before this point; the oldest events were overwritten", dropped, scope),
		RunID:   runID,
		Fields: map[string]string{
			"dropped_events": fmt.Sprint(dropped),
			"scope":          scope,
		},
	}
}

func cloneEvent(e Event) Event {
	if len(e.Fields) == 0 {
		return e
	}
	cp := make(map[string]string, len(e.Fields))
	for k, v := range e.Fields {
		cp[k] = v
	}
	e.Fields = cp
	return e
}

// Len reports how many events are currently stored.
func (r *Ring) Len() int {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.count
}

// Snapshot returns a copy of the stored events, oldest first.
// Mutating the returned slice does not affect the ring. When
// the buffer has wrapped and overwritten events, a
// ring_truncated marker naming the dropped count stands at
// the front (Lane 6 item 5), so the snapshot is one longer
// than the ring's contents exactly when it is incomplete.
func (r *Ring) Snapshot() []Event {
	r.mu.Lock()
	defer r.mu.Unlock()
	out := make([]Event, 0, r.count+1)
	if r.count == RingCapacity && r.dropped > 0 {
		oldest := r.buf[r.head]
		out = append(out, truncationMarker("", "global", r.dropped, oldest.Time))
	}
	if r.count < RingCapacity {
		out = append(out, r.buf[:r.count]...)
		return out
	}
	out = append(out, r.buf[r.head:]...)
	out = append(out, r.buf[:r.head]...)
	return out
}
