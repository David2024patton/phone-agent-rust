package enginedoors

// Threat-feed sync wiring (TODO T-I.16): the sync itself
// lives in internal/ruleengine (SyncFeeds); this file owns
// when it runs and how an admin reaches it.
//
//	GET  /api/admin/engine/feed-sync   the last pass's
//	                                   report and state
//	POST /api/admin/engine/feed-sync   start a pass now
//
// The sync runs where the rule store lives: this process.
// The cache volume is mounted read-only into the
// workbench (the vuln-db-sync service is its only
// writer), so a pass here is a pure reader of the cache
// and a writer of ccw_engine_rule through the store's
// persistence hook. It runs once at boot and then on the
// configured interval; a pass never overlaps another.

import (
	"context"
	"net/http"
	"time"

	"criticworkbench/internal/ruleengine"
	"criticworkbench/internal/webapi"
)

// tryStartFeedSync claims the one sync slot, reporting
// whether the caller now owns the pass.
func (s *Service) tryStartFeedSync() bool {
	s.feedSyncMu.Lock()
	defer s.feedSyncMu.Unlock()
	if s.feedSyncRunning {
		return false
	}
	s.feedSyncRunning = true
	return true
}

// executeFeedSync runs one pass for a caller that holds
// the claim, records the report as the last one, and
// releases the slot.
func (s *Service) executeFeedSync() ruleengine.FeedSyncReport {
	rep := ruleengine.SyncFeeds(s.host.Engine().Store(), s.host.Config().VulnDBDir, s.host.Log(), time.Now().UTC())
	s.feedSyncMu.Lock()
	s.feedSyncLast = &rep
	s.feedSyncRunning = false
	s.feedSyncMu.Unlock()
	return rep
}

// runEngineFeedSync claims the slot and executes one
// pass, reporting whether it ran (a pass already in
// flight makes this a no-op: passes never overlap).
func (s *Service) RunFeedSync() (ruleengine.FeedSyncReport, bool) {
	if !s.tryStartFeedSync() {
		return ruleengine.FeedSyncReport{}, false
	}
	return s.executeFeedSync(), true
}

// startEngineFeedSync launches the boot pass and the
// interval loop. It is a quiet no-op when the engine
// never loaded (no store to sync into) or the sync is
// disabled in config; both facts are stated in the diag
// log once, at boot.
func (s *Service) StartFeedSync(ctx context.Context) {
	if s.host.Engine() == nil {
		s.host.Log().Warn("ruleengine", "engine_feed_sync_off", "threat-feed sync off: the rule engine is not available on this server")
		return
	}
	if !s.host.Config().EngineFeedSyncEnabled {
		s.host.Log().Warn("ruleengine", "engine_feed_sync_off", "threat-feed sync off: disabled in config (CRITIC_ENGINE_FEED_SYNC)")
		return
	}
	go func() {
		s.RunFeedSync()
		interval := time.Duration(s.host.Config().EngineFeedSyncIntervalMin) * time.Minute
		if interval <= 0 {
			return
		}
		ticker := time.NewTicker(interval)
		defer ticker.Stop()
		for {
			select {
			case <-ctx.Done():
				return
			case <-ticker.C:
				s.RunFeedSync()
			}
		}
	}()
}

// FeedSyncStatus is the GET door's response: the
// sync's state and, once a pass has completed, its full
// report.
type FeedSyncStatus struct {
	Enabled  bool                       `json:"enabled"`
	Running  bool                       `json:"running"`
	CacheDir string                     `json:"cache_dir"`
	Report   *ruleengine.FeedSyncReport `json:"report,omitempty"`
}

func (s *Service) feedSyncStatus() FeedSyncStatus {
	s.feedSyncMu.Lock()
	defer s.feedSyncMu.Unlock()
	return FeedSyncStatus{
		Enabled:  s.host.Config().EngineFeedSyncEnabled,
		Running:  s.feedSyncRunning,
		CacheDir: s.host.Config().VulnDBDir,
		Report:   s.feedSyncLast,
	}
}

func (s *Service) HandleGetEngineFeedSync(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	if s.ruleStore(w) == nil {
		return
	}
	webapi.WriteJSON(w, http.StatusOK, s.feedSyncStatus())
}

// handlePostEngineFeedSync starts a pass now and answers
// 202 with the sync's state. The pass runs in the
// background (a full GHSA tree walk is not request-paced
// work); the GET door reports its outcome when it lands.
func (s *Service) HandlePostEngineFeedSync(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	if s.ruleStore(w) == nil {
		return
	}
	if s.tryStartFeedSync() {
		go s.executeFeedSync()
		s.host.LogActivity(admin.ID, "engine_feed_sync", "threat-feed sync triggered from the admin door")
	}
	webapi.WriteJSON(w, http.StatusAccepted, s.feedSyncStatus())
}
