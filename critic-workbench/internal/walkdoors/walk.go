package walkdoors

// Run screenshots: the workbench side of the live walk (PLAN
// S13, TODO T-E.4). When a URL run ingests, the walker sidecar
// (cmd/walker, reached through internal/walk) opens the page
// for real and captures it at desktop, tablet, and phone
// widths. The screenshots are stored here as run artifacts and
// served as report evidence; the panel stays text only in this
// lane.
//
// Contract (a Flutter lane builds against this, do not drift):
//
//	GET /api/runs/{id}/screenshots
//	    {"status": "done" | "unavailable" | "none",
//	     "final_url": string, "page_title": string,
//	     "shots": [{"name", "width", "height"}]}
//	    "none" when the run is not a URL run or predates walks,
//	    "unavailable" when a walk was attempted and failed.
//	GET /api/runs/{id}/screenshots/{name}
//	    the PNG bytes, Content-Type image/png.
//
// Both endpoints are owner checked exactly like the run detail
// endpoint: another owner's run is a 404 (lookupRun does it).
//
// Storage mirrors avatars (profile_api.go): SurrealDB REST
// bodies cap at 16,384 bytes, so each PNG is base64 encoded and
// split into ccw_shot_part records, parts first, with the
// ccw_shot meta record written last as the commit point. The
// meta carries the walk facts (status, final URL, page title,
// HTTP status, per-shot dimensions and part counts) so the
// screenshots endpoint never has to touch part records.

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"strings"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/export"
	"criticworkbench/internal/fetchguard"
	"criticworkbench/internal/idgen"
	"criticworkbench/internal/persist"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surrealdb"
	"criticworkbench/internal/walk"
	"criticworkbench/internal/webapi"
)

const (
	tableShot     = "ccw_shot"
	tableShotPart = "ccw_shot_part"
)

// shotChunkChars caps one part record's base64 payload, the
// avatar value, so a part record stays far under the 16,384
// byte body limit.
const shotChunkChars = 8192

// Walk statuses stored on the meta record and served by the
// screenshots endpoint. "none" is never stored: it is the
// endpoint's answer when no meta record exists at all.
const (
	WalkStatusDone        = "done"
	WalkStatusUnavailable = "unavailable"
)

// shotInfoRecord is one screenshot's entry in the meta record:
// everything the endpoints need without opening part records.
type shotInfoRecord struct {
	Name   string `json:"name"`
	Width  int    `json:"width"`
	Height int    `json:"height"`
	Bytes  int    `json:"bytes"`
	Parts  int    `json:"parts"`
}

// shotRecord is the stored shape of one run's walk in ccw_shot,
// keyed by run ID. SurrealID is the persist.go shadow: it soaks
// up the injected record id on read and is omitted on write.
type shotRecord struct {
	SurrealID  string           `json:"id,omitempty"`
	RunID      string           `json:"run_id"`
	Owner      string           `json:"owner"`
	Status     string           `json:"status"`
	Reason     string           `json:"reason,omitempty"`
	FinalURL   string           `json:"final_url"`
	PageTitle  string           `json:"page_title"`
	HTTPStatus int              `json:"http_status"`
	Shots      []shotInfoRecord `json:"shots"`
}

// shotPartRecord is one base64 slice of one screenshot PNG.
type shotPartRecord struct {
	SurrealID string `json:"id,omitempty"`
	RunID     string `json:"run_id"`
	Name      string `json:"name"`
	Idx       int    `json:"idx"`
	Data      string `json:"data"`
}

func shotPartID(runID, name string, idx int) string {
	return fmt.Sprintf("%s-%s-%06d", runID, name, idx)
}

// ShotService stores and serves walk artifacts over the shared
// persist.RecordStore seam.
type ShotService struct {
	store persist.RecordStore
}

// NewShotService builds the screenshot store over a record
// store (the door tests' construction; boot uses
// AttachShots).
func NewShotService(store persist.RecordStore) *ShotService {
	return &ShotService{store: store}
}

// attachShots builds the shot service with the persistence
// honesty of the profiles and secrets seams: the workbench
// database when configured, memory with a loud log line when
// not, memory with a loud error when the configured client
// cannot be built.
func AttachShots(cfg config.Config, log *diag.Logger) *ShotService {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "shots_persistence_off", "no workbench database configured; run screenshots live in memory only")
		return &ShotService{store: persist.NewMemRecordStore()}
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "shots_persistence_unavailable", "workbench database configured but the client could not be built; run screenshots live in memory only", "error", err.Error())
		return &ShotService{store: persist.NewMemRecordStore()}
	}
	log.Verdict("workbench", "shots_persistence_on", "run screenshots persist in the workbench database")
	return &ShotService{store: client}
}

var errShotIncomplete = errors.New("walk: screenshot parts missing")

// saveWalk stores one completed walk: every shot's parts first,
// the meta record last (the commit point a reader can trust).
func (s *ShotService) SaveWalk(ctx context.Context, owner, runID string, res *walk.Result) error {
	meta := shotRecord{
		RunID:      runID,
		Owner:      owner,
		Status:     WalkStatusDone,
		FinalURL:   res.FinalURL,
		PageTitle:  res.PageTitle,
		HTTPStatus: res.HTTPStatus,
		Shots:      []shotInfoRecord{},
	}
	for _, shot := range res.Shots {
		encoded := base64.StdEncoding.EncodeToString(shot.PNG)
		parts := 0
		for offset := 0; offset < len(encoded); offset += shotChunkChars {
			end := offset + shotChunkChars
			if end > len(encoded) {
				end = len(encoded)
			}
			rec := shotPartRecord{RunID: runID, Name: shot.Name, Idx: parts, Data: encoded[offset:end]}
			if err := s.store.Put(ctx, tableShotPart, shotPartID(runID, shot.Name, parts), rec); err != nil {
				return fmt.Errorf("store screenshot part: %w", err)
			}
			parts++
		}
		meta.Shots = append(meta.Shots, shotInfoRecord{
			Name: shot.Name, Width: shot.Width, Height: shot.Height,
			Bytes: len(shot.PNG), Parts: parts,
		})
	}
	if err := s.store.Put(ctx, tableShot, runID, meta); err != nil {
		return fmt.Errorf("store walk meta: %w", err)
	}
	return nil
}

// saveUnavailable records that a walk was attempted and failed,
// so the endpoint can answer "unavailable" instead of "none".
func (s *ShotService) SaveUnavailable(ctx context.Context, owner, runID, attemptedURL, reason string) error {
	meta := shotRecord{
		RunID:    runID,
		Owner:    owner,
		Status:   WalkStatusUnavailable,
		Reason:   reason,
		FinalURL: attemptedURL,
		Shots:    []shotInfoRecord{},
	}
	if err := s.store.Put(ctx, tableShot, runID, meta); err != nil {
		return fmt.Errorf("store walk meta: %w", err)
	}
	return nil
}

// walkMeta reads one run's walk record. found is false when no
// walk was ever recorded for the run.
func (s *ShotService) walkMeta(ctx context.Context, runID string) (shotRecord, bool, error) {
	raw, found, err := s.store.Get(ctx, tableShot, runID)
	if err != nil || !found {
		return shotRecord{}, found, err
	}
	var meta shotRecord
	if err := json.Unmarshal(raw, &meta); err != nil {
		return shotRecord{}, false, err
	}
	if meta.Shots == nil {
		meta.Shots = []shotInfoRecord{}
	}
	return meta, true, nil
}

// loadShot reassembles one screenshot PNG from its part records.
// A missing part is errShotIncomplete: a truncated image served
// quietly would be worse than a loud failure.
func (s *ShotService) loadShot(ctx context.Context, runID, name string) ([]byte, bool, error) {
	meta, found, err := s.walkMeta(ctx, runID)
	if err != nil || !found {
		return nil, found, err
	}
	if meta.Status != WalkStatusDone {
		return nil, false, nil
	}
	var info *shotInfoRecord
	for i := range meta.Shots {
		if meta.Shots[i].Name == name {
			info = &meta.Shots[i]
			break
		}
	}
	if info == nil {
		return nil, false, nil
	}
	var encoded strings.Builder
	for idx := 0; idx < info.Parts; idx++ {
		raw, ok, err := s.store.Get(ctx, tableShotPart, shotPartID(runID, name, idx))
		if err != nil {
			return nil, false, err
		}
		if !ok {
			return nil, false, errShotIncomplete
		}
		var part shotPartRecord
		if err := json.Unmarshal(raw, &part); err != nil {
			return nil, false, err
		}
		encoded.WriteString(part.Data)
	}
	data, err := base64.StdEncoding.DecodeString(encoded.String())
	if err != nil {
		return nil, false, err
	}
	if len(data) != info.Bytes {
		return nil, false, errShotIncomplete
	}
	return data, true, nil
}

// checkWalkBudget verifies at boot that the two walk timeout
// surfaces are coherent: the walker's advertised total budget
// plus walk.BudgetMargin must fit inside this process's client
// timeout (CRITIC_WALK_TIMEOUT_SEC), or the client deadline
// cancels walks mid-capture and the walker's Chromium is killed
// (the production failure of 2026-10-30: client 45s against a
// walker budget of 90s). Best effort by design: an unreachable
// walker is a warning, never a startup failure, because walks
// degrade to unavailable per run anyway.
func CheckWalkBudget(ctx context.Context, client *walk.Client, log *diag.Logger) {
	if client == nil || !client.Configured() {
		return
	}
	walkerTotal, err := client.WalkerBudget(ctx)
	if err != nil {
		log.Warn("walk", "walk_budget_unverified", "walk budget coherence was not verified at boot: the walker health check failed", "error", err.Error())
		return
	}
	clientTimeout := client.Timeout()
	if !walk.BudgetsCoherent(clientTimeout, walkerTotal) {
		log.Warn("walk", "walk_budget_incoherent", "walk budgets are incoherent: the client timeout must exceed the walker total budget by at least the safety margin, or the client deadline will cancel walks mid-capture", "client_timeout", clientTimeout.String(), "walker_total", walkerTotal.String(), "margin", walk.BudgetMargin.String())
		return
	}
	log.Verdict("walk", "walk_budget_coherent", "walk budgets coherent: the walker total fits inside the client timeout with margin to spare", "client_timeout", clientTimeout.String(), "walker_total", walkerTotal.String(), "margin", walk.BudgetMargin.String())
}

// doWalk runs the live walk for one URL run and records the
// outcome. It is called inside run ingest, after the material
// fetch succeeded, and it can never fail the run: every problem
// (walker unconfigured, walker down, walker refusal, storage
// failure) lands as a diag refusal plus walk status unavailable.
// The walk gets the config budget (CRITIC_WALK_TIMEOUT_SEC) and
// nothing more.
func (s *Service) DoWalk(owner, runID, rawURL string) {
	if s == nil {
		return
	}
	ctx := context.Background()
	recordFailure := func(reason string) {
		if serr := s.shots.SaveUnavailable(ctx, owner, runID, rawURL, reason); serr != nil {
			s.host.Log().Refuse("walk", "walk_status_store_failed", "walk failure status was not stored", "owner", owner, "run_id", runID, "error", serr.Error())
		}
	}
	if s.host.Walker() == nil || !s.host.Walker().Configured() {
		s.host.Log().Refuse("walk", "walk_unavailable", "live walk skipped: no walker is configured; run proceeds without screenshots", "owner", owner, "run_id", runID, "url", rawURL)
		recordFailure("walker_not_configured")
		return
	}
	wctx, cancel := context.WithTimeout(ctx, s.host.Config().WalkTimeout())
	defer cancel()
	res, err := s.host.Walker().Walk(wctx, rawURL)
	if err != nil {
		s.host.Log().Refuse("walk", "walk_failed", "live walk failed; run proceeds without screenshots", "owner", owner, "run_id", runID, "url", rawURL, "error", err.Error())
		recordFailure(walkFailureReason(err))
		return
	}
	if err := s.shots.SaveWalk(ctx, owner, runID, res); err != nil {
		s.host.Log().Refuse("walk", "walk_store_failed", "walk screenshots were not stored; run proceeds", "owner", owner, "run_id", runID, "error", err.Error())
		recordFailure("store_failed")
		return
	}
	s.host.Log().Verdict("walk", "walk_stored", "live walk screenshots stored as run evidence", "owner", owner, "run_id", runID, "final_url", res.FinalURL, "shots", len(res.Shots))
	if len(res.Shots) > 0 {
		s.host.StorePanelRunShots(runID, res.Shots)
	}
	if res.Telemetry != nil {
		n := StoreWalkTelemetryFindings(s.host.Runs(), s.host.Log(), owner, runID, res.FinalURL, *res.Telemetry)
		s.host.Log().Info("walk", "walk_telemetry_audited", "promoted live walk telemetry findings at zero LLM tokens",
			"owner", owner, "run_id", runID, "issues", res.Telemetry.IssueCount(), "stored", n)
	}
	var routes []string
	if rm, ok := s.host.PanelRunRelMap(runID); ok {
		if rm != nil {
			for _, f := range rm.Files {
				routes = append(routes, f.Routes...)
			}
		}
	}
	probeCtx, probeCancel := context.WithTimeout(ctx, 15*time.Second)
	defer probeCancel()
	guard := &fetchguard.Guard{}
	authIssues, authStats := walk.ProbeUnauthEndpoints(probeCtx, res.FinalURL, routes, guard, nil)
	if len(authIssues) > 0 {
		_ = StoreWalkTelemetryFindings(s.host.Runs(), s.host.Log(), owner, runID, res.FinalURL, walk.Telemetry{SecurityHeaders: authIssues})
	}
	s.host.Log().Info("walk", "walk_auth_probe_completed", "probed unauthenticated endpoints for auth bypass",
		"owner", owner, "run_id", runID, "probed", authStats.Probed, "exposed", authStats.Exposed)

	crawlCtx, crawlCancel := context.WithTimeout(ctx, 15*time.Second)
	defer crawlCancel()
	crawlIssues, crawlStats, crawlCaptures := walk.CrawlSite(crawlCtx, res.FinalURL, nil, guard, nil)
	if len(crawlIssues) > 0 {
		_ = StoreWalkTelemetryFindings(s.host.Runs(), s.host.Log(), owner, runID, res.FinalURL, walk.Telemetry{CrawlIssues: crawlIssues})
	}
	truncatedCaptures := 0
	for _, pc := range crawlCaptures {
		if pc.Truncated {
			truncatedCaptures++
		}
	}
	if truncatedCaptures > 0 {
		s.host.Log().Warn("walk", "walk_header_capture_truncated", "some crawled responses carried more headers than the capture caps keep; those captures hold a capped subset, not the site's whole answer", "owner", owner, "run_id", runID, "truncated_captures", truncatedCaptures)
	}
	// Dual-viewport mobile pass (T-I.17): money routes among
	// the crawled pages are fetched again under a mobile
	// presentation and their script surfaces diffed; the
	// diffs ride on the captures into the engine snapshot.
	mobileCtx, mobileCancel := context.WithTimeout(ctx, 15*time.Second)
	crawlCaptures = walk.ApplyMobileDiffs(mobileCtx, crawlCaptures, guard, nil)
	mobileCancel()
	moneyCompared, mobileOnlyItems := 0, 0
	for _, pc := range crawlCaptures {
		if pc.WalkerDiff != nil {
			moneyCompared++
			mobileOnlyItems += len(pc.WalkerDiff.MobileOnly)
		}
	}
	if moneyCompared > 0 {
		s.host.Log().Info("walk", "walk_mobile_diff_completed", "compared desktop and mobile presentations of the crawled money routes",
			"owner", owner, "run_id", runID, "money_routes_compared", moneyCompared, "mobile_only_items", mobileOnlyItems)
	}
	s.host.Log().Info("walk", "walk_site_crawled", "crawled internal links and assets on live site",
		"owner", owner, "run_id", runID,
		"pages_checked", crawlStats.PagesChecked, "assets_checked", crawlStats.AssetsChecked,
		"broken_links", crawlStats.BrokenLinks, "broken_assets", crawlStats.BrokenAssets,
		"pages_captured", len(crawlCaptures))
	if held := s.host.StashEngineHTTPCapture(runID, crawlCaptures, res.FinalURL, rawURL); held != nil {
		s.host.Log().Info("walk", "walk_header_capture_stashed", "the target page's response headers are held for the rule engine precheck", "owner", owner, "run_id", runID, "final_url", held.FinalURL, "status", held.StatusCode)
	}

	netCtx, netCancel := context.WithTimeout(ctx, 15*time.Second)
	defer netCancel()
	netIssues, netStats := walk.AuditSiteSecurity(netCtx, res.FinalURL, guard, nil, s.host.Log())
	if len(netIssues) > 0 {
		_ = StoreWalkTelemetryFindings(s.host.Runs(), s.host.Log(), owner, runID, res.FinalURL, walk.Telemetry{SecurityHeaders: netIssues})
	}
	s.host.Log().Info("walk", "walk_netsec_audited", "audited live TLS, redirect, dotfiles, and robots.txt",
		"owner", owner, "run_id", runID,
		"tls_checked", netStats.TLSChecked, "tls_version", netStats.TLSVersion,
		"cert_days_left", netStats.CertDaysLeft, "exposed_files", netStats.ExposedFiles)
}

func StoreWalkTelemetryFindings(runs *store.Memory, log *diag.Logger, owner, runID, finalURL string, tel walk.Telemetry) int {
	if runs == nil {
		return 0
	}
	stored := 0
	for _, iss := range tel.AllIssues() {
		if _, err := runs.AddFinding(store.Finding{
			ID:         idgen.NewPrefixedID("finding-walk"),
			RunID:      runID,
			Owner:      owner,
			Critic:     1,
			Severity:   iss.Severity,
			Title:      fmt.Sprintf("[%s] %s", iss.Rule, iss.Title),
			Evidence:   iss.Evidence,
			File:       finalURL,
			Confidence: 10,
			Category:   iss.Category,
			Scenario:   iss.Scenario,
		}); err == nil {
			stored++
		} else if log != nil {
			log.Refuse("walk", "walk_telemetry_store_failed", "live walk telemetry finding was not stored", "owner", owner, "run_id", runID, "rule", iss.Rule, "error", err.Error())
		}
	}
	return stored
}

// walkFactsForExport reads one run's stored walk record as the
// export package's facts. The REST export handler and the MCP
// export_run seam (wired in main.go) both read through here, so
// a downloaded report and an agent's export carry the same walk
// section. found is false when no walk was recorded for the run.
// The meta record carries its owner and a mismatch is refused
// rather than exported: walkMeta is keyed by run ID alone, so
// this check is what keeps the facts owner scoped.
func (s *Service) WalkFactsForExport(ctx context.Context, owner, runID string) (export.WalkFacts, bool, error) {
	if s == nil || s.shots == nil {
		return export.WalkFacts{}, false, nil
	}
	meta, found, err := s.shots.walkMeta(ctx, runID)
	if err != nil || !found {
		return export.WalkFacts{}, false, err
	}
	if meta.Owner != owner {
		s.host.Log().Refuse("walk", "walk_facts_owner_mismatch", "walk facts refused: the walk record belongs to another owner", "owner", owner, "run_id", runID)
		return export.WalkFacts{}, false, nil
	}
	facts := export.WalkFacts{Status: meta.Status, FinalURL: meta.FinalURL, PageTitle: meta.PageTitle}
	for _, s := range meta.Shots {
		facts.Shots = append(facts.Shots, export.WalkShot{Name: s.Name, Width: s.Width, Height: s.Height})
	}
	return facts, true, nil
}

// walkFailureReason names a walk failure for the stored record:
// a short machine-readable cause, never the raw error text.
func walkFailureReason(err error) string {
	switch {
	case errors.Is(err, walk.ErrNotConfigured):
		return "walker_not_configured"
	case errors.Is(err, walk.ErrRefused):
		return "walker_refused"
	case errors.Is(err, walk.ErrBadResponse):
		return "walker_bad_response"
	default:
		return "walker_unavailable"
	}
}

// ScreenshotsJSON is the fixed contract body of
// GET /api/runs/{id}/screenshots.
type ScreenshotsJSON struct {
	Status    string         `json:"status"`
	FinalURL  string         `json:"final_url"`
	PageTitle string         `json:"page_title"`
	Shots     []shotInfoJSON `json:"shots"`
}

type shotInfoJSON struct {
	Name   string `json:"name"`
	Width  int    `json:"width"`
	Height int    `json:"height"`
}

// handleRunScreenshots serves GET /api/runs/{id}/screenshots:
// the walk status and facts for one owner-scoped run.
func (s *Service) HandleRunScreenshots(w http.ResponseWriter, r *http.Request) {
	run, _, ok := s.host.LookupRun(w, r)
	if !ok {
		return
	}
	out := ScreenshotsJSON{Status: "none", Shots: []shotInfoJSON{}}
	meta, found, err := s.shots.walkMeta(r.Context(), run.ID)
	if err != nil {
		s.host.Log().Refuse("walk", "walk_meta_failed", "walk record could not be read", "run_id", run.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "walk record unavailable")
		return
	}
	if found {
		out.Status = meta.Status
		out.FinalURL = meta.FinalURL
		out.PageTitle = meta.PageTitle
		for _, s := range meta.Shots {
			out.Shots = append(out.Shots, shotInfoJSON{Name: s.Name, Width: s.Width, Height: s.Height})
		}
	}
	webapi.WriteJSON(w, http.StatusOK, out)
}

// handleRunScreenshot serves GET /api/runs/{id}/screenshots/{name}:
// the PNG bytes of one captured viewport, owner checked the
// same way. Anything that is not a stored screenshot of this run
// is a 404, including an unknown viewport name.
func (s *Service) HandleRunScreenshot(w http.ResponseWriter, r *http.Request) {
	run, _, ok := s.host.LookupRun(w, r)
	if !ok {
		return
	}
	name := r.PathValue("name")
	if _, known := walk.KnownSpec(name); !known {
		s.host.Log().Refuse("walk", "screenshot_not_found", "screenshot read refused: unknown viewport", "run_id", run.ID, "name", name)
		webapi.WriteAPIError(w, http.StatusNotFound, "", "screenshot not found")
		return
	}
	data, found, err := s.shots.loadShot(r.Context(), run.ID, name)
	if err != nil {
		s.host.Log().Error("walk", "screenshot_load_failed", "stored screenshot could not be reassembled", "run_id", run.ID, "name", name, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "screenshot unavailable")
		return
	}
	if !found {
		s.host.Log().Refuse("walk", "screenshot_not_found", "screenshot read refused: no such screenshot for this run", "run_id", run.ID, "name", name)
		webapi.WriteAPIError(w, http.StatusNotFound, "", "screenshot not found")
		return
	}
	w.Header().Set("Content-Type", "image/png")
	w.Header().Set("Content-Length", fmt.Sprintf("%d", len(data)))
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write(data)
}
