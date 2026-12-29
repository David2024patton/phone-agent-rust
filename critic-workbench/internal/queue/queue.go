// Package queue builds the review queue for the Critic
// Workbench (TODO T-H.23): one cross-repo list of every pull
// request awaiting review, folded from the webhook's pending
// records (internal/prpending) and the owner's diff runs, and
// ranked by what each change needs next and what acting on it
// is worth. The ranking is a written rule, never a hidden
// score: Build applies it and RankingRuleText states it in
// the plain words the queue page prints.
//
// The package is pure: callers hand it pending records, diff
// run facts, and the owner's seen stamps, and it folds them
// into ranked items. It reads no store and starts no runs.
package queue

import (
	"fmt"
	"sort"
	"strings"
	"time"
)

// FormatVersion is stamped on queue items so a future shape
// change migrates deliberately.
const FormatVersion = 1

// RankingRuleText is the ranking rule in plain words. The
// queue page prints this exact sentence, so what the owner
// reads is what Build does: the bands below in order, oldest
// first inside each band.
const RankingRuleText = "Fixes that landed and are waiting for a re-check come first, then reviews waiting to start, then findings carrying critical or high defects, then other findings, then reviews still running, then clean pull requests. Inside each group, the oldest comes first."

// Queue states, in plain words. Exactly this closed set.
const (
	StateWaiting     = "waiting"
	StateRunning     = "running"
	StateFixesLanded = "fixes_landed"
	StateNeedsFixes  = "needs_fixes"
	StateClean       = "clean"
)

// Ball holders: whose move it is. Exactly this closed set.
const (
	BallOwner  = "owner"
	BallAuthor = "author"
	BallCritic = "critic"
)

// Bands: lower sorts first. The order is the owner's time,
// not the pull request's age: what the owner can act on now
// outranks what is blocked on someone else, and among the
// blocked work the reviews that found critical or high
// defects are the most consequential to chase.
const (
	BandFixesLanded    = 0
	BandWaiting        = 1
	BandNeedsFixesHigh = 2
	BandNeedsFixes     = 3
	BandRunning        = 4
	BandClean          = 5
)

// Run status words the queue reads, mirroring the run
// store's vocabulary (internal/store): a run is live while
// it is queued, ingesting, or running, and finished for the
// queue's purposes only when it is done, because only a done
// run carries a verdict. Failed and blocked runs are neither:
// they neither block the queue nor speak for the change.
const (
	runStatusQueued    = "queued"
	runStatusIngesting = "ingesting"
	runStatusRunning   = "running"
	runStatusDone      = "done"
)

// Verdict words, mirroring internal/export's ship calls.
const (
	VerdictShip         = "SHIP"
	VerdictShipAfterFix = "SHIP AFTER FIXES"
	VerdictFixFirst     = "FIX FIRST"
)

// PendingPR is one pending pull request review intake, the
// queue's view of a prpending record. Push records (Number
// zero) are not pull requests and never reach this shape.
// LastRunID is the newest diff run started for this record,
// stamped on the record at start time (see the naming rule
// in buildItem); empty means no start ever stamped one.
type PendingPR struct {
	ID             string
	Owner          string
	RepoKey        string
	Number         int
	HeadSHA        string
	BaseSHA        string
	Action         string
	ReceivedAt     time.Time
	PostedReviewID int64
	LastRunID      string
}

// DiffRun is the queue's view of one diff run record: which
// pull request it judged, the head it judged, where it
// stands, and, for a done run, the verdict the export
// assembly gave it and whether any surviving defect group
// carried a critical or high severity. The caller computes
// Verdict and HasHigh from the run's stored findings through
// the same assembly the verdict endpoint uses; a run that is
// not done carries neither.
type DiffRun struct {
	ID        string
	RepoKey   string
	Number    int
	HeadSHA   string
	Status    string
	CreatedAt time.Time
	Verdict   string
	HasHigh   bool
}

// Item is one queue entry: one pull request in one repo,
// folded from every pending record and diff run for it.
type Item struct {
	RepoKey     string    `json:"repo_key"`
	Number      int       `json:"number"`
	Title       string    `json:"title"`
	Author      string    `json:"author"`
	HeadSHA     string    `json:"head_sha"`
	ReceivedAt  time.Time `json:"received_at"`
	State       string    `json:"state"`
	NextAction  string    `json:"next_action"`
	BallWith    string    `json:"ball_with"`
	Band        int       `json:"band"`
	Stale       bool      `json:"stale"`
	StaleReason string    `json:"stale_reason,omitempty"`
	RunID       string    `json:"run_id,omitempty"`
	PendingID   string    `json:"pending_id,omitempty"`
	Seen        bool      `json:"seen"`

	// sortAt is the instant this item sorts by inside its
	// band: the newest pending's arrival for fixes_landed
	// (the moment the fixes landed), the item's first
	// activity for everything else. Unexported: Build sorts
	// before returning, so callers never need it.
	sortAt time.Time
}

// stateWords is the one place the state table lives: each
// state's next action in plain words and whose move it is.
// The queue page renders these verbatim.
func stateWords(state string) (nextAction, ballWith string) {
	switch state {
	case StateWaiting:
		return "Start the review", BallOwner
	case StateRunning:
		return "Review running", BallCritic
	case StateNeedsFixes:
		return "Findings posted: waiting on the author", BallAuthor
	case StateFixesLanded:
		return "Fixes landed: re-check", BallOwner
	case StateClean:
		return "Clean: ready on GitHub", BallOwner
	}
	return "", ""
}

// SeenKey identifies one queue item for seen stamps: the
// repo and the pull request number.
func SeenKey(repoKey string, number int) string {
	return fmt.Sprintf("%s#%d", repoKey, number)
}

type groupKey struct {
	repo   string
	number int
}

type group struct {
	key      groupKey
	pendings []PendingPR // newest first
	runs     []DiffRun   // newest first
}

// Build folds pending records and diff runs into one item
// per (repo, pull request), resolves each item's state,
// band, stale flag, and seen flag, and returns the items in
// ranked order (see RankingRuleText). Pendings with Number
// zero (push records) and runs with Number zero (commit
// range diff runs, which belong to no pull request) never
// form items. stamps maps SeenKey to the owner's seen stamp
// for that item; an item reads seen only when the stamp
// names the very run that currently speaks for the item, so
// a fresh review result is never born muted. staleDays is
// the configured stale threshold in days; a non-positive
// value disables stale flagging. now is the clock, injected
// so the stale math is testable.
func Build(pendings []PendingPR, runs []DiffRun, stamps map[string]SeenRecord, staleDays int, now time.Time) []Item {
	groups := make(map[groupKey]*group)
	var order []groupKey
	join := func(repo string, number int) *group {
		k := groupKey{repo: repo, number: number}
		g, ok := groups[k]
		if !ok {
			g = &group{key: k}
			groups[k] = g
			order = append(order, k)
		}
		return g
	}
	for _, p := range pendings {
		if p.Number <= 0 {
			continue
		}
		g := join(normalizeRepoKey(p.RepoKey), p.Number)
		g.pendings = append(g.pendings, p)
	}
	for _, r := range runs {
		if r.Number <= 0 {
			continue
		}
		g := join(normalizeRepoKey(r.RepoKey), r.Number)
		g.runs = append(g.runs, r)
	}

	items := make([]Item, 0, len(order))
	for _, k := range order {
		items = append(items, buildItem(groups[k], stamps, staleDays, now))
	}
	// The ranking: band first, then oldest first inside the
	// band (each item's sortAt), then repo and number so the
	// order is fully deterministic.
	sort.SliceStable(items, func(i, j int) bool {
		if items[i].Band != items[j].Band {
			return items[i].Band < items[j].Band
		}
		if !items[i].sortAt.Equal(items[j].sortAt) {
			return items[i].sortAt.Before(items[j].sortAt)
		}
		if items[i].RepoKey != items[j].RepoKey {
			return items[i].RepoKey < items[j].RepoKey
		}
		return items[i].Number < items[j].Number
	})
	return items
}

func normalizeRepoKey(key string) string {
	return strings.ToLower(strings.TrimSpace(key))
}

// buildItem resolves one folded group into its queue item.
func buildItem(g *group, stamps map[string]SeenRecord, staleDays int, now time.Time) Item {
	sort.SliceStable(g.pendings, func(i, j int) bool {
		if !g.pendings[i].ReceivedAt.Equal(g.pendings[j].ReceivedAt) {
			return g.pendings[i].ReceivedAt.After(g.pendings[j].ReceivedAt)
		}
		return g.pendings[i].ID < g.pendings[j].ID
	})
	sort.SliceStable(g.runs, func(i, j int) bool {
		if !g.runs[i].CreatedAt.Equal(g.runs[j].CreatedAt) {
			return g.runs[i].CreatedAt.After(g.runs[j].CreatedAt)
		}
		return g.runs[i].ID < g.runs[j].ID
	})

	var newestPending *PendingPR
	if len(g.pendings) > 0 {
		newestPending = &g.pendings[0]
	}
	var liveRun, finishedRun, newestRun *DiffRun
	for i := range g.runs {
		r := &g.runs[i]
		if newestRun == nil {
			newestRun = r
		}
		if liveRun == nil && isLive(r.Status) {
			liveRun = r
		}
		if finishedRun == nil && r.Status == runStatusDone {
			finishedRun = r
		}
	}

	// First and latest activity across both feeds: the
	// item's age is measured from when the pull request
	// first needed review, its staleness from the last
	// movement of any kind.
	var first, latest time.Time
	consider := func(t time.Time) {
		if t.IsZero() {
			return
		}
		if first.IsZero() || t.Before(first) {
			first = t
		}
		if latest.IsZero() || t.After(latest) {
			latest = t
		}
	}
	for _, p := range g.pendings {
		consider(p.ReceivedAt)
	}
	for _, r := range g.runs {
		consider(r.CreatedAt)
	}

	state := resolveState(newestPending, liveRun, finishedRun)

	item := Item{
		RepoKey:    g.key.repo,
		Number:     g.key.number,
		ReceivedAt: first,
		State:      state,
		sortAt:     first,
	}
	item.NextAction, item.BallWith = stateWords(state)

	switch {
	case newestPending != nil:
		item.HeadSHA = newestPending.HeadSHA
		item.PendingID = newestPending.ID
	case newestRun != nil:
		item.HeadSHA = newestRun.HeadSHA
	}
	switch state {
	case StateRunning:
		if liveRun != nil {
			item.RunID = liveRun.ID
		}
	case StateNeedsFixes, StateClean:
		if finishedRun != nil {
			item.RunID = finishedRun.ID
		}
	case StateFixesLanded:
		// The re-check sorts by when the fixes landed, and
		// the card still opens the last finished review.
		if newestPending != nil {
			item.sortAt = newestPending.ReceivedAt
		}
		if finishedRun != nil {
			item.RunID = finishedRun.ID
		}
	default: // waiting
		if newestRun != nil {
			item.RunID = newestRun.ID
		}
	}

	// The naming rule: a card names the newest run started
	// for its pull request. The state switch above points
	// at the run that speaks for the state, which is an
	// older run whenever a newer review was started and
	// never finished: a failed re-check is neither live nor
	// done, so the state keeps standing on the last verdict
	// while the pointer would stay on that verdict's stale
	// run. The pending record learns a run's id at start
	// time (LastRunID), so when the stamp names the newest
	// run in this group, the card names that run instead,
	// and the seen check below keys off it: a seen stamp on
	// the older run stops muting the card the moment a
	// newer review starts.
	if newestPending != nil && newestRun != nil && newestPending.LastRunID != "" && newestPending.LastRunID == newestRun.ID {
		item.RunID = newestRun.ID
	}

	switch state {
	case StateFixesLanded:
		item.Band = BandFixesLanded
	case StateWaiting:
		item.Band = BandWaiting
	case StateNeedsFixes:
		if finishedRun != nil && finishedRun.HasHigh {
			item.Band = BandNeedsFixesHigh
		} else {
			item.Band = BandNeedsFixes
		}
	case StateRunning:
		item.Band = BandRunning
	case StateClean:
		item.Band = BandClean
	}

	// Stale is a flag only: it never changes the state or
	// the band, and it only accuses states where someone
	// outside the critic owes a move (waiting on the owner
	// to start, waiting on the author to fix).
	if staleDays > 0 && (state == StateWaiting || state == StateNeedsFixes) && !latest.IsZero() {
		days := int(now.Sub(latest) / (24 * time.Hour))
		if days > staleDays {
			item.Stale = true
			item.StaleReason = fmt.Sprintf("No movement in %d days", days)
		}
	}

	// Seen names a specific review result: the item reads
	// seen only while the run that speaks for it is the run
	// the owner stamped. A new run unmutes the card.
	if stamp, ok := stamps[SeenKey(item.RepoKey, item.Number)]; ok && item.RunID != "" && stamp.RunID == item.RunID {
		item.Seen = true
	}
	return item
}

// resolveState decides what a folded pull request needs
// next, in precedence order: fixes that landed after the
// newest finished review outrank everything (there is new
// code nobody has judged); a live review outranks a stale
// verdict; a finished review's verdict speaks until new
// code lands; anything else is still waiting to start.
func resolveState(newestPending *PendingPR, liveRun, finishedRun *DiffRun) string {
	if fixesLanded(newestPending, liveRun, finishedRun) {
		return StateFixesLanded
	}
	if liveRun != nil {
		return StateRunning
	}
	if finishedRun != nil {
		switch finishedRun.Verdict {
		case VerdictShip:
			return StateClean
		case VerdictFixFirst, VerdictShipAfterFix:
			return StateNeedsFixes
		}
		// A done run whose verdict the caller could not
		// compute speaks for nothing; the change still
		// needs a review that lands.
		return StateWaiting
	}
	return StateWaiting
}

// fixesLanded reports whether the newest pending record
// names newer code than the newest finished run judged and
// no live run is already chasing that code. When either
// head is unknown (a run whose fetch never stamped its
// head), arrival order stands in for the head comparison:
// a pending that arrived after the finished run was
// created names code that run never saw.
func fixesLanded(newestPending *PendingPR, liveRun, finishedRun *DiffRun) bool {
	if newestPending == nil || finishedRun == nil {
		return false
	}
	newer := false
	if finishedRun.HeadSHA != "" && newestPending.HeadSHA != "" {
		newer = newestPending.HeadSHA != finishedRun.HeadSHA
	} else {
		newer = newestPending.ReceivedAt.After(finishedRun.CreatedAt)
	}
	if !newer {
		return false
	}
	if liveRun != nil && liveCoversHead(liveRun, newestPending) {
		return false
	}
	return true
}

// liveCoversHead reports whether a live run is already
// reviewing the pending record's head: the run's stamped
// head matches, or the run was created after the pending
// arrived and has not stamped a head yet (its fetch has
// not landed; the run was started for this delivery or a
// later one, so the re-check is under way, not waiting).
func liveCoversHead(liveRun *DiffRun, pending *PendingPR) bool {
	if liveRun.HeadSHA != "" {
		return liveRun.HeadSHA == pending.HeadSHA
	}
	return !liveRun.CreatedAt.Before(pending.ReceivedAt)
}

func isLive(status string) bool {
	switch status {
	case runStatusQueued, runStatusIngesting, runStatusRunning:
		return true
	}
	return false
}
