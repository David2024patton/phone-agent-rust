package surveysvc

// survey.go is the repo survey cache and the clean baseline
// (TODO T-H.22, Chris and Vivienne's rule 4 as adopted
// 2026-11-09: do not rebuild the map every run).
//
// A repo run's survey is its router inventory plus its
// relation map (internal/relmap), built once per repo commit
// and stored in the ccw_survey table through the same
// persist.RecordStore seam the rest of the workbench persists
// through. A later run on the same commit reads the survey
// back instead of re-walking the repo; a new commit builds
// fresh. Findings themselves stay cold-start: only the
// survey is cached, never a judgment.
//
// The builder's clone choice, recorded per the build spec:
// the bundle fetcher (repo_fetch.go) works through the
// GitHub API and never holds a clone, and the precheck
// runner's clone is deleted when its pack returns, so
// neither can be reused at the point the survey is built.
// The builder therefore does its own clone with the same
// auth URL pattern as precheckGateRunner (GitHub App token,
// else the user's stored token, else anonymous; the
// credential rides only in the clone URL, which is never
// logged). The clone is survey-only: nothing in the repo is
// ever executed, the tree is walked and read, then deleted.
// The pinned commit itself comes from the GitHub API (the
// commits endpoint), the same source the bundle fetch pins
// its tree reads to.
//
// A survey failure never fails the run, mirroring the
// precheck honesty rule: the survey stage records the plain
// reason, the relation stage is skipped, and the panel
// judges without the map.
//
// The clean baseline rides the same store: when a repo run
// with a pinned commit reaches the clean verdict (the SHIP
// word of export.VerdictFor), that commit is stamped as the
// repo's baseline on the run record and indexed here by
// repo, so the next run on the repo can name its comparison
// point when its panel starts.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"os/exec"
	"sort"
	"strings"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/depth"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/export"
	"criticworkbench/internal/inventory"
	"criticworkbench/internal/persist"
	"criticworkbench/internal/relmap"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surrealdb"
)

// tableSurvey is the SurrealDB table holding survey records
// and per-repo baseline index records, keyed as surveyRecordID
// and surveyBaselineID build them.
const tableSurvey = "ccw_survey"

// ---------------------------------------------------------------------------
// Stored shapes (explicit DTOs, the persist.go discipline: a
// shadow id field soaks up the record id SurrealDB injects).
// ---------------------------------------------------------------------------

type relFileRecord struct {
	Path    string   `json:"Path"`
	Imports []string `json:"Imports"`
	Routes  []string `json:"Routes"`
	Tables  []string `json:"Tables"`
}

type relEdgeRecord struct {
	From string `json:"From"`
	To   string `json:"To"`
}

type relMapRecord struct {
	Files         []relFileRecord `json:"Files"`
	Resolved      []relEdgeRecord `json:"Resolved"`
	Truncated     bool            `json:"Truncated"`
	FormatVersion int             `json:"FormatVersion"`
}

type surveyRecord struct {
	SurrealID     string                        `json:"id,omitempty"`
	Repo          string                        `json:"Repo"`
	CommitSHA     string                        `json:"CommitSHA"`
	BuiltAt       time.Time                     `json:"BuiltAt"`
	Inventory     *persist.RouteInventoryRecord `json:"Inventory"`
	Relations     *relMapRecord                 `json:"Relations"`
	FormatVersion int                           `json:"FormatVersion"`
}

// storedBaseline is the survey table's per-repo baseline
// index entry: the latest clean stamp for one repo.
type storedBaseline struct {
	SurrealID string                 `json:"id,omitempty"`
	Repo      string                 `json:"Repo"`
	Baseline  persist.BaselineRecord `json:"Baseline"`
}

func relMapToRecord(m *relmap.RelMap) *relMapRecord {
	if m == nil {
		return nil
	}
	rec := &relMapRecord{Truncated: m.Truncated, FormatVersion: m.FormatVersion}
	if m.Files != nil {
		rec.Files = make([]relFileRecord, 0, len(m.Files))
		for _, f := range m.Files {
			rec.Files = append(rec.Files, relFileRecord{Path: f.Path, Imports: f.Imports, Routes: f.Routes, Tables: f.Tables})
		}
	}
	if m.Resolved != nil {
		rec.Resolved = make([]relEdgeRecord, 0, len(m.Resolved))
		for _, e := range m.Resolved {
			rec.Resolved = append(rec.Resolved, relEdgeRecord{From: e.From, To: e.To})
		}
	}
	return rec
}

func (r *relMapRecord) toRelMap() *relmap.RelMap {
	if r == nil {
		return nil
	}
	m := &relmap.RelMap{Truncated: r.Truncated, FormatVersion: r.FormatVersion}
	if r.Files != nil {
		m.Files = make([]relmap.FileRelations, 0, len(r.Files))
		for _, f := range r.Files {
			m.Files = append(m.Files, relmap.FileRelations{Path: f.Path, Imports: f.Imports, Routes: f.Routes, Tables: f.Tables})
		}
	}
	if r.Resolved != nil {
		m.Resolved = make([]relmap.ResolvedEdge, 0, len(r.Resolved))
		for _, e := range r.Resolved {
			m.Resolved = append(m.Resolved, relmap.ResolvedEdge{From: e.From, To: e.To})
		}
	}
	return m
}

func routeInventoryToRecord(inv *store.RouteInventory) *persist.RouteInventoryRecord {
	if inv == nil {
		return nil
	}
	rec := &persist.RouteInventoryRecord{TotalFiles: inv.TotalFiles, FormatVersion: inv.FormatVersion}
	if inv.ByLanguage != nil {
		rec.ByLanguage = make([]persist.RouteCountRecord, 0, len(inv.ByLanguage))
		for _, rc := range inv.ByLanguage {
			rec.ByLanguage = append(rec.ByLanguage, persist.RouteCountRecord{Key: rc.Key, Files: rc.Files})
		}
	}
	if inv.ByKind != nil {
		rec.ByKind = make([]persist.RouteCountRecord, 0, len(inv.ByKind))
		for _, rc := range inv.ByKind {
			rec.ByKind = append(rec.ByKind, persist.RouteCountRecord{Key: rc.Key, Files: rc.Files})
		}
	}
	return rec
}

func routeInventoryFromRecord(rec *persist.RouteInventoryRecord) *store.RouteInventory {
	if rec == nil {
		return nil
	}
	inv := &store.RouteInventory{TotalFiles: rec.TotalFiles, FormatVersion: rec.FormatVersion}
	if rec.ByLanguage != nil {
		inv.ByLanguage = make([]store.RouteCount, 0, len(rec.ByLanguage))
		for _, rc := range rec.ByLanguage {
			inv.ByLanguage = append(inv.ByLanguage, store.RouteCount{Key: rc.Key, Files: rc.Files})
		}
	}
	if rec.ByKind != nil {
		inv.ByKind = make([]store.RouteCount, 0, len(rec.ByKind))
		for _, rc := range rec.ByKind {
			inv.ByKind = append(inv.ByKind, store.RouteCount{Key: rc.Key, Files: rc.Files})
		}
	}
	return inv
}

func surveyToRecord(sv *relmap.Survey) surveyRecord {
	return surveyRecord{
		Repo: sv.Repo, CommitSHA: sv.CommitSHA, BuiltAt: sv.BuiltAt,
		Inventory:     routeInventoryToRecord(sv.Inventory),
		Relations:     relMapToRecord(sv.Relations),
		FormatVersion: sv.FormatVersion,
	}
}

func (r surveyRecord) toSurvey() *relmap.Survey {
	return &relmap.Survey{
		Repo: r.Repo, CommitSHA: r.CommitSHA, BuiltAt: r.BuiltAt,
		Inventory:     routeInventoryFromRecord(r.Inventory),
		Relations:     r.Relations.toRelMap(),
		FormatVersion: r.FormatVersion,
	}
}

// surveyKeyPart renders a repo key ("owner/name") safe for a
// record id: lowercased, with the slash folded to a double
// dash, the join the other record keys in this codebase use.
func surveyKeyPart(repoKey string) string {
	return strings.ReplaceAll(strings.ToLower(strings.TrimSpace(repoKey)), "/", "--")
}

func surveyRecordID(repoKey, commitSHA string) string {
	return "survey--" + surveyKeyPart(repoKey) + "--" + strings.ToLower(strings.TrimSpace(commitSHA))
}

func surveyBaselineID(repoKey string) string {
	return "baseline--" + surveyKeyPart(repoKey)
}

// ---------------------------------------------------------------------------
// The survey store: a small wrapper over the persist.RecordStore
// seam, mirroring how the persister wraps it for runs.
// ---------------------------------------------------------------------------

type SurveyStore struct {
	records persist.RecordStore
}

// NewSurveyStore builds a survey store over a record store
// (the door tests' construction; boot resolves through
// AttachSurveyStore and Backend).
func NewSurveyStore(records persist.RecordStore) *SurveyStore {
	return &SurveyStore{records: records}
}

func (s *SurveyStore) get(ctx context.Context, repoKey, commitSHA string) (*relmap.Survey, bool, error) {
	raw, found, err := s.records.Get(ctx, tableSurvey, surveyRecordID(repoKey, commitSHA))
	if err != nil || !found {
		return nil, found, err
	}
	var rec surveyRecord
	if err := json.Unmarshal(raw, &rec); err != nil {
		return nil, false, fmt.Errorf("survey: decode stored survey for %s at %s: %w", repoKey, commitSHA, err)
	}
	return rec.toSurvey(), true, nil
}

func (s *SurveyStore) put(ctx context.Context, sv *relmap.Survey) error {
	return s.records.Put(ctx, tableSurvey, surveyRecordID(sv.Repo, sv.CommitSHA), surveyToRecord(sv))
}

// baselineFor returns the latest clean baseline stamped for
// a repo, or found=false when the repo has none (the normal
// state before any clean verdict).
func (s *SurveyStore) BaselineFor(ctx context.Context, repoKey string) (store.BaselineRecord, bool, error) {
	raw, found, err := s.records.Get(ctx, tableSurvey, surveyBaselineID(repoKey))
	if err != nil || !found {
		return store.BaselineRecord{}, found, err
	}
	var rec storedBaseline
	if err := json.Unmarshal(raw, &rec); err != nil {
		return store.BaselineRecord{}, false, fmt.Errorf("survey: decode stored baseline for %s: %w", repoKey, err)
	}
	b := rec.Baseline.ToBaseline()
	if b == nil {
		return store.BaselineRecord{}, false, nil
	}
	return *b, true, nil
}

func (s *SurveyStore) putBaseline(ctx context.Context, repoKey string, b store.BaselineRecord) error {
	rec := storedBaseline{Repo: repoKey, Baseline: *persist.BaselineToRecord(&b)}
	return s.records.Put(ctx, tableSurvey, surveyBaselineID(repoKey), rec)
}

// surveyRecords is the record store surveys persist through,
// wired once at boot by attachSurveyStore. Nil means no
// database is configured, in which case surveys live in the
// in-memory fallback store for this process (the honest
// degrade every other attach path takes).
var surveyRecords persist.RecordStore

var fallbackSurveyStore = &SurveyStore{records: persist.NewMemRecordStore()}

// attachSurveyStore builds the survey record store over the
// workbench SurrealDB, mirroring attachProviderProfiles.
func AttachSurveyStore(cfg config.Config, log *diag.Logger) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "survey_cache_off", "no workbench database configured; repo surveys live in memory only")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "survey_cache_unavailable", "workbench database configured but the client could not be built; repo surveys live in memory only", "error", err.Error())
		return
	}
	surveyRecords = client
	log.Verdict("workbench", "survey_cache_on", "repo survey cache is configured")
}

// surveyBackend resolves the survey store for this app: an
// explicitly wired store on the app (tests), else the boot
// record store, else the in-memory fallback.
func (s *Service) Backend() *SurveyStore {
	if s.cache != nil {
		return s.cache
	}
	if surveyRecords != nil {
		return &SurveyStore{records: surveyRecords}
	}
	return fallbackSurveyStore
}

// surveyForRun is the read-through cache: a stored survey
// for (repoKey, commitSHA) returns as a hit and the builder
// never runs; a miss builds, stores, and returns the fresh
// survey. repoKey is "owner/name" lowercased. The owner is
// carried for the diag lines; surveys themselves are keyed
// by repo and commit alone, because the same commit of the
// same repo surveys identically whoever asked first. A cache
// read failure is logged and treated as a miss (the cache is
// an optimization, never a gate); a cache write failure is
// logged and the built survey still returns.
// allowWrite is the caller's depth ruling (TODO T-H.26
// pattern 8): only a full-depth run's survey may be
// written into the shared cache. A shallower run still
// reads the cache and still uses its fresh survey; it
// just cannot become the cached truth.
func (s *Service) SurveyForRun(ctx context.Context, owner, repoKey, commitSHA string, allowWrite bool, build func() (*relmap.Survey, error)) (*relmap.Survey, bool, error) {
	backend := s.Backend()
	if sv, found, err := backend.get(ctx, repoKey, commitSHA); err != nil {
		s.host.Log().Warn("runs", "survey_cache_read_failed", "reading the survey cache failed; building fresh", "owner", owner, "repo", repoKey, "commit", commitSHA, "error", err.Error())
	} else if found {
		return sv, true, nil
	}
	sv, err := build()
	if err != nil {
		return nil, false, err
	}
	if sv == nil {
		return nil, false, errors.New("survey: the builder returned no survey")
	}
	sv.Repo = repoKey
	sv.CommitSHA = commitSHA
	if sv.BuiltAt.IsZero() {
		sv.BuiltAt = time.Now().UTC()
	}
	if sv.FormatVersion == 0 {
		sv.FormatVersion = relmap.FormatVersion
	}
	if !allowWrite {
		s.host.Log().Info("runs", "survey_cache_write_skipped_depth", "the survey was built for a run whose depth cannot write the survey cache", "owner", owner, "repo", repoKey, "commit", commitSHA)
	} else if err := backend.put(ctx, sv); err != nil {
		s.host.Log().Warn("runs", "survey_cache_write_failed", "storing the built survey failed; the run still uses it", "owner", owner, "repo", repoKey, "commit", commitSHA, "error", err.Error())
	}
	return sv, false, nil
}

// ---------------------------------------------------------------------------
// Pinning and building. Both are package variables so tests
// can substitute canned results without a network or git.
// ---------------------------------------------------------------------------

// surveyPinCommit resolves a repo source to its repo key and
// pinned commit SHA.
var SurveyPinCommit = func(s *Service, owner, userID, repoSource string) (string, string, error) {
	return s.PinRepoCommit(owner, userID, repoSource)
}

// surveyBuildSurvey builds the survey for one repo source at
// one pinned commit.
var SurveyBuildSurvey = func(s *Service, owner, userID, repoSource, commitSHA string) (*relmap.Survey, error) {
	return s.BuildRepoSurvey(owner, userID, repoSource, commitSHA)
}

// pinRepoCommit resolves a GitHub repo source to the commit
// its default branch (or its @ref) currently points at,
// through the GitHub API the bundle fetch already uses. A
// ref that is already a full commit SHA pins directly.
func (s *Service) PinRepoCommit(wbOwner, userID, repoSource string) (string, string, error) {
	owner, repo, ref, ok := s.host.ParseGitHubRepoRef(repoSource)
	if !ok {
		return "", "", fmt.Errorf("survey: %q is not a GitHub repo source", repoSource)
	}
	repoKey := strings.ToLower(owner) + "/" + strings.ToLower(repo)
	if isFullSHA(ref) {
		return repoKey, strings.ToLower(ref), nil
	}
	ctx, cancel := context.WithTimeout(context.Background(), s.host.Config().RequestTimeout())
	defer cancel()
	client := &http.Client{Timeout: s.host.Config().RequestTimeout()}
	auth := s.host.AppAuthForRepo(ctx, wbOwner, owner, repo)
	if auth == "" && userID != "" {
		auth = s.host.GitHubAuthHeader(ctx, userID)
	}
	get := func(p string) ([]byte, int, error) {
		req, err := http.NewRequestWithContext(ctx, http.MethodGet, s.host.RepoAPIBase()+p, nil)
		if err != nil {
			return nil, 0, err
		}
		req.Header.Set("User-Agent", "cortex-critic-workbench/1")
		req.Header.Set("Accept", "application/vnd.github+json")
		if auth != "" {
			req.Header.Set("Authorization", auth)
		}
		resp, err := client.Do(req)
		if err != nil {
			return nil, 0, err
		}
		defer resp.Body.Close()
		raw, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
		return raw, resp.StatusCode, err
	}
	branch := ref
	if branch == "" {
		raw, status, err := get("/repos/" + owner + "/" + repo)
		if err != nil {
			return "", "", fmt.Errorf("survey: repo metadata: %w", err)
		}
		if status < 200 || status > 299 {
			return "", "", fmt.Errorf("survey: repo metadata: status %d", status)
		}
		var meta struct {
			DefaultBranch string `json:"default_branch"`
		}
		if err := json.Unmarshal(raw, &meta); err != nil {
			return "", "", fmt.Errorf("survey: repo metadata: %w", err)
		}
		branch = meta.DefaultBranch
		if branch == "" {
			branch = "main"
		}
	}
	raw, status, err := get("/repos/" + owner + "/" + repo + "/commits/" + url.PathEscape(branch))
	if err != nil {
		return "", "", fmt.Errorf("survey: commit lookup: %w", err)
	}
	if status < 200 || status > 299 {
		return "", "", fmt.Errorf("survey: commit lookup: status %d", status)
	}
	var commit struct {
		SHA string `json:"sha"`
	}
	if err := json.Unmarshal(raw, &commit); err != nil || !isFullSHA(commit.SHA) {
		return "", "", fmt.Errorf("survey: commit lookup did not return a commit SHA")
	}
	return repoKey, strings.ToLower(commit.SHA), nil
}

// isFullSHA reports whether s is a full 40-hex commit SHA.
func isFullSHA(s string) bool {
	if len(s) != 40 {
		return false
	}
	for _, r := range s {
		if (r < '0' || r > '9') && (r < 'a' || r > 'f') && (r < 'A' || r > 'F') {
			return false
		}
	}
	return true
}

// buildRepoSurvey clones the repo privately, checks out the
// pinned commit, and builds the survey from the clone. The
// clone URL carries the same auth the precheck clone uses
// and is never logged. Nothing in the clone is executed.
//
// Credential hygiene (Lane 11 item 1): the credentialed URL
// is fetch input only. The clone's stored remote is rewritten
// to the clean URL as soon as the clone exists (git clone
// persists the URL it was given into .git/config, and the
// scratch clone must not hold the token for its whole life),
// and a clone failure's error text is scrubbed of the
// credentialed URL before it can reach a log.
func (s *Service) BuildRepoSurvey(wbOwner, userID, repoSource, commitSHA string) (*relmap.Survey, error) {
	owner, repo, _, ok := s.host.ParseGitHubRepoRef(repoSource)
	if !ok {
		return nil, fmt.Errorf("survey: %q is not a GitHub repo source", repoSource)
	}
	ctx := context.Background()
	cleanURL := "https://github.com/" + owner + "/" + repo + ".git"
	cloneURL := cleanURL
	token := ""
	if auth := s.host.AppAuthForRepo(ctx, wbOwner, owner, repo); auth != "" {
		token = strings.TrimPrefix(auth, "Bearer ")
	} else if t, ok := s.host.GitHubTokenFor(ctx, userID); ok {
		token = t
	}
	if token != "" {
		cloneURL = "https://x-access-token:" + token + "@github.com/" + owner + "/" + repo + ".git"
	}
	workRoot, err := os.MkdirTemp("", "ccw-survey-")
	if err != nil {
		return nil, fmt.Errorf("survey: cannot create scratch dir: %w", err)
	}
	defer os.RemoveAll(workRoot)
	cloneDir := workRoot + string(os.PathSeparator) + "clone"
	cloneCtx, cancel := context.WithTimeout(ctx, 3*time.Minute)
	defer cancel()
	if err := runGit(cloneCtx, workRoot, "clone", "--quiet", cloneURL, cloneDir); err != nil {
		return nil, fmt.Errorf("survey: clone failed: %w", scrubCloneErr(err, cloneURL, cleanURL, token))
	}
	if cloneURL != cleanURL {
		if err := runGit(cloneCtx, cloneDir, "remote", "set-url", "origin", cleanURL); err != nil {
			return nil, fmt.Errorf("survey: clone remote rewrite failed: %w", scrubCloneErr(err, cloneURL, cleanURL, token))
		}
	}
	if err := runGit(cloneCtx, cloneDir, "checkout", "--quiet", commitSHA); err != nil {
		return nil, fmt.Errorf("survey: checkout of the pinned commit failed: %w", err)
	}
	m, err := relmap.Build(cloneDir)
	if err != nil {
		return nil, fmt.Errorf("survey: relation map build failed: %w", err)
	}
	paths := make([]string, 0, len(m.Files))
	for _, f := range m.Files {
		paths = append(paths, f.Path)
	}
	return &relmap.Survey{
		Repo:          strings.ToLower(owner) + "/" + strings.ToLower(repo),
		CommitSHA:     commitSHA,
		BuiltAt:       time.Now().UTC(),
		Inventory:     inventory.Build(paths),
		Relations:     m,
		FormatVersion: relmap.FormatVersion,
	}, nil
}

// scrubCloneErr removes the credential from an error's
// text before the error reaches a log or a caller (Lane 11
// item 1, gate fix round). The secret set is the same one
// the runner's redact.go holds every recorded string to:
// the full credentialed clone URL (replaced with the clean
// URL), the bare userinfo, and the bare token (both replaced
// with a marker), longest first, so a partial echo (git
// quoting only the authority, say) cannot carry the token
// out either. Git's own failure output already strips
// userinfo (measured), but the scrub does not depend on the
// installed git's manners.
func scrubCloneErr(err error, cloneURL, cleanURL, token string) error {
	if err == nil || cloneURL == cleanURL {
		return err
	}
	msg := strings.ReplaceAll(err.Error(), cloneURL, cleanURL)
	if token != "" {
		msg = strings.ReplaceAll(msg, "x-access-token:"+token, "***")
		msg = strings.ReplaceAll(msg, token, "***")
	}
	return errors.New(msg)
}

// runGit runs one git command with terminal prompts disabled,
// so a private repo without working auth fails fast instead
// of hanging on a credential prompt nobody can answer.
func runGit(ctx context.Context, dir string, args ...string) error {
	cmd := exec.CommandContext(ctx, "git", args...)
	cmd.Dir = dir
	cmd.Env = append(os.Environ(), "GIT_TERMINAL_PROMPT=0")
	out, err := cmd.CombinedOutput()
	if err != nil {
		tail := strings.TrimSpace(string(out))
		if len(tail) > 300 {
			tail = tail[len(tail)-300:]
		}
		return fmt.Errorf("git %s failed: %v: %s", args[0], err, tail)
	}
	return nil
}

// ---------------------------------------------------------------------------
// Pipeline wiring (called from executeRunCriticsOpts).
// ---------------------------------------------------------------------------

// repoSourceOf names the repo side of a run shape, primary
// first, then companion: the side the precheck and the
// survey both work on.
func RepoSourceOf(sourceType, source, companionType, companionSource string) string {
	if sourceType == "repo" {
		return source
	}
	if companionType == "repo" {
		return companionSource
	}
	return ""
}

// surveySection runs the survey and relation stages for one
// run and returns the relation map section to append to the
// material, or "" when there is none. It marks both stages
// itself. A non-repo run skips both stages; a survey failure
// fails the survey stage plainly and skips the relation
// stage; neither ever fails the run.
func (s *Service) SurveySection(owner, userID, runID, repoSource string) string {
	if repoSource == "" {
		s.host.MarkStage(owner, runID, store.StageSurvey, store.StageSkipped, "not a repo run; no survey")
		s.host.MarkStage(owner, runID, store.StageRelation, store.StageSkipped, "not a repo run; no relation map")
		return ""
	}
	s.host.MarkStage(owner, runID, store.StageSurvey, store.StageRunning, "surveying the repo at its pinned commit")
	repoKey, sha, err := SurveyPinCommit(s, owner, userID, repoSource)
	if err != nil {
		s.host.Log().Warn("runs", "survey_pin_failed", "the repo commit could not be pinned; the panel judges without a survey", "owner", owner, "run_id", runID, "error", err.Error())
		s.host.MarkStage(owner, runID, store.StageSurvey, store.StageFailed, "the repo commit could not be pinned; no survey was built")
		s.host.MarkStage(owner, runID, store.StageRelation, store.StageSkipped, "no survey, so no relation map")
		return ""
	}
	allowWrite := true
	if rec, gerr := s.host.Runs().GetRun(owner, runID); gerr == nil {
		allowWrite = depth.Of(rec.Depth).CanWriteSurveyCache()
	}
	sv, cached, err := s.SurveyForRun(context.Background(), owner, repoKey, sha, allowWrite, func() (*relmap.Survey, error) {
		return SurveyBuildSurvey(s, owner, userID, repoSource, sha)
	})
	if err != nil {
		s.host.Log().Warn("runs", "survey_failed", "the repo survey could not be built; the panel judges without it", "owner", owner, "run_id", runID, "repo", repoKey, "commit", sha, "error", err.Error())
		s.host.MarkStage(owner, runID, store.StageSurvey, store.StageFailed, "the repo survey could not be built; the panel judges without it")
		s.host.MarkStage(owner, runID, store.StageRelation, store.StageSkipped, "no survey, so no relation map")
		return ""
	}
	if _, serr := s.host.Runs().SetRunSurveySHA(owner, runID, sha); serr != nil {
		s.host.Log().Refuse("runs", "survey_sha_failed", "the run's survey commit was not stored", "owner", owner, "run_id", runID, "error", serr.Error())
	}
	files, links := 0, 0
	if sv.Relations != nil {
		files = len(sv.Relations.Files)
		links = len(sv.Relations.Resolved)
	}
	if cached {
		s.host.MarkStage(owner, runID, store.StageSurvey, store.StageDone, "cached")
	} else {
		s.host.MarkStage(owner, runID, store.StageSurvey, store.StageDone, fmt.Sprintf("built fresh, %d files, %d relations", files, links))
	}
	s.host.MarkStage(owner, runID, store.StageRelation, store.StageDone, fmt.Sprintf("%d files mapped, %d links", files, links))
	return s.host.RenderRelationSection(sv)
}

// markBaselineStage names a run's comparison point when its
// panel starts: if the run's repo already has a clean
// baseline, the baseline stage records it. Best effort by
// design: no baseline is the normal state, and a lookup
// failure leaves the stage waiting for the end-of-run stamp
// decision rather than failing anything.
func (s *Service) MarkBaselineStage(owner, runID string) {
	rec, err := s.host.Runs().GetRun(owner, runID)
	if err != nil {
		return
	}
	if !depth.Of(rec.Depth).CanStampBaseline() {
		s.host.MarkStage(owner, runID, store.StageBaseline, store.StageSkipped, "run depth "+string(depth.Of(rec.Depth))+": only a full-depth run can stamp a baseline")
		return
	}
	repoSource := RepoSourceOf(rec.SourceType, rec.Source, rec.CompanionType, rec.CompanionSource)
	if repoSource == "" {
		return
	}
	o, r, _, ok := s.host.ParseGitHubRepoRef(repoSource)
	if !ok {
		return
	}
	repoKey := strings.ToLower(o) + "/" + strings.ToLower(r)
	b, found, err := s.Backend().BaselineFor(context.Background(), repoKey)
	if err != nil {
		s.host.Log().Warn("runs", "baseline_lookup_failed", "reading the repo baseline failed; the run proceeds without naming one", "owner", owner, "run_id", runID, "repo", repoKey, "error", err.Error())
		return
	}
	if !found {
		return
	}
	s.host.MarkStage(owner, runID, store.StageBaseline, store.StageDone, fmt.Sprintf("baseline %s from run %s", s.host.ShortSHA(b.CommitSHA), b.RunID))
}

// stampBaselineIfClean closes the baseline stage at the end
// of a finished run: a repo run with a pinned commit whose
// verdict is the clean verdict (export.VerdictFor's SHIP)
// stamps that commit as the repo's baseline, on the run
// record and in the survey store's per-repo index. A
// not-clean verdict closes the stage two ways: done naming
// the standing baseline when the repo already has one (the
// baseline stands; this run did not replace it), or skipped
// with the plain reason when it does not.
func (s *Service) StampBaselineIfClean(owner, runID string) {
	rec, err := s.host.Runs().GetRun(owner, runID)
	if err != nil {
		return
	}
	repoSource := RepoSourceOf(rec.SourceType, rec.Source, rec.CompanionType, rec.CompanionSource)
	if repoSource == "" {
		s.host.MarkStage(owner, runID, store.StageBaseline, store.StageSkipped, "not a repo run; no baseline to stamp")
		return
	}
	// The verdict comes through the one shared builder
	// (report_meta.go, Critic 1 fix, 2026-12-04): this
	// surface previously built its own Meta with no Depth
	// and no completeness, so a partial or quick panel could
	// stamp a clean baseline its verdict never earned.
	rep := s.host.ReportForRun(rec)
	repoKey := ""
	if o, r, _, ok := s.host.ParseGitHubRepoRef(repoSource); ok {
		repoKey = strings.ToLower(o) + "/" + strings.ToLower(r)
	}
	word, _ := export.VerdictFor(rep)
	if word != export.ShipClean {
		// A standing baseline changes what this stage says
		// (the reconciliation David ruled on): the stage
		// closes done naming the baseline that still stands
		// and the fact that this run did not replace it.
		// With no baseline on record, the plain skip stands.
		if repoKey != "" {
			if b, found, berr := s.Backend().BaselineFor(context.Background(), repoKey); berr == nil && found {
				s.host.MarkStage(owner, runID, store.StageBaseline, store.StageDone,
					fmt.Sprintf("baseline %s from run %s stands; this run was not clean", s.host.ShortSHA(b.CommitSHA), b.RunID))
				return
			}
		}
		s.host.MarkStage(owner, runID, store.StageBaseline, store.StageSkipped, "verdict not clean")
		return
	}
	if rec.SurveySHA == "" {
		s.host.MarkStage(owner, runID, store.StageBaseline, store.StageSkipped, "no pinned commit to stamp")
		return
	}
	b := store.BaselineRecord{
		CommitSHA: rec.SurveySHA, Verdict: string(word), RunID: runID,
		StampedAt: time.Now().UTC(), FormatVersion: store.FormatVersion,
	}
	if _, err := s.host.Runs().SetRunBaseline(owner, runID, &b); err != nil {
		s.host.Log().Refuse("runs", "baseline_stamp_failed", "the clean baseline was not stored on the run", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	if repoKey != "" {
		if err := s.Backend().putBaseline(context.Background(), repoKey, b); err != nil {
			s.host.Log().Warn("runs", "baseline_index_failed", "the clean baseline was stored on the run but not indexed by repo", "owner", owner, "run_id", runID, "repo", repoKey, "error", err.Error())
		}
	}
	s.host.MarkStage(owner, runID, store.StageBaseline, store.StageDone, "clean at "+s.host.ShortSHA(b.CommitSHA))
}

// sortedFolderNames is a tiny shared sort helper for the
// relation section renderer (precheck.go): folder names in
// ascending order.
func SortedFolderNames(set map[string]bool) []string {
	out := make([]string, 0, len(set))
	for k := range set {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}
