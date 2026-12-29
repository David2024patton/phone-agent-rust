// Package progress is the in-memory progress hub for panel runs.
//
// The web layer streams these events over SSE. A browser that drops
// and reconnects asks the hub for the run history and replays it, so
// no progress is lost to a refresh. Percentages are calculated here
// in one place: a run percent is the mean of its five critics, and
// the global percent is the mean of the run percents.
package progress

import (
	"sort"
	"sync"
	"time"
)

// PanelSize is the default number of critics whose percents
// make a run. It mirrors the panel package and is a
// denominator, so a run with one finished critic reads 20
// percent at most, never 100. Since Wave 2 Lane H
// (2026-12-09) a run may seat more critics: the hub learns
// each run's own size through SetPanelSize and RunPercent
// divides by that, falling back to this default for runs it
// was never told about.
const PanelSize = 5

// Event is one progress update.
type Event struct {
	RunID    string
	CriticID int // 1 to 5 for a critic, 0 for a run-level status
	Percent  int // 0 to 100
	Status   string
	At       time.Time
	// Unit names the (section, pass) unit the critic is
	// judging, when the publisher knows it (progress
	// honesty, Critic 1 fix, 2026-12-04): a live reader can
	// say what a critic is working on, not only how far the
	// run has gotten. Empty on run-level events.
	Unit string
	// CallStartedAt is when the critic's in-flight call
	// started, when the publisher knows it, so a reader can
	// tell a fresh call from one nearing its deadline.
	CallStartedAt time.Time
}

// Hub stores run history and fans events out to subscribers.
// It is safe for concurrent use.
type Hub struct {
	mu      sync.RWMutex
	history []Event
	// latest[runID][criticID] is the newest event for that critic.
	latest map[string]map[int]Event
	// overall[runID] is the newest run-level (CriticID 0) event.
	overall map[string]Event
	// sizes[runID] is the run's own panel size, registered at
	// creation (Wave 2 Lane H): RunPercent's denominator for
	// that run. Absent means the default PanelSize.
	sizes map[string]int
	subs  map[chan Event]struct{}
}

// NewHub returns an empty hub.
func NewHub() *Hub {
	return &Hub{
		latest:  map[string]map[int]Event{},
		overall: map[string]Event{},
		sizes:   map[string]int{},
		subs:    map[chan Event]struct{}{},
	}
}

// SetPanelSize registers a run's own panel size: how many
// critics its full panel seats. Run creation calls it with
// the size stamped on the run record, so the run's percent
// is the mean over the critics it actually seated. A size at
// or below zero is ignored (the default stands).
func (h *Hub) SetPanelSize(runID string, n int) {
	if runID == "" || n <= 0 {
		return
	}
	h.mu.Lock()
	defer h.mu.Unlock()
	h.sizes[runID] = n
}

// PanelSizeFor returns the panel size registered for a run,
// or the default PanelSize when none was registered.
func (h *Hub) PanelSizeFor(runID string) int {
	h.mu.RLock()
	defer h.mu.RUnlock()
	if n, ok := h.sizes[runID]; ok && n > 0 {
		return n
	}
	return PanelSize
}

func clampPercent(p int) int {
	if p < 0 {
		return 0
	}
	if p > 100 {
		return 100
	}
	return p
}

// Publish records an event, updates the latest snapshot, and sends
// the event to every subscriber without blocking on a slow reader.
func (h *Hub) Publish(e Event) {
	if e.At.IsZero() {
		e.At = time.Now()
	}
	e.Percent = clampPercent(e.Percent)
	h.mu.Lock()
	h.history = append(h.history, e)
	if e.CriticID == 0 {
		h.overall[e.RunID] = e
	} else {
		byCritic, ok := h.latest[e.RunID]
		if !ok {
			byCritic = map[int]Event{}
			h.latest[e.RunID] = byCritic
		}
		byCritic[e.CriticID] = e
	}
	subs := make([]chan Event, 0, len(h.subs))
	for ch := range h.subs {
		subs = append(subs, ch)
	}
	h.mu.Unlock()
	for _, ch := range subs {
		select {
		case ch <- e:
		default:
			// Slow subscriber. It can recover from History.
		}
	}
}

// Subscribe returns a channel that receives future events and an
// unsubscribe function that must be called when the reader leaves.
// Pair it with History to replay what happened before the subscribe.
func (h *Hub) Subscribe() (<-chan Event, func()) {
	ch := make(chan Event, 64)
	h.mu.Lock()
	h.subs[ch] = struct{}{}
	h.mu.Unlock()
	var once sync.Once
	unsubscribe := func() {
		once.Do(func() {
			h.mu.Lock()
			delete(h.subs, ch)
			h.mu.Unlock()
			close(ch)
		})
	}
	return ch, unsubscribe
}

// History returns a copy of the recorded events. With a run ID it
// returns only that run events, in publish order. With an empty run
// ID it returns every recorded event. This is the replay source for
// a reconnecting client.
func (h *Hub) History(runID string) []Event {
	h.mu.RLock()
	defer h.mu.RUnlock()
	out := make([]Event, 0, len(h.history))
	for _, e := range h.history {
		if runID == "" || e.RunID == runID {
			out = append(out, e)
		}
	}
	return out
}

// CriticPercent returns the latest percent for one critic in a run,
// or 0 if that critic has reported nothing yet.
func (h *Hub) CriticPercent(runID string, criticID int) int {
	h.mu.RLock()
	defer h.mu.RUnlock()
	if byCritic, ok := h.latest[runID]; ok {
		if e, ok := byCritic[criticID]; ok {
			return e.Percent
		}
	}
	return 0
}

// RunPercent returns the mean percent across the critics of
// a run: the run's own panel size when one was registered,
// else the default five. Critics that have reported nothing
// count as 0. If no critic has reported but a run-level event
// exists, that percent is used.
func (h *Hub) RunPercent(runID string) float64 {
	h.mu.RLock()
	defer h.mu.RUnlock()
	size := PanelSize
	if n, ok := h.sizes[runID]; ok && n > 0 {
		size = n
	}
	byCritic, ok := h.latest[runID]
	if !ok || len(byCritic) == 0 {
		if e, ok := h.overall[runID]; ok {
			return float64(e.Percent)
		}
		return 0
	}
	sum := 0
	for criticID := 1; criticID <= size; criticID++ {
		if e, ok := byCritic[criticID]; ok {
			sum += e.Percent
		}
	}
	return float64(sum) / float64(size)
}

// RunIDs returns the sorted list of run IDs the hub has seen.
func (h *Hub) RunIDs() []string {
	h.mu.RLock()
	defer h.mu.RUnlock()
	seen := map[string]bool{}
	for id := range h.latest {
		seen[id] = true
	}
	for id := range h.overall {
		seen[id] = true
	}
	ids := make([]string, 0, len(seen))
	for id := range seen {
		ids = append(ids, id)
	}
	sort.Strings(ids)
	return ids
}

// GlobalPercent returns the mean of every run percent. It is 0 when
// no run has reported anything.
func (h *Hub) GlobalPercent() float64 {
	ids := h.RunIDs()
	if len(ids) == 0 {
		return 0
	}
	sum := 0.0
	for _, id := range ids {
		sum += h.RunPercent(id)
	}
	return sum / float64(len(ids))
}
