// Package persist is the workbench's one persistence
// module (modularity lane, Lane 8, Critic 8; the plumbing
// consolidation is record 66): the record store seam, the
// stored record shapes (DTOs) for every domain, and the
// Persister that adapts the in-memory stores (auth, runs,
// uploads, user data, GitHub installs, learnings, PR
// pending, queue seen) to the record store. The per-domain
// record shapes and DTO discipline from the data integrity
// lane stay exactly as they were; this module only owns the
// plumbing in one place.
package persist

import (
	"context"
	"crypto/sha256"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"sort"
	"sync"
	"sync/atomic"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/ghinstall"
	"criticworkbench/internal/learnings"
	"criticworkbench/internal/staging"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surrealdb"
)

// Persistence adapter: implements auth.Persister and store.Persister
// over the workbench's own SurrealDB (tables ccw_*), so accounts,
// sessions, API keys, runs, findings, and token logs survive
// restarts. Records carry password HASHES (PBKDF2) and hashed API
// keys only, never plaintext; the database is reachable only inside
// the compose network. This is the workbench database, not the
// Cortex knowledge brain (that is internal/cortexclient's job).
//
// Token logs are append-only, so their record key is the run ID plus
// the log timestamp in nanoseconds; loads sort them back into time
// order.
//
// Stored shapes are explicit DTOs (UserRecord, sessionRecord, and
// friends below), never the domain structs directly, for two
// measured reasons. First, auth.APIKey tags its Hash json:"-" so the
// hash can never ride an HTTP response; written directly, the record
// would drop the hash and every persisted key would die (audit
// 2026-10-29, finding 3). Second, SurrealDB injects its own record
// id into every record it returns, rendered LAST under the key "id"
// with the table prefixed form (ccw_user:`user-1`), while the app
// structs carry their identity in an untagged ID field stored as
// "ID". encoding/json matches keys case insensitively, so on
// hydration the injected id overwrote the clean ID: users came back
// keyed by the prefixed id while keys and sessions still referenced
// the clean one, and both failed closed with 401 after any restart
// (corpus gate proof 2026-10-30, section 7). Every DTO therefore
// carries a shadow field tagged json:"id" that soaks up the injected
// value on read and is omitted on write, plus an explicitly tagged
// ID field that always wins. The shadow also heals records written
// by the pre-DTO build: they carry the same clean "ID" field, so
// they hydrate correctly with no migration.

const (
	TableUser        = "ccw_user"
	TableSession     = "ccw_session"
	TableAPIKey      = "ccw_apikey"
	TableRun         = "ccw_run"
	TableRunSnapshot = "ccw_run_snapshot"
	TableRunPart     = "ccw_run_part"
	TableFinding     = "ccw_finding"
	TableTokenLog    = "ccw_tokenlog"
	TableUpload      = "ccw_upload"
	TableUploadChunk = "ccw_upload_chunk"
	tableActivity    = "ccw_activity"
	tableWebsite     = "ccw_website"
	tableGHInstall   = "ccw_ghinstall"
	tableLearning    = "ccw_learning"
)

// RecordStore is the slice of the SurrealDB client the adapter
// uses. *surrealdb.Client satisfies it. The seam exists so tests can
// drive the adapter, including its real JSON serialization, against
// a fake instead of a live database.
type RecordStore interface {
	Put(ctx context.Context, table, id string, record any) error
	Get(ctx context.Context, table, id string) (json.RawMessage, bool, error)
	GetAll(ctx context.Context, table string) ([]json.RawMessage, error)
	GetAllPaged(ctx context.Context, table string) ([]json.RawMessage, error)
	Delete(ctx context.Context, table, id string) error
}

type Persister struct {
	client RecordStore

	// log receives the adapter's own diag lines (the stale
	// save refusal, item 7). Set by AttachPersister; nil in
	// tests that build a Persister directly, and every use
	// is nil-guarded.
	log *diag.Logger

	// Save sequencing (data integrity lane item 7, Critic 3,
	// 2026-12-06): saveMu serializes SaveRunData calls whole,
	// so the sequence guard below and the finding bookkeeping
	// (item 5) never race a second save. runSaveSeqs is the
	// highest persist sequence applied per run, seeded by
	// LoadRuns from the stored records; a save arriving at or
	// below it is stale and skipped whole. Guarded by saveMu.
	// Lazily built; a zero Persister is usable.
	saveMu      sync.Mutex
	runSaveSeqs map[string]int64

	// Finding bookkeeping (data integrity lane item 5,
	// Critic 3, 2026-12-06): the set of finding records
	// currently stored per run, seeded by LoadRuns. A save's
	// snapshot is the run's complete finding set, so any
	// stored record absent from it was cleared in memory and
	// its record is deleted; before the lane saves only
	// upserted, so cleared findings resurrected on restart.
	// Guarded by saveMu. Lazily built.
	runFindingIDs map[string]map[string]bool

	// Upload split state: the chunk fingerprint and part count of
	// the last successful chunk write per upload, so header-only
	// mutations (submit, verdict) do not rewrite every chunk part.
	// Guarded by uploadMu. Lazily built; a zero Persister is usable.
	uploadMu    sync.Mutex
	uploadParts map[string]uploadPartState

	// Run snapshot state: which runs are stored split (see
	// saveRunRecord), so a run that once outgrew the plain record
	// keeps writing split form and never leaves two competing
	// copies. runMu also serializes run record writes: two
	// mutations of one run landing together must not interleave
	// their split parts under one header. Guarded by runMu.
	// Lazily built; a zero Persister is usable.
	runMu      sync.Mutex
	runSnapped map[string]bool
}

// uploadPartState remembers how one upload's chunks were last
// written: their fingerprint, how many part records they occupy,
// and whether they were written in split form at all (a hydrated
// legacy inline record is not split until its first re-save).
type uploadPartState struct {
	fingerprint string
	parts       int
	split       bool
}

// Boot persistence state. setup.go consults it before opening the
// first-run setup page, because a boot whose hydration failed has
// an empty in-memory user count for the wrong reason: the accounts
// exist, they just did not load. Treating that empty count as
// "first run" would let the first internet visitor create the
// admin account and write it through to the real database
// (audit 2026-10-29, finding 1). The state is therefore fail
// closed: setup opens only when persistence is not configured at
// all, or when hydration completed.
var (
	PersistConfigured atomic.Bool
	PersistHealthy    atomic.Bool
)

// PersistenceDegraded reports whether a workbench database is
// configured but hydration did not complete at boot. While it is
// true the server is running degraded and /setup stays closed.
func PersistenceDegraded() bool {
	return PersistConfigured.Load() && !PersistHealthy.Load()
}

// AttachPersistence wires both stores to the workbench SurrealDB
// when it is configured. Persistence is all-or-nothing at boot: if
// the database is configured but unreachable, the stores stay
// in-memory, the failure is logged as an error, and the boot state
// records the degradation so /setup fails closed instead of
// reopening (finding 1). Silently losing accounts on the next
// restart is worse than a loud boot, and a quietly reopened setup
// page is worse than both. When the database is not configured at
// all (unit tests, local runs), the in-memory mode is logged once
// so the state is never a surprise, and setup keeps its first-run
// behavior.
func AttachPersistence(cfg config.Config, log *diag.Logger, authStore *auth.Store, runs *store.Memory) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		PersistConfigured.Store(false)
		PersistHealthy.Store(false)
		log.Warn("workbench", "persistence_off", "no workbench database configured; accounts, keys, and runs live in memory only")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		PersistConfigured.Store(true)
		PersistHealthy.Store(false)
		log.Error("workbench", "persistence_unavailable", "workbench database configured but the client could not be built; the server is running degraded and /setup is closed until a healthy restart", "error", err.Error())
		return
	}
	AttachPersister(&Persister{client: client}, cfg.SurrealDB, log, authStore, runs)
}

// deleteRecord deletes one record and logs a failure at
// Warn (Lane 6 item 9, Critic 9, 2026-12-07). The deletes
// routed through here stay non-fatal by design (each call
// site explains why a survivor is harmless: readers prefer
// the newer copy), but a failure is never silent anymore:
// the line names the table, the record ID, and the error.
func (p *Persister) deleteRecord(ctx context.Context, table, id string) {
	if err := p.client.Delete(ctx, table, id); err != nil && p.log != nil {
		p.log.Warn("persist", "persist_delete_failed", "a persistence delete failed; the stale record survives and readers prefer the newer copy", "table", table, "record_id", id, "error", err.Error())
	}
}

// AttachPersister hydrates both stores from p and records the boot
// persistence state. Split out of AttachPersistence so tests can
// drive hydration success and failure with a fake RecordStore.
// Any hydration failure leaves the state degraded: /setup closed,
// and the degraded state logged plainly, until the next restart.
func AttachPersister(p *Persister, dbName string, log *diag.Logger, authStore *auth.Store, runs *store.Memory) {
	p.log = log
	PersistConfigured.Store(true)
	PersistHealthy.Store(false)
	if err := authStore.SetPersister(p, log); err != nil {
		log.Error("workbench", "persistence_unavailable", "auth hydration failed; the server is running degraded and /setup is closed until the database loads cleanly at boot", "error", err.Error())
		return
	}
	if err := runs.SetPersister(p, log); err != nil {
		// Fail closed as one unit: auth hydrated, but a degraded
		// boot must be uniformly memory-only, so detach the auth
		// Persister too rather than letting one store write through
		// while the other cannot. (The run store never attaches on
		// a failed load, and the auth store now detaches itself on
		// a failed load; this call covers the split outcome.)
		if derr := authStore.SetPersister(nil, log); derr != nil {
			log.Error("workbench", "persistence_unavailable", "detaching the auth Persister after run hydration failed also failed", "error", derr.Error())
		}
		log.Error("workbench", "persistence_unavailable", "run hydration failed; the server is running degraded, persistence is detached for this boot, and /setup is closed until the database loads cleanly at boot", "error", err.Error())
		return
	}
	PersistHealthy.Store(true)
	log.Verdict("workbench", "persistence_on", "accounts, keys, and runs are stored in the workbench database",
		"db", dbName, "users", authStore.UserCount())
}

func Decode[T any](raws []json.RawMessage) ([]T, error) {
	out := make([]T, 0, len(raws))
	for _, raw := range raws {
		var v T
		if err := json.Unmarshal(raw, &v); err != nil {
			return nil, err
		}
		out = append(out, v)
	}
	return out, nil
}

// ---------------------------------------------------------------------------
// Auth records (ccw_user, ccw_session, ccw_apikey)
// ---------------------------------------------------------------------------

// UserRecord is the stored shape of an auth.User in ccw_user. The
// field tags pin the names the pre-DTO build already wrote, so old
// records read back unchanged; SurrealID is the shadow described in
// the package comment.
type UserRecord struct {
	SurrealID string    `json:"id,omitempty"`
	ID        string    `json:"ID"`
	Owner     string    `json:"Owner"`
	Email     string    `json:"Email"`
	Role      string    `json:"Role"`
	Approved  bool      `json:"Approved"`
	PassHash  string    `json:"PassHash"`
	CreatedAt time.Time `json:"CreatedAt"`
}

func UserToRecord(u auth.User) UserRecord {
	return UserRecord{
		ID:        u.ID,
		Owner:     string(u.Owner),
		Email:     u.Email,
		Role:      string(u.Role),
		Approved:  u.Approved,
		PassHash:  u.PassHash,
		CreatedAt: u.CreatedAt,
	}
}

func (r UserRecord) ToUser() auth.User {
	return auth.User{
		ID:        r.ID,
		Owner:     auth.Owner(r.Owner),
		Email:     r.Email,
		Role:      auth.Role(r.Role),
		Approved:  r.Approved,
		PassHash:  r.PassHash,
		CreatedAt: r.CreatedAt,
	}
}

// sessionRecord is the stored shape of an auth.Session in
// ccw_session. A session's identity is its Token; the shadow field
// keeps the injected record id from ever landing anywhere near it.
type sessionRecord struct {
	SurrealID string    `json:"id,omitempty"`
	Token     string    `json:"Token"`
	UserID    string    `json:"UserID"`
	ExpiresAt time.Time `json:"ExpiresAt"`
}

func sessionToRecord(s auth.Session) sessionRecord {
	return sessionRecord{Token: s.Token, UserID: s.UserID, ExpiresAt: s.ExpiresAt}
}

func (r sessionRecord) toSession() auth.Session {
	return auth.Session{Token: r.Token, UserID: r.UserID, ExpiresAt: r.ExpiresAt}
}

// apiKeyRecord is the stored shape of an auth.APIKey in
// ccw_apikey. It exists because auth.APIKey tags Hash `json:"-"`
// on purpose, so the hash can never ride an HTTP response, and
// that same tag made the record writer drop the hash entirely:
// every persisted key came back from LoadAuth with an empty hash
// and could never authenticate again (audit 2026-10-29, finding
// 3). The adapter therefore converts explicitly. Hash is carried
// under its own field here and only here, inside the database
// record; the in-memory type's JSON hygiene is unchanged.
type apiKeyRecord struct {
	SurrealID  string     `json:"id,omitempty"`
	ID         string     `json:"ID"`
	UserID     string     `json:"UserID"`
	Name       string     `json:"Name"`
	Prefix     string     `json:"Prefix"`
	CreatedAt  time.Time  `json:"CreatedAt"`
	LastUsedAt *time.Time `json:"LastUsedAt"`
	Revoked    bool       `json:"Revoked"`
	Hash       string     `json:"Hash"`
}

func keyToRecord(k auth.APIKey) apiKeyRecord {
	return apiKeyRecord{
		ID:         k.ID,
		UserID:     k.UserID,
		Name:       k.Name,
		Prefix:     k.Prefix,
		CreatedAt:  k.CreatedAt,
		LastUsedAt: k.LastUsedAt,
		Revoked:    k.Revoked,
		Hash:       k.Hash,
	}
}

func (r apiKeyRecord) toKey() auth.APIKey {
	return auth.APIKey{
		ID:         r.ID,
		UserID:     r.UserID,
		Name:       r.Name,
		Prefix:     r.Prefix,
		CreatedAt:  r.CreatedAt,
		LastUsedAt: r.LastUsedAt,
		Revoked:    r.Revoked,
		Hash:       r.Hash,
	}
}

func (p *Persister) SaveUser(u auth.User) error {
	return p.client.Put(context.Background(), TableUser, u.ID, UserToRecord(u))
}

func (p *Persister) SaveSession(s auth.Session) error {
	return p.client.Put(context.Background(), TableSession, s.Token, sessionToRecord(s))
}

func (p *Persister) DeleteSession(token string) error {
	return p.client.Delete(context.Background(), TableSession, token)
}

func (p *Persister) SaveAPIKey(k auth.APIKey) error {
	return p.client.Put(context.Background(), TableAPIKey, k.ID, keyToRecord(k))
}

func (p *Persister) LoadAuth() ([]auth.User, []auth.Session, []auth.APIKey, error) {
	ctx := context.Background()
	rawUsers, err := p.client.GetAll(ctx, TableUser)
	if err != nil {
		return nil, nil, nil, err
	}
	userRecs, err := Decode[UserRecord](rawUsers)
	if err != nil {
		return nil, nil, nil, err
	}
	users := make([]auth.User, 0, len(userRecs))
	for _, rec := range userRecs {
		users = append(users, rec.ToUser())
	}
	rawSessions, err := p.client.GetAll(ctx, TableSession)
	if err != nil {
		return nil, nil, nil, err
	}
	sessionRecs, err := Decode[sessionRecord](rawSessions)
	if err != nil {
		return nil, nil, nil, err
	}
	sessions := make([]auth.Session, 0, len(sessionRecs))
	for _, rec := range sessionRecs {
		sessions = append(sessions, rec.toSession())
	}
	rawKeys, err := p.client.GetAll(ctx, TableAPIKey)
	if err != nil {
		return nil, nil, nil, err
	}
	recs, err := Decode[apiKeyRecord](rawKeys)
	if err != nil {
		return nil, nil, nil, err
	}
	keys := make([]auth.APIKey, 0, len(recs))
	for _, rec := range recs {
		keys = append(keys, rec.toKey())
	}
	return users, sessions, keys, nil
}

// ---------------------------------------------------------------------------
// Run records (ccw_run, ccw_finding, ccw_tokenlog)
// ---------------------------------------------------------------------------

// RunRecord is the stored shape of a store.Run in ccw_run. Runs
// share the section 7 flaw with users: an untagged ID field, so a
// hydrated run came back keyed by its prefixed record id while its
// findings and token logs still referenced the clean run ID, and
// LoadRuns silently dropped them from the bundle.
//
// JudgeRoute, FailureReason, and Mode ride the record since the
// data integrity lane (2026-12-06): the pre-lane DTO dropped all
// three on every save, so a restart silently lost which judge
// route judged the run, why it failed, and whether it ran as a
// single-critic run. Records written before the lane carry none
// of the three and hydrate with them empty, which the store
// already reads as "predates the stamp".
type criticStateRecord struct {
	ID      int    `json:"ID"`
	Status  string `json:"Status"`
	Percent int    `json:"Percent"`
	// Unit and StartedAt carry the in-flight unit name and
	// call start (progress honesty, Critic 1 fix,
	// 2026-12-04). Records written before the fields
	// existed read back empty and zero, exactly as a critic
	// that is not running presents.
	Unit      string    `json:"Unit,omitempty"`
	StartedAt time.Time `json:"StartedAt,omitempty"`
}

type stageStateRecord struct {
	ID            string    `json:"ID"`
	Status        string    `json:"Status"`
	Detail        string    `json:"Detail"`
	UpdatedAt     time.Time `json:"UpdatedAt"`
	FormatVersion int       `json:"FormatVersion"`
}

type RouteCountRecord struct {
	Key   string `json:"Key"`
	Files int    `json:"Files"`
}

type RouteInventoryRecord struct {
	TotalFiles    int                `json:"TotalFiles"`
	ByLanguage    []RouteCountRecord `json:"ByLanguage"`
	ByKind        []RouteCountRecord `json:"ByKind"`
	FormatVersion int                `json:"FormatVersion"`
}

type verificationRecord struct {
	Claim     string `json:"Claim"`
	Status    string `json:"Status"`
	FaceQuote string `json:"FaceQuote"`
	CodeQuote string `json:"CodeQuote"`
	Note      string `json:"Note"`
}

// coverageRecord is the stored shape of one coverage
// receipt (TODO T-H.26 pattern 3).
type gapAuditRecord struct {
	Rounds        int    `json:"Rounds"`
	Added         int    `json:"Added"`
	StopReason    string `json:"StopReason"`
	FormatVersion int    `json:"FormatVersion"`
}

func gapAuditToRecord(g *store.GapAuditRecord) *gapAuditRecord {
	if g == nil {
		return nil
	}
	return &gapAuditRecord{Rounds: g.Rounds, Added: g.Added, StopReason: g.StopReason, FormatVersion: g.FormatVersion}
}

func (g *gapAuditRecord) toGapAudit() *store.GapAuditRecord {
	if g == nil {
		return nil
	}
	return &store.GapAuditRecord{Rounds: g.Rounds, Added: g.Added, StopReason: g.StopReason, FormatVersion: g.FormatVersion}
}

type coverageRecord struct {
	Section       int    `json:"Section"`
	Pass          string `json:"Pass"`
	Critic        int    `json:"Critic"`
	Findings      int    `json:"Findings"`
	FormatVersion int    `json:"FormatVersion"`
}

// dropRecord is the stored shape of a store.DropRecord: one
// dropped finding kept beside the run's drop counts
// (calibration fix pack, 2026-11-11).
type dropRecord struct {
	Critic        int    `json:"Critic"`
	Reason        string `json:"Reason"`
	Title         string `json:"Title"`
	File          string `json:"File"`
	Line          int    `json:"Line"`
	Quote         string `json:"Quote"`
	Section       int    `json:"Section"`
	FormatVersion int    `json:"FormatVersion"`
}

type BaselineRecord struct {
	CommitSHA     string    `json:"CommitSHA"`
	Verdict       string    `json:"Verdict"`
	RunID         string    `json:"RunID"`
	StampedAt     time.Time `json:"StampedAt"`
	FormatVersion int       `json:"FormatVersion"`
}

func BaselineToRecord(b *store.BaselineRecord) *BaselineRecord {
	if b == nil {
		return nil
	}
	return &BaselineRecord{
		CommitSHA: b.CommitSHA, Verdict: b.Verdict, RunID: b.RunID,
		StampedAt: b.StampedAt, FormatVersion: b.FormatVersion,
	}
}

func (r *BaselineRecord) ToBaseline() *store.BaselineRecord {
	if r == nil {
		return nil
	}
	return &store.BaselineRecord{
		CommitSHA: r.CommitSHA, Verdict: r.Verdict, RunID: r.RunID,
		StampedAt: r.StampedAt, FormatVersion: r.FormatVersion,
	}
}

type RunRecord struct {
	SurrealID         string                `json:"id,omitempty"`
	ID                string                `json:"ID"`
	Owner             string                `json:"Owner"`
	Title             string                `json:"Title"`
	Status            string                `json:"Status"`
	Progress          int                   `json:"Progress"`
	SourceType        string                `json:"SourceType"`
	Source            string                `json:"Source"`
	SourcePath        string                `json:"SourcePath"`
	Critics           []criticStateRecord   `json:"Critics"`
	Stages            []stageStateRecord    `json:"Stages"`
	Route             *RouteInventoryRecord `json:"Route"`
	Baseline          *BaselineRecord       `json:"Baseline"`
	SurveySHA         string                `json:"SurveySHA"`
	RulebookHash      string                `json:"RulebookHash"`
	Profile           string                `json:"Profile"`
	CompanionType     string                `json:"CompanionType"`
	CompanionSource   string                `json:"CompanionSource"`
	Verification      []verificationRecord  `json:"Verification"`
	Coverage          []coverageRecord      `json:"Coverage"`
	VerificationDrops int                   `json:"VerificationDrops"`
	FailureKind       string                `json:"FailureKind"`
	FailureReason     string                `json:"FailureReason"`
	Verdict           string                `json:"Verdict"`
	VerdictBasis      string                `json:"VerdictBasis"`
	Drops             map[string]int        `json:"Drops"`
	DropDetails       []dropRecord          `json:"DropDetails"`
	ResultEmailedAt   time.Time             `json:"ResultEmailedAt"`
	FindingsTotal     int                   `json:"FindingsTotal"`
	Diagram           string                `json:"Diagram,omitempty"`
	Model             string                `json:"Model"`
	Thinking          string                `json:"Thinking"`
	Provider          string                `json:"Provider"`
	JudgeRoute        string                `json:"JudgeRoute"`
	ReplyTokens       int                   `json:"ReplyTokens"`
	EnginePrecheckMS  int                   `json:"EnginePrecheckMS"`
	Fallback          string                `json:"Fallback"`
	// FallbackRoute and FallbackModel are the split fallback
	// stamps (data integrity lane item 4, Critic 3,
	// 2026-12-06). Fallback above is written by pre-lane
	// builds only; toRun heals it into the split fields (the
	// capacity chain's "local" reads as the route, any other
	// value as the quota failover's model) and RunToRecord
	// no longer writes it.
	FallbackRoute string `json:"FallbackRoute"`
	FallbackModel string `json:"FallbackModel"`
	Depth         string `json:"Depth"`
	Mode          string `json:"Mode"`
	// PanelSize rides the record since the Lane H landing
	// fix (2026-12-09): Lane H stamped the size on store.Run
	// but the DTO dropped it on every save, so a run
	// rehydrated after a restart read PanelSeats as five
	// whatever size it seated. Records written before the
	// fix carry no stamp and hydrate zero, which PanelSeats
	// already reads as the historical five.
	PanelSize        int                   `json:"PanelSize"`
	GapAudit         *gapAuditRecord       `json:"GapAudit"`
	RiskLane         *store.RiskLaneRecord `json:"RiskLane,omitempty"`
	Pack             *store.PackRecord     `json:"Pack,omitempty"`
	DiffPR           int                   `json:"DiffPR"`
	DiffBase         string                `json:"DiffBase"`
	DiffHead         string                `json:"DiffHead"`
	ResultsRepo      string                `json:"ResultsRepo"`
	ResultsPath      string                `json:"ResultsPath"`
	ResultsCommit    string                `json:"ResultsCommit"`
	Attempts         int                   `json:"Attempts"`
	AttemptStartedAt time.Time             `json:"AttemptStartedAt"`
	AttemptResume    bool                  `json:"AttemptResume"`
	RetryPending     bool                  `json:"RetryPending"`
	AttemptHistory   []attemptRecord       `json:"AttemptHistory"`
	CreatedAt        time.Time             `json:"CreatedAt"`
	CompletedAt      time.Time             `json:"CompletedAt,omitempty"`
	DurationSec      int                   `json:"DurationSec,omitempty"`
	FormatVersion    int                   `json:"FormatVersion"`
	// PersistSeq is the run's persistence sequence number
	// (data integrity lane item 7, Critic 3, 2026-12-06),
	// stamped by the store on every snapshot. LoadRuns seeds
	// the adapter's high-water mark from it, so the first
	// save after a restart outranks every save from before
	// it and an out-of-order save can never land an older
	// snapshot over a newer record.
	PersistSeq int64 `json:"PersistSeq"`
}

// attemptRecord is the stored shape of a store.AttemptRecord
// in ccw_run (run level retry, release 1.10.0); same shadow
// discipline as RunRecord.
type attemptRecord struct {
	Number       int       `json:"Number"`
	Stage        string    `json:"Stage"`
	Reason       string    `json:"Reason"`
	Error        string    `json:"Error"`
	ErrorTypes   string    `json:"ErrorTypes"`
	JudgeRoute   string    `json:"JudgeRoute"`
	Model        string    `json:"Model"`
	StartedAt    time.Time `json:"StartedAt"`
	EndedAt      time.Time `json:"EndedAt"`
	InputTokens  int       `json:"InputTokens"`
	OutputTokens int       `json:"OutputTokens"`
}

func attemptsToRecords(in []store.AttemptRecord) []attemptRecord {
	if in == nil {
		return nil
	}
	out := make([]attemptRecord, 0, len(in))
	for _, a := range in {
		out = append(out, attemptRecord{
			Number: a.Number, Stage: a.Stage, Reason: a.Reason, Error: a.Error,
			ErrorTypes: a.ErrorTypes, JudgeRoute: a.JudgeRoute, Model: a.Model,
			StartedAt: a.StartedAt, EndedAt: a.EndedAt,
			InputTokens: a.InputTokens, OutputTokens: a.OutputTokens,
		})
	}
	return out
}

func recordsToAttempts(in []attemptRecord) []store.AttemptRecord {
	if in == nil {
		return nil
	}
	out := make([]store.AttemptRecord, 0, len(in))
	for _, a := range in {
		out = append(out, store.AttemptRecord{
			Number: a.Number, Stage: a.Stage, Reason: a.Reason, Error: a.Error,
			ErrorTypes: a.ErrorTypes, JudgeRoute: a.JudgeRoute, Model: a.Model,
			StartedAt: a.StartedAt, EndedAt: a.EndedAt,
			InputTokens: a.InputTokens, OutputTokens: a.OutputTokens,
		})
	}
	return out
}

func RunToRecord(r store.Run) RunRecord {
	states := make([]criticStateRecord, 0, len(r.Critics))
	for _, c := range r.Critics {
		states = append(states, criticStateRecord{ID: c.ID, Status: c.Status, Percent: c.Percent, Unit: c.Unit, StartedAt: c.StartedAt})
	}
	stageStates := make([]stageStateRecord, 0, len(r.Stages))
	for _, s := range r.Stages {
		stageStates = append(stageStates, stageStateRecord{ID: s.ID, Status: s.Status, Detail: s.Detail, UpdatedAt: s.UpdatedAt, FormatVersion: s.FormatVersion})
	}
	var route *RouteInventoryRecord
	if r.Route != nil {
		route = &RouteInventoryRecord{TotalFiles: r.Route.TotalFiles, FormatVersion: r.Route.FormatVersion}
		if r.Route.ByLanguage != nil {
			route.ByLanguage = make([]RouteCountRecord, 0, len(r.Route.ByLanguage))
			for _, rc := range r.Route.ByLanguage {
				route.ByLanguage = append(route.ByLanguage, RouteCountRecord{Key: rc.Key, Files: rc.Files})
			}
		}
		if r.Route.ByKind != nil {
			route.ByKind = make([]RouteCountRecord, 0, len(r.Route.ByKind))
			for _, rc := range r.Route.ByKind {
				route.ByKind = append(route.ByKind, RouteCountRecord{Key: rc.Key, Files: rc.Files})
			}
		}
	}
	var coverage []coverageRecord
	if r.Coverage != nil {
		coverage = make([]coverageRecord, 0, len(r.Coverage))
		for _, cv := range r.Coverage {
			coverage = append(coverage, coverageRecord{Section: cv.Section, Pass: cv.Pass, Critic: cv.Critic, Findings: cv.Findings, FormatVersion: cv.FormatVersion})
		}
	}
	var verification []verificationRecord
	if r.Verification != nil {
		verification = make([]verificationRecord, 0, len(r.Verification))
		for _, v := range r.Verification {
			verification = append(verification, verificationRecord{Claim: v.Claim, Status: v.Status, FaceQuote: v.FaceQuote, CodeQuote: v.CodeQuote, Note: v.Note})
		}
	}
	var dropDetails []dropRecord
	if r.DropDetails != nil {
		dropDetails = make([]dropRecord, 0, len(r.DropDetails))
		for _, d := range r.DropDetails {
			dropDetails = append(dropDetails, dropRecord{Critic: d.Critic, Reason: d.Reason, Title: d.Title, File: d.File, Line: d.Line, Quote: d.Quote, Section: d.Section, FormatVersion: d.FormatVersion})
		}
	}
	return RunRecord{
		ID: r.ID, Owner: r.Owner, Title: r.Title, Status: r.Status,
		Progress: r.Progress, SourceType: r.SourceType, Source: r.Source, SourcePath: r.SourcePath, Critics: states, Stages: stageStates, Route: route, Baseline: BaselineToRecord(r.Baseline), SurveySHA: r.SurveySHA, RulebookHash: r.RulebookHash, Profile: r.Profile, CompanionType: r.CompanionType, CompanionSource: r.CompanionSource, Verification: verification, VerificationDrops: r.VerificationDrops, Coverage: coverage, GapAudit: gapAuditToRecord(r.GapAudit), RiskLane: r.RiskLane, Pack: r.Pack, FailureKind: r.FailureKind, FailureReason: r.FailureReason, Verdict: r.Verdict, VerdictBasis: r.VerdictBasis, Drops: r.Drops, DropDetails: dropDetails,
		ResultEmailedAt: r.ResultEmailedAt, FindingsTotal: r.FindingsTotal, Diagram: r.Diagram,
		Model: r.Model, Thinking: r.Thinking, Provider: r.Provider, JudgeRoute: r.JudgeRoute, ReplyTokens: r.ReplyTokens, EnginePrecheckMS: r.EnginePrecheckMS, FallbackRoute: r.FallbackRoute, FallbackModel: r.FallbackModel, Depth: r.Depth, Mode: r.Mode, PanelSize: r.PanelSize,
		DiffPR: r.DiffPR, DiffBase: r.DiffBase, DiffHead: r.DiffHead,
		ResultsRepo: r.ResultsRepo, ResultsPath: r.ResultsPath, ResultsCommit: r.ResultsCommit,
		Attempts: r.Attempts, AttemptStartedAt: r.AttemptStartedAt, AttemptResume: r.AttemptResume, RetryPending: r.RetryPending, AttemptHistory: attemptsToRecords(r.AttemptHistory),
		CreatedAt: r.CreatedAt, CompletedAt: r.CompletedAt, DurationSec: r.DurationSec, FormatVersion: r.FormatVersion, PersistSeq: r.PersistSeq,
	}
}

func (r RunRecord) ToRun() store.Run {
	states := make([]store.CriticState, 0, len(r.Critics))
	for _, c := range r.Critics {
		states = append(states, store.CriticState{ID: c.ID, Status: c.Status, Percent: c.Percent, Unit: c.Unit, StartedAt: c.StartedAt})
	}
	stageStates := make([]store.StageState, 0, len(r.Stages))
	for _, s := range r.Stages {
		stageStates = append(stageStates, store.StageState{ID: s.ID, Status: s.Status, Detail: s.Detail, UpdatedAt: s.UpdatedAt, FormatVersion: s.FormatVersion})
	}
	var route *store.RouteInventory
	if r.Route != nil {
		route = &store.RouteInventory{TotalFiles: r.Route.TotalFiles, FormatVersion: r.Route.FormatVersion}
		if r.Route.ByLanguage != nil {
			route.ByLanguage = make([]store.RouteCount, 0, len(r.Route.ByLanguage))
			for _, rc := range r.Route.ByLanguage {
				route.ByLanguage = append(route.ByLanguage, store.RouteCount{Key: rc.Key, Files: rc.Files})
			}
		}
		if r.Route.ByKind != nil {
			route.ByKind = make([]store.RouteCount, 0, len(r.Route.ByKind))
			for _, rc := range r.Route.ByKind {
				route.ByKind = append(route.ByKind, store.RouteCount{Key: rc.Key, Files: rc.Files})
			}
		}
	}
	var coverage []store.CoverageEntry
	if r.Coverage != nil {
		coverage = make([]store.CoverageEntry, 0, len(r.Coverage))
		for _, cv := range r.Coverage {
			coverage = append(coverage, store.CoverageEntry{Section: cv.Section, Pass: cv.Pass, Critic: cv.Critic, Findings: cv.Findings, FormatVersion: cv.FormatVersion})
		}
	}
	var verification []store.VerificationEntry
	if r.Verification != nil {
		verification = make([]store.VerificationEntry, 0, len(r.Verification))
		for _, v := range r.Verification {
			verification = append(verification, store.VerificationEntry{Claim: v.Claim, Status: v.Status, FaceQuote: v.FaceQuote, CodeQuote: v.CodeQuote, Note: v.Note})
		}
	}
	var dropDetails []store.DropRecord
	if r.DropDetails != nil {
		dropDetails = make([]store.DropRecord, 0, len(r.DropDetails))
		for _, d := range r.DropDetails {
			dropDetails = append(dropDetails, store.DropRecord{Critic: d.Critic, Reason: d.Reason, Title: d.Title, File: d.File, Line: d.Line, Quote: d.Quote, Section: d.Section, FormatVersion: d.FormatVersion})
		}
	}
	// Fallback heal (data integrity lane item 4, Critic 3,
	// 2026-12-06): a record written before the split carries
	// only the single Fallback value. The capacity chain
	// stamped the route name "local"; the quota failover
	// stamped a model name. Classify the legacy value into
	// its split field so old records read with the chain
	// that actually fired named.
	fallbackRoute, fallbackModel := r.FallbackRoute, r.FallbackModel
	if fallbackRoute == "" && fallbackModel == "" && r.Fallback != "" {
		if r.Fallback == "local" {
			fallbackRoute = r.Fallback
		} else {
			fallbackModel = r.Fallback
		}
	}
	return store.Run{
		ID: r.ID, Owner: r.Owner, Title: r.Title, Status: r.Status,
		SourceType: r.SourceType, Source: r.Source, SourcePath: r.SourcePath, Critics: states, Stages: stageStates, Route: route, Baseline: r.Baseline.ToBaseline(), SurveySHA: r.SurveySHA,
		Progress: r.Progress, RulebookHash: r.RulebookHash, Profile: r.Profile, CompanionType: r.CompanionType, CompanionSource: r.CompanionSource, Verification: verification, VerificationDrops: r.VerificationDrops, Coverage: coverage, GapAudit: r.GapAudit.toGapAudit(), RiskLane: r.RiskLane, Pack: r.Pack, FailureKind: r.FailureKind, FailureReason: r.FailureReason, Verdict: r.Verdict, VerdictBasis: r.VerdictBasis, Drops: r.Drops, DropDetails: dropDetails,
		ResultEmailedAt: r.ResultEmailedAt, FindingsTotal: r.FindingsTotal, Diagram: r.Diagram,
		Model: r.Model, Thinking: r.Thinking, Provider: r.Provider, JudgeRoute: r.JudgeRoute, ReplyTokens: r.ReplyTokens, EnginePrecheckMS: r.EnginePrecheckMS, FallbackRoute: fallbackRoute, FallbackModel: fallbackModel, Depth: r.Depth, Mode: r.Mode, PanelSize: r.PanelSize,
		DiffPR: r.DiffPR, DiffBase: r.DiffBase, DiffHead: r.DiffHead,
		ResultsRepo: r.ResultsRepo, ResultsPath: r.ResultsPath, ResultsCommit: r.ResultsCommit,
		Attempts: r.Attempts, AttemptStartedAt: r.AttemptStartedAt, AttemptResume: r.AttemptResume, RetryPending: r.RetryPending, AttemptHistory: recordsToAttempts(r.AttemptHistory),
		CreatedAt: r.CreatedAt, CompletedAt: r.CompletedAt, DurationSec: r.DurationSec, FormatVersion: r.FormatVersion, PersistSeq: r.PersistSeq,
	}
}

// findingRecord is the stored shape of a store.Finding in
// ccw_finding; same shadow discipline as RunRecord.
type findingRecord struct {
	SurrealID     string    `json:"id,omitempty"`
	ID            string    `json:"ID"`
	RunID         string    `json:"RunID"`
	Owner         string    `json:"Owner"`
	Critic        int       `json:"Critic"`
	Severity      string    `json:"Severity"`
	Title         string    `json:"Title"`
	Evidence      string    `json:"Evidence"`
	File          string    `json:"File"`
	Line          int       `json:"Line"`
	Confidence    int       `json:"Confidence"`
	Category      string    `json:"Category"`
	ChecklistID   string    `json:"ChecklistID"`
	Scenario      string    `json:"Scenario"`
	EngineRuleID  string    `json:"EngineRuleID"`
	CreatedAt     time.Time `json:"CreatedAt"`
	FormatVersion int       `json:"FormatVersion"`
	// JudgeRoute, Model, and Attempt are the finding's
	// provenance (data integrity lane item 3, Critic 3,
	// 2026-12-06), stamped by the store at insert time and
	// never rewritten. Records written before the lane carry
	// none of them and hydrate empty and zero.
	JudgeRoute string `json:"JudgeRoute"`
	Model      string `json:"Model"`
	Attempt    int    `json:"Attempt"`
	// The pack provenance block (Lane D, 2026-12-09), added
	// fields only: records written before the lane carry none
	// of them and hydrate empty.
	PackBundleID       string   `json:"PackBundleID"`
	PackSlices         []string `json:"PackSlices"`
	PackSourceCommit   string   `json:"PackSourceCommit"`
	JudgeFitID         string   `json:"JudgeFitID"`
	CalibrationVerdict string   `json:"CalibrationVerdict"`
	CalibrationFactor  float64  `json:"CalibrationFactor"`
	CountingLabel      string   `json:"CountingLabel"`
}

func findingToRecord(f store.Finding) findingRecord {
	return findingRecord{
		ID: f.ID, RunID: f.RunID, Owner: f.Owner, Critic: f.Critic,
		Severity: f.Severity, Title: f.Title, Evidence: f.Evidence,
		File: f.File, Line: f.Line, Confidence: f.Confidence,
		Category: f.Category, ChecklistID: f.ChecklistID,
		Scenario:     f.Scenario,
		EngineRuleID: f.EngineRuleID,
		CreatedAt:    f.CreatedAt, FormatVersion: f.FormatVersion,
		JudgeRoute: f.JudgeRoute, Model: f.Model, Attempt: f.Attempt,
		PackBundleID: f.PackBundleID, PackSlices: f.PackSlices,
		PackSourceCommit:   f.PackSourceCommit,
		JudgeFitID:         f.JudgeFitID,
		CalibrationVerdict: f.CalibrationVerdict,
		CalibrationFactor:  f.CalibrationFactor,
		CountingLabel:      f.CountingLabel,
	}
}

func (r findingRecord) toFinding() store.Finding {
	return store.Finding{
		ID: r.ID, RunID: r.RunID, Owner: r.Owner, Critic: r.Critic,
		Severity: r.Severity, Title: r.Title, Evidence: r.Evidence,
		File: r.File, Line: r.Line, Confidence: r.Confidence,
		Category: r.Category, ChecklistID: r.ChecklistID,
		Scenario:     r.Scenario,
		EngineRuleID: r.EngineRuleID,
		CreatedAt:    r.CreatedAt, FormatVersion: r.FormatVersion,
		JudgeRoute: r.JudgeRoute, Model: r.Model, Attempt: r.Attempt,
		PackBundleID: r.PackBundleID, PackSlices: r.PackSlices,
		PackSourceCommit:   r.PackSourceCommit,
		JudgeFitID:         r.JudgeFitID,
		CalibrationVerdict: r.CalibrationVerdict,
		CalibrationFactor:  r.CalibrationFactor,
		CountingLabel:      r.CountingLabel,
	}
}

// tokenLogRecord is the stored shape of a store.TokenLog in
// ccw_tokenlog. A token log has no ID of its own (its record key is
// the run ID plus the log instant); the shadow is carried anyway so
// the injected record id has a defined, ignored home on every type
// this adapter stores.
type tokenLogRecord struct {
	SurrealID         string    `json:"id,omitempty"`
	RunID             string    `json:"RunID"`
	Owner             string    `json:"Owner"`
	Model             string    `json:"Model"`
	InputTokens       int       `json:"InputTokens"`
	OutputTokens      int       `json:"OutputTokens"`
	CachedInputTokens int       `json:"CachedInputTokens"`
	At                time.Time `json:"At"`
	FormatVersion     int       `json:"FormatVersion"`
}

func tokenLogToRecord(l store.TokenLog) tokenLogRecord {
	return tokenLogRecord{
		RunID: l.RunID, Owner: l.Owner, Model: l.Model,
		InputTokens: l.InputTokens, OutputTokens: l.OutputTokens,
		CachedInputTokens: l.CachedInputTokens,
		At:                l.At, FormatVersion: l.FormatVersion,
	}
}

func (r tokenLogRecord) toTokenLog() store.TokenLog {
	return store.TokenLog{
		RunID: r.RunID, Owner: r.Owner, Model: r.Model,
		InputTokens: r.InputTokens, OutputTokens: r.OutputTokens,
		CachedInputTokens: r.CachedInputTokens,
		At:                r.At, FormatVersion: r.FormatVersion,
	}
}

// ---------------------------------------------------------------------------
// Run snapshot split: a run record is written on EVERY mutation of
// its run, and the record carries everything the panel accumulates
// (drop details with their evidence quotes, coverage receipts,
// stage states, verification entries). A full panel outgrows the
// /key endpoint's 16,384 byte request body limit: calibration
// round 2's record measured about 30 KB, its snapshot writes
// failed with HTTP 413 some 130 times across the run, and the
// stored record lagged the live one from the moment it crossed
// the limit, so a restart would have rolled the run back to a
// partial snapshot. The fix is the split layout the uploads and
// avatars already use, applied to the run record itself:
//
//   - A run whose record JSON fits the body limit is stored
//     exactly as before, one record in ccw_run.
//   - A run whose record outgrows the limit is stored SPLIT: its
//     JSON is cut into fragment records in ccw_run_part (keyed
//     runID-NNNNNN, one fragment each, sized like the upload
//     fragments so JSON escaping can never push a part near the
//     limit), and a small header in ccw_run_snapshot records the
//     part count, the payload length, and its SHA-256. Parts are
//     written first and the header last, so a header never names
//     parts that are not there yet; the stale plain record is
//     deleted once the header lands, leaving one source of truth.
//   - Once a run is split it stays split (the Persister remembers,
//     seeded by LoadRuns), even if a later snapshot would fit
//     whole again: two competing copies of one run is the failure
//     this layout exists to prevent.
//   - LoadRuns reads the headers, fetches each run's parts one at
//     a time through Get, and verifies length and checksum before
//     trusting the payload: a torn snapshot fails hydration loud
//     rather than restoring a partial run.
//
// A snapshot write that still fails returns its error to the
// store layer, which logs the refusal with the run id
// ("run snapshot was not persisted"); nothing here swallows it.
// ---------------------------------------------------------------------------

const (
	// runSnapshotFormatVersion is the stored format version of a
	// run snapshot header. It rises only if the split layout
	// itself changes; the payload is the ordinary run record JSON.
	runSnapshotFormatVersion = 1
	// runFragmentBytes caps one fragment of a split run record.
	// It mirrors chunkTextFragmentBytes: JSON escaping can at
	// worst double a fragment (a quote becomes two bytes), and
	// 4096 raw bytes keeps even a pathological fragment far
	// inside the part budget including its small envelope.
	runFragmentBytes = 4096
)

// runSnapshotRecord is the stored header of one split run record
// in ccw_run_snapshot: where the payload lives and how to know it
// arrived whole.
type runSnapshotRecord struct {
	SurrealID     string    `json:"id,omitempty"`
	RunID         string    `json:"RunID"`
	Parts         int       `json:"Parts"`
	Bytes         int       `json:"Bytes"`
	SHA256        string    `json:"SHA256"`
	UpdatedAt     time.Time `json:"UpdatedAt"`
	FormatVersion int       `json:"FormatVersion"`
}

// runPartRecord is one fragment of a split run record in
// ccw_run_part, keyed by runPartID. Data is a byte slice of the
// run record JSON; fragments are opaque bytes (cut at byte
// offsets, never inside the JSON's meaning), so concatenation
// restores the payload exactly.
type runPartRecord struct {
	SurrealID string `json:"id,omitempty"`
	RunID     string `json:"RunID"`
	Seq       int    `json:"Seq"`
	Data      string `json:"Data"`
}

// runPartID is the record key of one run snapshot fragment.
func runPartID(runID string, seq int) string {
	return fmt.Sprintf("%s-%06d", runID, seq)
}

func (p *Persister) runIsSnapped(runID string) bool {
	p.runMu.Lock()
	defer p.runMu.Unlock()
	return p.runSnapped[runID]
}

func (p *Persister) markRunSnapped(runID string) {
	p.runMu.Lock()
	defer p.runMu.Unlock()
	if p.runSnapped == nil {
		p.runSnapped = make(map[string]bool)
	}
	p.runSnapped[runID] = true
}

// saveRunRecord writes one run record, whole in ccw_run when it
// fits and split when it does not (or once it ever has). See the
// section comment above for the layout and its invariants.
func (p *Persister) saveRunRecord(ctx context.Context, run store.Run) error {
	rec := RunToRecord(run)
	payload, err := json.Marshal(rec)
	if err != nil {
		return err
	}
	if len(payload) <= MaxRecordBodyBytes && !p.runIsSnapped(run.ID) {
		return p.client.Put(ctx, TableRun, run.ID, rec)
	}
	// Serialize split writes: parts from two snapshots of one run
	// landing together would interleave under one header.
	p.runMu.Lock()
	defer p.runMu.Unlock()
	if err := p.writeRunSnapshot(ctx, run.ID, payload); err != nil {
		return fmt.Errorf("persist: run snapshot for %s: %w", run.ID, err)
	}
	if p.runSnapped == nil {
		p.runSnapped = make(map[string]bool)
	}
	p.runSnapped[run.ID] = true
	// The snapshot is the record of truth now; drop the stale
	// plain record so no reader can resurrect the older copy. A
	// failed delete is harmless (LoadRuns prefers the snapshot)
	// but is logged through deleteRecord, never swallowed.
	p.deleteRecord(ctx, TableRun, run.ID)
	return nil
}

// writeRunSnapshot stores payload as fragment records plus a
// header, in that order, and removes fragment records a previous,
// larger snapshot left beyond the new part count. Callers hold
// runMu.
func (p *Persister) writeRunSnapshot(ctx context.Context, runID string, payload []byte) error {
	prevParts := 0
	raw, found, err := p.client.Get(ctx, TableRunSnapshot, runID)
	if err != nil {
		return err
	}
	if found {
		var prev runSnapshotRecord
		if err := json.Unmarshal(raw, &prev); err != nil {
			return fmt.Errorf("persist: decode previous snapshot header of run %s: %w", runID, err)
		}
		prevParts = prev.Parts
	}
	parts := 0
	for offset := 0; offset < len(payload); offset += runFragmentBytes {
		end := offset + runFragmentBytes
		if end > len(payload) {
			end = len(payload)
		}
		rec := runPartRecord{RunID: runID, Seq: parts, Data: string(payload[offset:end])}
		if err := p.client.Put(ctx, TableRunPart, runPartID(runID, parts), rec); err != nil {
			return err
		}
		parts++
	}
	sum := sha256.Sum256(payload)
	hdr := runSnapshotRecord{
		RunID: runID, Parts: parts, Bytes: len(payload),
		SHA256: fmt.Sprintf("%x", sum), UpdatedAt: time.Now().UTC(),
		FormatVersion: runSnapshotFormatVersion,
	}
	if err := p.client.Put(ctx, TableRunSnapshot, runID, hdr); err != nil {
		return err
	}
	for seq := parts; seq < prevParts; seq++ {
		p.deleteRecord(ctx, TableRunPart, runPartID(runID, seq))
	}
	return nil
}

// loadRunSnapshot fetches one split run record's fragments and
// verifies them against its header before decoding. Any break
// (a missing part, a length or checksum mismatch) is an error:
// hydration must fail loud rather than restore a partial run.
func (p *Persister) loadRunSnapshot(ctx context.Context, hdr runSnapshotRecord) (RunRecord, error) {
	var payload []byte
	for seq := 0; seq < hdr.Parts; seq++ {
		raw, found, err := p.client.Get(ctx, TableRunPart, runPartID(hdr.RunID, seq))
		if err != nil {
			return RunRecord{}, err
		}
		if !found {
			return RunRecord{}, fmt.Errorf("persist: run %s snapshot part %d is missing from %s", hdr.RunID, seq, TableRunPart)
		}
		var part runPartRecord
		if err := json.Unmarshal(raw, &part); err != nil {
			return RunRecord{}, fmt.Errorf("persist: decode snapshot part %d of run %s: %w", seq, hdr.RunID, err)
		}
		payload = append(payload, part.Data...)
	}
	if len(payload) != hdr.Bytes {
		return RunRecord{}, fmt.Errorf("persist: run %s snapshot holds %d bytes, header says %d", hdr.RunID, len(payload), hdr.Bytes)
	}
	if sum := sha256.Sum256(payload); fmt.Sprintf("%x", sum) != hdr.SHA256 {
		return RunRecord{}, fmt.Errorf("persist: run %s snapshot checksum mismatch; refusing to restore a torn snapshot", hdr.RunID)
	}
	var rec RunRecord
	if err := json.Unmarshal(payload, &rec); err != nil {
		return RunRecord{}, fmt.Errorf("persist: decode snapshot of run %s: %w", hdr.RunID, err)
	}
	return rec, nil
}

func (p *Persister) SaveRunData(run store.Run, findings []store.Finding, logs []store.TokenLog) error {
	ctx := context.Background()
	p.saveMu.Lock()
	defer p.saveMu.Unlock()
	// Sequence guard (data integrity lane item 7, Critic 3,
	// 2026-12-06): a snapshot whose sequence is at or below
	// the highest this adapter has already applied for the
	// run is stale: a newer snapshot is durable, and landing
	// this one would rewind the record (and resurrect
	// findings the newer snapshot no longer carries). The
	// save is skipped whole and named on the diag channel;
	// it is not an error, because the durable state is
	// already ahead of it. Sequence zero is an unsequenced
	// caller (a hand-built snapshot) and always writes.
	if run.PersistSeq > 0 {
		if last, ok := p.runSaveSeqs[run.ID]; ok && run.PersistSeq <= last {
			if p.log != nil {
				p.log.Warn("workbench", "persist_stale_save_skipped", "a run snapshot arrived after a newer one was already stored; the stale save was skipped", "run_id", run.ID, "seq", run.PersistSeq, "stored_seq", last)
			}
			return nil
		}
	}
	if err := p.saveRunRecord(ctx, run); err != nil {
		return err
	}
	for _, f := range findings {
		if err := p.client.Put(ctx, TableFinding, f.ID, findingToRecord(f)); err != nil {
			return err
		}
	}
	// Finding deletion (data integrity lane item 5, Critic 3,
	// 2026-12-06): the snapshot is the run's complete finding
	// set, so a stored record the snapshot no longer carries
	// was cleared in memory (the verify stage's rejection
	// path, a from-start retry's clear) and its record is
	// deleted here; before the lane the save only upserted,
	// so a cleared finding resurrected on the next restart
	// and contradicted the run's stored findings total. The
	// stored set is replaced only after every write and
	// delete lands, so a failed save retries its deletes on
	// the next save.
	keep := make(map[string]bool, len(findings))
	for _, f := range findings {
		keep[f.ID] = true
	}
	for id := range p.runFindingIDs[run.ID] {
		if !keep[id] {
			if err := p.client.Delete(ctx, TableFinding, id); err != nil {
				return err
			}
		}
	}
	// Token log keys (data integrity lane item 9, Critic 3,
	// 2026-12-06): the key is the run ID plus the log instant
	// at nanosecond precision, and two logs of one run can
	// share an instant (a fast local judge's calls recorded
	// in the same tick), so the plain key collided and the
	// later log overwrote the earlier one. Within one save,
	// the first log at an instant keeps the plain key and
	// later ones take -2, -3, ... suffixes. The store hands
	// over the run's complete log set in append order on
	// every save, so the assignment is deterministic across
	// saves: the same set always produces the same keys, no
	// orphan records accumulate, and no log is lost.
	seen := make(map[string]int, len(logs))
	for _, l := range logs {
		base := fmt.Sprintf("%s-%d", l.RunID, l.At.UnixNano())
		id := base
		if n := seen[base]; n > 0 {
			id = fmt.Sprintf("%s-%d", base, n+1)
		}
		seen[base]++
		if err := p.client.Put(ctx, TableTokenLog, id, tokenLogToRecord(l)); err != nil {
			return err
		}
	}
	if run.PersistSeq > 0 {
		if p.runSaveSeqs == nil {
			p.runSaveSeqs = make(map[string]int64)
		}
		p.runSaveSeqs[run.ID] = run.PersistSeq
	}
	if p.runFindingIDs == nil {
		p.runFindingIDs = make(map[string]map[string]bool)
	}
	p.runFindingIDs[run.ID] = keep
	return nil
}

func (p *Persister) LoadRuns() ([]store.RunBundle, error) {
	ctx := context.Background()
	rawRuns, err := p.client.GetAllPaged(ctx, TableRun)
	if err != nil {
		return nil, err
	}
	runRecs, err := Decode[RunRecord](rawRuns)
	if err != nil {
		return nil, err
	}
	// Split run records (see saveRunRecord) override or supply
	// their plain ccw_run copy: the snapshot is the record of
	// truth for any run that has one.
	rawSnaps, err := p.client.GetAllPaged(ctx, TableRunSnapshot)
	if err != nil {
		return nil, err
	}
	snapRecs, err := Decode[runSnapshotRecord](rawSnaps)
	if err != nil {
		return nil, err
	}
	if len(snapRecs) > 0 {
		byID := make(map[string]int, len(runRecs))
		for i := range runRecs {
			byID[runRecs[i].ID] = i
		}
		for _, hdr := range snapRecs {
			rec, err := p.loadRunSnapshot(ctx, hdr)
			if err != nil {
				return nil, err
			}
			if i, ok := byID[rec.ID]; ok {
				runRecs[i] = rec
			} else {
				byID[rec.ID] = len(runRecs)
				runRecs = append(runRecs, rec)
			}
			p.markRunSnapped(rec.ID)
		}
	}
	rawFindings, err := p.client.GetAllPaged(ctx, TableFinding)
	if err != nil {
		return nil, err
	}
	findingRecs, err := Decode[findingRecord](rawFindings)
	if err != nil {
		return nil, err
	}
	rawLogs, err := p.client.GetAllPaged(ctx, TableTokenLog)
	if err != nil {
		return nil, err
	}
	logRecs, err := Decode[tokenLogRecord](rawLogs)
	if err != nil {
		return nil, err
	}
	runs := make([]store.Run, 0, len(runRecs))
	for _, rec := range runRecs {
		runs = append(runs, rec.ToRun())
	}
	byRun := make(map[string]*store.RunBundle, len(runs))
	bundles := make([]store.RunBundle, 0, len(runs))
	for _, run := range runs {
		bundles = append(bundles, store.RunBundle{Run: run})
	}
	for i := range bundles {
		byRun[bundles[i].Run.ID] = &bundles[i]
	}
	for _, rec := range findingRecs {
		f := rec.toFinding()
		if b, ok := byRun[f.RunID]; ok {
			b.Findings = append(b.Findings, f)
		}
	}
	for _, rec := range logRecs {
		l := rec.toTokenLog()
		if b, ok := byRun[l.RunID]; ok {
			b.TokenLogs = append(b.TokenLogs, l)
		}
	}
	for i := range bundles {
		sort.Slice(bundles[i].TokenLogs, func(a, b int) bool {
			return bundles[i].TokenLogs[a].At.Before(bundles[i].TokenLogs[b].At)
		})
	}
	// Seed the save sequence high-water marks from the
	// records just loaded (data integrity lane item 7,
	// Critic 3, 2026-12-06): the first save after a restart
	// must outrank every save applied before it, and a stale
	// save still in flight from before the restart can never
	// land over the restored state.
	p.saveMu.Lock()
	if p.runSaveSeqs == nil {
		p.runSaveSeqs = make(map[string]int64)
	}
	for _, rec := range runRecs {
		if rec.PersistSeq > p.runSaveSeqs[rec.ID] {
			p.runSaveSeqs[rec.ID] = rec.PersistSeq
		}
	}
	// Seed the stored finding sets the same way (item 5):
	// the first save after a restart diffs against what the
	// load actually found, so a finding cleared before the
	// restart stays cleared.
	if p.runFindingIDs == nil {
		p.runFindingIDs = make(map[string]map[string]bool)
	}
	for _, rec := range findingRecs {
		set := p.runFindingIDs[rec.RunID]
		if set == nil {
			set = make(map[string]bool)
			p.runFindingIDs[rec.RunID] = set
		}
		set[rec.ID] = true
	}
	p.saveMu.Unlock()
	return bundles, nil
}

// ---------------------------------------------------------------------------
// Staging persistence (PLAN S12): the same Persister also implements
// staging.Persister, so staged uploads, their chunks, and their
// passports survive restarts exactly like accounts and runs do.
//
// Uploads are stored SPLIT, because one record per upload cannot
// work: SurrealDB 2.7.0's REST /key endpoint refuses request bodies
// over 16,384 bytes (HTTP 413, measured in the corpus gate proof,
// section 6), and a real upload snapshot is megabytes. The layout:
//
//   - ccw_upload holds one small header record per upload: the
//     staging.Upload plus ChunkParts, the number of part records.
//   - ccw_upload_chunk holds the chunks as a sequence of part
//     records keyed uploadID-NNNNNN, each packed to stay under
//     uploadPartBudget bytes of JSON, safely below the body limit.
//     A chunk's text is cut into rune-safe fragments across pieces
//     (and across parts when needed), because a single flatten
//     block can itself be megabytes; the chunk's metadata rides
//     once, on its first piece.
//
// LoadUploads reads the headers with one GetAll (headers are small)
// and then reads each upload's parts one record at a time through
// Get, so a roughly 50 MB upload hydrates without ever needing a
// whole-table response (the client's GetAll response cap is 8 MiB).
//
// Records written by the pre-split build carry their chunks inline
// in the header (the Chunks field). LoadUploads still reads those
// (healing read), and the first re-save of such an upload rewrites
// it in split form.
// ---------------------------------------------------------------------------

const (
	// MaxRecordBodyBytes is SurrealDB 2.7.0's measured request body
	// limit on the REST /key endpoint. Nothing this adapter writes
	// may reach it.
	MaxRecordBodyBytes = 16384
	// uploadPartBudget is the packing budget for one chunk part
	// record, with margin under MaxRecordBodyBytes for the record
	// id the server renders and any envelope-adjacent growth.
	uploadPartBudget = 12288
	// chunkTextFragmentBytes caps one piece of chunk text. JSON
	// escaping can inflate a fragment (a quote becomes two bytes, a
	// control character up to six), and 4096 raw bytes keeps even a
	// pathological fragment far inside the part budget.
	chunkTextFragmentBytes = 4096
)

// uploadRecord is the stored header shape of one staged upload in
// ccw_upload. Chunks is the legacy inline form, written only by the
// pre-split build and read here for healing; new writes leave it
// empty and set ChunkParts instead.
type uploadRecord struct {
	SurrealID  string          `json:"id,omitempty"`
	Upload     staging.Upload  `json:"Upload"`
	Chunks     []staging.Chunk `json:"Chunks,omitempty"`
	ChunkParts int             `json:"ChunkParts"`
}

// uploadChunkRecord is one part of an upload's chunks in
// ccw_upload_chunk, keyed by uploadPartID. Pieces are in chunk
// order; a chunk spanning pieces (or parts) appears as one Frag 0
// piece carrying its metadata followed by Frag 1..n text pieces.
type uploadChunkRecord struct {
	SurrealID string       `json:"id,omitempty"`
	UploadID  string       `json:"UploadID"`
	Seq       int          `json:"Seq"`
	Pieces    []chunkPiece `json:"Pieces"`
}

// chunkPiece is one fragment of one staged chunk inside a part
// record. Meta is set only on Frag 0 and carries the whole chunk
// with Text blanked; Text carries this fragment's slice of the
// chunk text (on Frag 0, the first slice).
type chunkPiece struct {
	Index int            `json:"Index"`
	Frag  int            `json:"Frag"`
	Meta  *staging.Chunk `json:"Meta,omitempty"`
	Text  string         `json:"Text"`
}

// uploadPartID is the record key of one chunk part.
func uploadPartID(uploadID string, seq int) string {
	return fmt.Sprintf("%s-%06d", uploadID, seq)
}

// Compile time proof that the adapter satisfies the staging seam.
var _ staging.Persister = (*Persister)(nil)

// fingerprintChunks hashes the identity of a chunk set (count,
// indexes, and full text) so SaveUploadData can tell a header-only
// mutation from a chunk change without diffing megabytes.
func fingerprintChunks(chunks []staging.Chunk) string {
	h := sha256.New()
	var num [8]byte
	binary.LittleEndian.PutUint64(num[:], uint64(len(chunks)))
	h.Write(num[:])
	for _, ch := range chunks {
		binary.LittleEndian.PutUint64(num[:], uint64(ch.Index))
		h.Write(num[:])
		binary.LittleEndian.PutUint64(num[:], uint64(len(ch.Text)))
		h.Write(num[:])
		h.Write([]byte(ch.Text))
	}
	return fmt.Sprintf("%x", h.Sum(nil))
}

// splitTextFragments cuts text into rune-safe slices of at most
// maxBytes bytes each. Empty text yields one empty fragment, so a
// chunk with no text still produces its Frag 0 piece.
func splitTextFragments(text string, maxBytes int) []string {
	if text == "" {
		return []string{""}
	}
	var frags []string
	start, size := 0, 0
	for i, r := range text {
		w := len(string(r))
		if size > 0 && size+w > maxBytes {
			frags = append(frags, text[start:i])
			start, size = i, 0
		}
		size += w
	}
	return append(frags, text[start:])
}

// packUploadParts turns an upload's chunks into part records, each
// marshaling to at most uploadPartBudget bytes. Packing is greedy
// and order preserving: pieces are appended to the current part
// until the next piece would cross the budget, then a new part
// starts. A single piece is always placed (fragments are capped
// small enough that one piece cannot cross the budget on its own).
func packUploadParts(uploadID string, chunks []staging.Chunk) []uploadChunkRecord {
	var parts []uploadChunkRecord
	cur := uploadChunkRecord{UploadID: uploadID, Seq: 0}
	flush := func() {
		if len(cur.Pieces) == 0 {
			return
		}
		parts = append(parts, cur)
		cur = uploadChunkRecord{UploadID: uploadID, Seq: len(parts)}
	}
	fits := func(rec uploadChunkRecord) bool {
		raw, err := json.Marshal(rec)
		return err == nil && len(raw) <= uploadPartBudget
	}
	for _, ch := range chunks {
		frags := splitTextFragments(ch.Text, chunkTextFragmentBytes)
		for fi, frag := range frags {
			piece := chunkPiece{Index: ch.Index, Frag: fi, Text: frag}
			if fi == 0 {
				meta := ch
				meta.Text = ""
				piece.Meta = &meta
			}
			if len(cur.Pieces) > 0 {
				trial := cur
				trial.Pieces = append(append([]chunkPiece{}, cur.Pieces...), piece)
				if !fits(trial) {
					flush()
				}
			}
			cur.Pieces = append(cur.Pieces, piece)
		}
	}
	flush()
	return parts
}

// assembleChunks reverses packUploadParts: pieces in order rebuild
// the chunks, concatenating each chunk's text fragments. Any break
// in the sequence (a fragment with no chunk start, fragments out of
// order) is an error: hydration must fail loud rather than restore
// a corrupted upload.
func assembleChunks(pieces []chunkPiece) ([]staging.Chunk, error) {
	var out []staging.Chunk
	for _, pc := range pieces {
		if pc.Frag == 0 {
			if pc.Meta == nil {
				return nil, fmt.Errorf("persist: chunk %d fragment 0 carries no metadata", pc.Index)
			}
			ch := *pc.Meta
			ch.Text = pc.Text
			out = append(out, ch)
			continue
		}
		if len(out) == 0 || out[len(out)-1].Index != pc.Index {
			return nil, fmt.Errorf("persist: chunk %d fragment %d has no preceding fragment 0", pc.Index, pc.Frag)
		}
		out[len(out)-1].Text += pc.Text
	}
	return out, nil
}

func (p *Persister) partState(uploadID string) (uploadPartState, bool) {
	p.uploadMu.Lock()
	defer p.uploadMu.Unlock()
	st, ok := p.uploadParts[uploadID]
	return st, ok
}

func (p *Persister) setPartState(uploadID string, st uploadPartState) {
	p.uploadMu.Lock()
	defer p.uploadMu.Unlock()
	if p.uploadParts == nil {
		p.uploadParts = make(map[string]uploadPartState)
	}
	p.uploadParts[uploadID] = st
}

func (p *Persister) SaveUploadData(up staging.Upload, chunks []staging.Chunk) error {
	ctx := context.Background()
	cp := make([]staging.Chunk, len(chunks))
	copy(cp, chunks)
	fp := fingerprintChunks(cp)
	state, known := p.partState(up.ID)
	parts := 0
	if !known || !state.split || state.fingerprint != fp {
		packed := packUploadParts(up.ID, cp)
		for _, part := range packed {
			if err := p.client.Put(ctx, TableUploadChunk, uploadPartID(up.ID, part.Seq), part); err != nil {
				return err
			}
		}
		parts = len(packed)
		if known && state.split && state.parts > parts {
			// The chunk set shrank: delete part records the new
			// header no longer references, so stale pieces can
			// never be reassembled by an older header count.
			for seq := parts; seq < state.parts; seq++ {
				p.deleteRecord(ctx, TableUploadChunk, uploadPartID(up.ID, seq))
			}
		}
		p.setPartState(up.ID, uploadPartState{fingerprint: fp, parts: parts, split: true})
	} else {
		parts = state.parts
	}
	hdr := uploadRecord{Upload: up, ChunkParts: parts}
	return p.client.Put(ctx, TableUpload, up.ID, hdr)
}

func (p *Persister) LoadUploads() ([]staging.UploadBundle, error) {
	ctx := context.Background()
	raws, err := p.client.GetAll(ctx, TableUpload)
	if err != nil {
		return nil, err
	}
	recs, err := Decode[uploadRecord](raws)
	if err != nil {
		return nil, err
	}
	bundles := make([]staging.UploadBundle, 0, len(recs))
	for _, rec := range recs {
		var chunks []staging.Chunk
		split := rec.ChunkParts > 0
		if split {
			var pieces []chunkPiece
			for seq := 0; seq < rec.ChunkParts; seq++ {
				raw, found, err := p.client.Get(ctx, TableUploadChunk, uploadPartID(rec.Upload.ID, seq))
				if err != nil {
					return nil, err
				}
				if !found {
					return nil, fmt.Errorf("persist: upload %s chunk part %d is missing from %s", rec.Upload.ID, seq, TableUploadChunk)
				}
				var part uploadChunkRecord
				if err := json.Unmarshal(raw, &part); err != nil {
					return nil, fmt.Errorf("persist: decode chunk part %d of upload %s: %w", seq, rec.Upload.ID, err)
				}
				pieces = append(pieces, part.Pieces...)
			}
			chunks, err = assembleChunks(pieces)
			if err != nil {
				return nil, err
			}
		} else {
			// Legacy inline snapshot (or a chunkless upload): the
			// chunks, when any, ride in the header itself.
			chunks = rec.Chunks
		}
		if chunks == nil {
			chunks = []staging.Chunk{}
		}
		if len(chunks) != rec.Upload.ChunkCount {
			return nil, fmt.Errorf("persist: upload %s restored %d chunks, header says %d", rec.Upload.ID, len(chunks), rec.Upload.ChunkCount)
		}
		p.setPartState(rec.Upload.ID, uploadPartState{
			fingerprint: fingerprintChunks(chunks),
			parts:       rec.ChunkParts,
			split:       split,
		})
		bundles = append(bundles, staging.UploadBundle{Upload: rec.Upload, Chunks: chunks})
	}
	return bundles, nil
}

// AttachUploadsPersistence wires the staging service to the
// workbench SurrealDB when it is configured, mirroring
// AttachPersistence: an unconfigured database leaves staging in
// memory and says so once; a configured but unreachable database
// logs the failure as an error and staging stays in memory for this
// process (staged uploads then do not survive a restart, which is
// the honest state, never a silent one).
func AttachUploadsPersistence(cfg config.Config, log *diag.Logger, uploads *staging.Service) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "staging_persistence_off", "no workbench database configured; staged uploads live in memory only")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "staging_persistence_unavailable", "workbench database configured but the client could not be built; staged uploads live in memory only", "error", err.Error())
		return
	}
	if err := uploads.SetPersister(&Persister{client: client}, log); err != nil {
		log.Error("workbench", "staging_persistence_unavailable", "staged upload hydration failed; staged uploads live in memory only", "error", err.Error())
		return
	}
	log.Verdict("workbench", "staging_persistence_on", "staged uploads are stored in the workbench database", "db", cfg.SurrealDB)
}

// ---------------------------------------------------------------------------
// User data records (ccw_activity, ccw_website)
// ---------------------------------------------------------------------------

// WebsiteRecordID is the stable record key of one website registry
// row: the user id and the domain, joined so the same (user,
// domain) pair always lands on the same record and a touch updates
// it in place. The pair's identity lives in the record fields
// themselves; the key only needs to be deterministic and unique
// per pair. User ids are system minted (user-<n>), so the double
// dash join cannot collide across pairs.
func WebsiteRecordID(userID, domain string) string {
	return userID + "--" + domain
}

func (p *Persister) SaveActivity(rec ActivityRecord) error {
	return p.client.Put(context.Background(), tableActivity, rec.ID, rec)
}

func (p *Persister) SaveWebsite(rec WebsiteRecord) error {
	return p.client.Put(context.Background(), tableWebsite, WebsiteRecordID(rec.UserID, rec.Domain), rec)
}

func (p *Persister) LoadUserData() ([]ActivityRecord, []WebsiteRecord, error) {
	ctx := context.Background()
	rawActivity, err := p.client.GetAll(ctx, tableActivity)
	if err != nil {
		return nil, nil, err
	}
	activities, err := Decode[ActivityRecord](rawActivity)
	if err != nil {
		return nil, nil, err
	}
	rawWebsites, err := p.client.GetAll(ctx, tableWebsite)
	if err != nil {
		return nil, nil, err
	}
	websites, err := Decode[WebsiteRecord](rawWebsites)
	if err != nil {
		return nil, nil, err
	}
	return activities, websites, nil
}

// BuildUserDataPersister builds the Persister the activity
// log and website registry write through, or nil when no
// workbench database is configured or the client cannot be
// built (both stated on the diag channel). The boot wiring
// hands the result to the account module's user data store.
func BuildUserDataPersister(cfg config.Config, log *diag.Logger) *Persister {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "user_data_persistence_off", "no workbench database configured; activity history and the website registry live in memory only")
		return nil
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "user_data_persistence_unavailable", "workbench database configured but the client could not be built; activity history and the website registry live in memory only", "error", err.Error())
		return nil
	}
	return &Persister{client: client}
}

// NewPersister builds a Persister over a record store
// client. Boot wiring uses the Attach functions; tests use
// this constructor over a fake store.
func NewPersister(client RecordStore, log *diag.Logger) *Persister {
	return &Persister{client: client, log: log}
}

// ---------------------------------------------------------------------------
// GitHub App installation records (ccw_ghinstall)
// ---------------------------------------------------------------------------

// ghinstallRecord is the stored shape of a ghinstall.Record. The
// shadow SurrealID soaks up the database's injected record id on
// read (see the DTO note at the top of this file); the record's
// own identity is its installation id, also the record key.
type ghinstallRecord struct {
	SurrealID      string    `json:"id,omitempty"`
	Version        int       `json:"Version"`
	Owner          string    `json:"Owner"`
	InstallationID int64     `json:"InstallationID"`
	GitHubLogin    string    `json:"GitHubLogin"`
	TargetType     string    `json:"TargetType"`
	Status         string    `json:"Status"`
	Kind           string    `json:"Kind"`
	Repo           string    `json:"Repo"`
	CreatedAt      time.Time `json:"CreatedAt"`
	UpdatedAt      time.Time `json:"UpdatedAt"`
}

func ghinstallRecordKey(installationID int64) string {
	return fmt.Sprintf("ghinstall-%d", installationID)
}

func (p *Persister) SaveGHInstall(rec ghinstall.Record) error {
	dto := ghinstallRecord{
		Version: rec.Version, Owner: rec.Owner, InstallationID: rec.InstallationID,
		GitHubLogin: rec.GitHubLogin, TargetType: rec.TargetType, Status: rec.Status,
		Kind: rec.Kind, Repo: rec.Repo,
		CreatedAt: rec.CreatedAt, UpdatedAt: rec.UpdatedAt,
	}
	return p.client.Put(context.Background(), tableGHInstall, ghinstallRecordKey(rec.InstallationID), dto)
}

func (p *Persister) DeleteGHInstall(installationID int64) error {
	return p.client.Delete(context.Background(), tableGHInstall, ghinstallRecordKey(installationID))
}

func (p *Persister) LoadGHInstalls() ([]ghinstall.Record, error) {
	raws, err := p.client.GetAll(context.Background(), tableGHInstall)
	if err != nil {
		return nil, err
	}
	dtos, err := Decode[ghinstallRecord](raws)
	if err != nil {
		return nil, err
	}
	out := make([]ghinstall.Record, 0, len(dtos))
	for _, d := range dtos {
		out = append(out, ghinstall.Record{
			Version: d.Version, Owner: d.Owner, InstallationID: d.InstallationID,
			GitHubLogin: d.GitHubLogin, TargetType: d.TargetType, Status: d.Status,
			Kind: d.Kind, Repo: d.Repo,
			CreatedAt: d.CreatedAt, UpdatedAt: d.UpdatedAt,
		})
	}
	return out, nil
}

// AttachGHInstallPersistence wires the installation registry to
// the workbench database when it is configured, mirroring
// AttachUploadsPersistence: unconfigured means in-memory with one
// plain log line; configured but broken is an error log and the
// registry lives in memory for this process, never silently.
func AttachGHInstallPersistence(cfg config.Config, log *diag.Logger, reg *ghinstall.Store) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "ghinstall_persistence_off", "no workbench database configured; GitHub App installation records live in memory only")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "ghinstall_persistence_unavailable", "workbench database configured but the client could not be built; installation records live in memory only", "error", err.Error())
		return
	}
	if err := reg.SetPersister(&Persister{client: client}, log); err != nil {
		log.Error("workbench", "ghinstall_persistence_unavailable", "installation record hydration failed; the registry lives in memory only for this process", "error", err.Error())
		return
	}
	log.Verdict("workbench", "ghinstall_persistence_on", "GitHub App installation records are stored in the workbench database", "db", cfg.SurrealDB)
}

// ---------------------------------------------------------------------------
// Learning records (ccw_learning)
// ---------------------------------------------------------------------------

// learningRecord is the stored shape of a learnings.Record.
// The shadow SurrealID soaks up the database's injected
// record id on read (see the DTO note at the top of this
// file); the record's own identity is its ID field, also
// the record key.
type learningRecord struct {
	SurrealID     string    `json:"id,omitempty"`
	ID            string    `json:"ID"`
	Owner         string    `json:"Owner"`
	RepoKey       string    `json:"RepoKey"`
	Kind          string    `json:"Kind"`
	FindingKey    string    `json:"FindingKey"`
	Text          string    `json:"Text"`
	CreatedAt     time.Time `json:"CreatedAt"`
	FormatVersion int       `json:"FormatVersion"`
}

func learningToRecord(r learnings.Record) learningRecord {
	return learningRecord{
		ID: r.ID, Owner: r.Owner, RepoKey: r.RepoKey, Kind: r.Kind,
		FindingKey: r.FindingKey, Text: r.Text, CreatedAt: r.CreatedAt,
		FormatVersion: r.FormatVersion,
	}
}

func (r learningRecord) toLearning() learnings.Record {
	return learnings.Record{
		ID: r.ID, Owner: r.Owner, RepoKey: r.RepoKey, Kind: r.Kind,
		FindingKey: r.FindingKey, Text: r.Text, CreatedAt: r.CreatedAt,
		FormatVersion: r.FormatVersion,
	}
}

func (p *Persister) SaveLearning(rec learnings.Record) error {
	return p.client.Put(context.Background(), tableLearning, rec.ID, learningToRecord(rec))
}

func (p *Persister) DeleteLearning(id string) error {
	return p.client.Delete(context.Background(), tableLearning, id)
}

func (p *Persister) LoadLearnings() ([]learnings.Record, error) {
	raws, err := p.client.GetAll(context.Background(), tableLearning)
	if err != nil {
		return nil, err
	}
	dtos, err := Decode[learningRecord](raws)
	if err != nil {
		return nil, err
	}
	out := make([]learnings.Record, 0, len(dtos))
	for _, d := range dtos {
		out = append(out, d.toLearning())
	}
	return out, nil
}

// AttachLearningPersistence wires the learnings registry to
// the workbench database when it is configured, mirroring
// AttachGHInstallPersistence: unconfigured means in-memory
// with one plain log line; configured but broken is an
// error log and the registry lives in memory for this
// process, never silently.
func AttachLearningPersistence(cfg config.Config, log *diag.Logger, reg *learnings.Store) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "learnings_persistence_off", "no workbench database configured; repo learnings live in memory only")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "learnings_persistence_unavailable", "workbench database configured but the client could not be built; repo learnings live in memory only", "error", err.Error())
		return
	}
	if err := reg.SetPersister(&Persister{client: client}, log); err != nil {
		log.Error("workbench", "learnings_persistence_unavailable", "learning record hydration failed; the registry lives in memory only for this process", "error", err.Error())
		return
	}
	log.Verdict("workbench", "learnings_persistence_on", "repo learnings are stored in the workbench database", "db", cfg.SurrealDB)
}
