package queuedoors

// queue_api.go serves the review queue (TODO T-H.23): one
// cross-repo list of every pull request awaiting review for
// the signed-in owner, folded from the webhook's pending
// records and the owner's diff runs, and ranked by the rule
// internal/queue states in plain words. The queue routes
// work; it reaches into GitHub only through the run creation
// path T-H.22 already grants (starting a diff run), never
// through a queue-specific side door.
//
// Every handler is owner walled through the account the
// request authenticates as: the pending records and runs it
// reads are the caller's, a foreign pending id answers 404
// on start exactly like a missing one, and a foreign run id
// answers 404 on seen the same way.

import (
	"errors"
	"net/http"
	"strings"
	"time"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/export"
	"criticworkbench/internal/ghapp"
	"criticworkbench/internal/prpending"
	"criticworkbench/internal/queue"
	"criticworkbench/internal/store"
	"criticworkbench/internal/webapi"
)

// pendingSource is the queue's read seam over the pending
// pull request registry. The production implementation is
// the prpending adapter below; tests substitute a fake. A
// parent wiring note: the adapter reads s.host.PRPending(), which
// buildServer always constructs, so no further wiring is
// needed for the real store.
type PendingSource interface {
	ListPending(owner string) ([]queue.PendingPR, error)
	GetPending(owner, id string) (queue.PendingPR, bool, error)
}

// prpendingSource adapts the pending registry to the
// queue's seam: owner filtered, push records (number zero)
// excluded, records in the registry's newest-first order.
type prpendingSource struct {
	store *prpending.Store
}

func (s prpendingSource) ListPending(owner string) ([]queue.PendingPR, error) {
	if s.store == nil {
		return nil, nil
	}
	var out []queue.PendingPR
	for _, rec := range s.store.List() {
		if rec.Owner != owner {
			continue
		}
		if p, ok := pendingFromRecord(rec); ok {
			out = append(out, p)
		}
	}
	return out, nil
}

func (s prpendingSource) GetPending(owner, id string) (queue.PendingPR, bool, error) {
	if s.store == nil {
		return queue.PendingPR{}, false, nil
	}
	rec, ok := s.store.Get(id)
	if !ok || rec.Owner != owner {
		return queue.PendingPR{}, false, nil
	}
	p, ok := pendingFromRecord(rec)
	return p, ok, nil
}

// NewPRPendingSource builds the queue's pending source
// over the pending registry (the adapter the queue doors
// use in production; named for the door tests).
func NewPRPendingSource(store *prpending.Store) PendingSource {
	return prpendingSource{store: store}
}

// pendingFromRecord maps a registry record to the queue's
// view, refusing push records: a push is not a pull request
// and never enters the queue.
func pendingFromRecord(rec prpending.Record) (queue.PendingPR, bool) {
	if rec.Number <= 0 {
		return queue.PendingPR{}, false
	}
	return queue.PendingPR{
		ID: rec.ID, Owner: rec.Owner, RepoKey: rec.RepoKey, Number: rec.Number,
		HeadSHA: rec.HeadSHA, BaseSHA: rec.BaseSHA, Action: rec.Action,
		ReceivedAt: rec.ReceivedAt, PostedReviewID: rec.PostedReviewID,
		LastRunID: rec.LastRunID,
	}, true
}

// queuePendingSource resolves the app's pending source: a
// test override when one is installed, the prpending
// adapter otherwise.
func (s *Service) queuePendingSource() PendingSource {
	if ps := s.host.PendingSource(); ps != nil {
		return ps
	}
	return prpendingSource{store: s.host.PRPending()}
}

// StartDiffRunForPending is the seam the queue's start
// action calls: it starts a diff run for one pending pull
// request through the same validated, quota checked
// creation path the run create endpoint uses (startRunDiff
// with the pull request number), so a queue start inherits
// every guard a direct start gets. Tests replace it to
// observe the call without running a panel.
var StartDiffRunForPending = func(s *Service, owner, userID string, p queue.PendingPR) (store.Run, error) {
	source := "https://github.com/" + p.RepoKey
	return s.host.StartRunDiff(owner, "repo", source, userID, p.Number, "", "", "", "")
}

// queueDiffRuns reads the owner's diff runs as queue facts.
// Only pull request runs fold into the queue (a commit
// range run belongs to no pull request). For a done run,
// the verdict and the high-defect flag come from the export
// assembly the verdict endpoint uses (assembleReport plus
// VerdictFor), so the queue's word can never drift from the
// report's: the assembly's groups are the surviving merged
// defects, and a group carries the highest severity among
// its findings, normalized to lower case.
func (s *Service) QueueDiffRuns(owner string) []queue.DiffRun {
	if s.host.Runs() == nil {
		return nil
	}
	var out []queue.DiffRun
	for _, run := range s.host.Runs().ListRuns(owner) {
		if !run.IsDiff() || run.DiffPR <= 0 {
			continue
		}
		fact := queue.DiffRun{
			ID: run.ID, RepoKey: strings.ToLower(s.host.RepoKeyForSource(run.Source)),
			Number: run.DiffPR, HeadSHA: run.DiffHead, Status: run.Status,
			CreatedAt: run.CreatedAt,
		}
		if run.Status == store.StatusDone && run.PanelComplete() {
			// The queue shows a verdict word only for a
			// panel the one completeness predicate
			// certifies (Critic 1 fix, 2026-12-04): a
			// done run whose panel never completed keeps
			// an empty verdict here, never a word computed
			// from the surviving findings.
			rep := s.host.AssembleReport(run)
			word, _ := export.VerdictFor(rep)
			fact.Verdict = string(word)
			for _, g := range rep.Groups {
				if g.Severity == "critical" || g.Severity == "high" {
					fact.HasHigh = true
					break
				}
			}
		}
		out = append(out, fact)
	}
	return out
}

// queueItemsFor builds the caller's ranked queue items.
func (s *Service) QueueItemsFor(owner string) ([]queue.Item, error) {
	pendings, err := s.queuePendingSource().ListPending(owner)
	if err != nil {
		return nil, err
	}
	var stamps map[string]queue.SeenRecord
	if s.host.QueueSeen() != nil {
		stamps = s.host.QueueSeen().ForOwner(owner)
	}
	staleDays := s.host.Config().QueueStaleDays
	if staleDays <= 0 {
		staleDays = 14
	}
	return queue.Build(pendings, s.QueueDiffRuns(owner), stamps, staleDays, time.Now()), nil
}

// handleGetQueue serves GET /api/queue: the caller's ranked
// review queue, the stale threshold it was computed under,
// and the ranking rule in plain words, so the page can
// print the rule it is showing.
func (s *Service) HandleGetQueue(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		s.host.Log().Refuse("queue", "auth_refused", "queue read refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	owner := string(user.Owner)
	items, err := s.QueueItemsFor(owner)
	if err != nil {
		s.host.Log().Error("queue", "queue_build_failed", "the review queue could not be built", "owner", owner, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "the queue could not be built")
		return
	}
	if items == nil {
		items = []queue.Item{}
	}
	staleDays := s.host.Config().QueueStaleDays
	if staleDays <= 0 {
		staleDays = 14
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"items":        items,
		"stale_days":   staleDays,
		"rule":         queue.RankingRuleText,
		"generated_at": time.Now().UTC(),
	})
}

// handleQueueStart serves POST /api/queue/{pendingID}/start:
// start (or re-start, after fixes landed) the diff review
// for one pending pull request the caller owns. A foreign
// or missing pending answers 404, so the queue never
// confirms another owner's intake exists.
func (s *Service) HandleQueueStart(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		s.host.Log().Refuse("queue", "auth_refused", "queue start refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	owner := string(user.Owner)
	pendingID := r.PathValue("pendingID")
	p, ok, err := s.queuePendingSource().GetPending(owner, pendingID)
	if err != nil {
		s.host.Log().Error("queue", "queue_pending_read_failed", "the pending record could not be read", "owner", owner, "pending", pendingID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "the queue entry could not be read")
		return
	}
	if !ok {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "queue entry not found")
		return
	}
	run, err := StartDiffRunForPending(s, owner, user.ID, p)
	if err != nil {
		var notInstalled *ghapp.NotInstalledError
		switch {
		case errors.As(err, &notInstalled):
			webapi.WriteAPIError(w, http.StatusBadRequest, "", err.Error())
		case s.host.DiffStartRefusal(err) == http.StatusBadRequest:
			webapi.WriteAPIError(w, http.StatusBadRequest, "", err.Error())
		case s.host.DiffStartRefusal(err) == http.StatusTooManyRequests:
			webapi.WriteAPIError(w, http.StatusTooManyRequests, "", err.Error())
		default:
			s.host.Log().Error("queue", "queue_start_failed", "the diff run could not be started from the queue", "owner", owner, "pending", pendingID, "error", err.Error())
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "run creation failed")
		}
		return
	}
	// Stamp the new run's id on the pending record at start
	// time, so the queue card re-points at this run now
	// (the naming rule in internal/queue) instead of
	// learning about it only if its review posts. A record
	// the stamp cannot find is logged, never fatal: the run
	// exists and the start already succeeded.
	if s.host.PRPending() != nil {
		if _, ok := s.host.PRPending().NoteRunStarted(pendingID, run.ID); !ok {
			s.host.Log().Warn("queue", "queue_repoint_failed", "the pending record could not be stamped with the run started for it; the queue card may keep naming the older run", "owner", owner, "pending", pendingID, "run_id", run.ID)
		} else if p.LastRunID != run.ID {
			s.host.Log().Info("queue", "queue_card_repointed", "queue card re-pointed at the run just started", "owner", owner, "pending", pendingID, "previous_run_id", p.LastRunID, "run_id", run.ID)
		}
	}
	s.host.LogActivity(user.ID, acctdoors.ActivityRunCreated, run.ID)
	s.host.Log().Info("queue", "queue_run_started", "diff review started from the review queue", "owner", owner, "pending", pendingID, "repo", p.RepoKey, "number", p.Number, "run_id", run.ID)
	webapi.WriteJSON(w, http.StatusCreated, s.host.ViewRun(run))
}

// handleQueueSeen serves POST /api/queue/{runID}/seen: stamp
// the queue item that run speaks for as seen by the caller.
// The run must be one of the caller's pull request diff
// runs: a foreign or missing run answers 404, and a run
// that reviews no pull request answers 400, because there
// is no queue card for it to mute. The item keeps its
// place; the stamp only names the run the owner looked at.
func (s *Service) HandleQueueSeen(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		s.host.Log().Refuse("queue", "auth_refused", "queue seen refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	owner := string(user.Owner)
	runID := r.PathValue("runID")
	run, err := s.host.Runs().GetRun(owner, runID)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "run not found")
		return
	}
	if !run.IsDiff() || run.DiffPR <= 0 {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "only a pull request review can be marked seen")
		return
	}
	if s.host.QueueSeen() == nil {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "seen stamps are not available on this server")
		return
	}
	repoKey := strings.ToLower(s.host.RepoKeyForSource(run.Source))
	rec, err := s.host.QueueSeen().Mark(queue.SeenRecord{
		Owner: owner, RepoKey: repoKey, Number: run.DiffPR,
		RunID: run.ID, HeadSHA: run.DiffHead,
	})
	if err != nil {
		s.host.Log().Refuse("queue", "queue_seen_failed", "the seen stamp was not recorded", "owner", owner, "run_id", runID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "the seen stamp was not recorded")
		return
	}
	s.host.Log().Info("queue", "queue_seen", "queue item marked seen", "owner", owner, "repo", repoKey, "number", run.DiffPR, "run_id", runID)
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"seen":     true,
		"repo_key": rec.RepoKey,
		"number":   rec.Number,
		"run_id":   rec.RunID,
		"seen_at":  rec.SeenAt,
	})
}
