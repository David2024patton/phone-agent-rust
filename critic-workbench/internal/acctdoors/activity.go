package acctdoors

// Per-user activity log (demo wave 2026-10-30): every account
// gets a history of what happened on it, signup, logins, runs,
// uploads, gate verdicts, website additions, avatar and secret
// changes, stamped from the SERVER clock only (a UTC instant plus
// the America/New_York calendar date, the same dating discipline
// as the ingest stamps in internal/staging). The dashboard API
// (dashboard_api.go) serves this log next to the website registry
// (websites.go); both live in the one userDataStore below.
//
// Logging is error tolerant by contract: logActivity never fails
// the user's action. The in-memory write cannot fail; a failed
// write-through to the database is reported on the diag channel
// and the entry stays in memory for this process.
//
// Persistence mirrors the rest of the workbench: stored shapes are
// explicit DTOs with a SurrealID shadow field that soaks up the
// record id SurrealDB injects on read, so the injected id can
// never overwrite a clean ID on hydration (the section 7 defect
// class documented in persist.go). The records are small (a few
// hundred bytes at most), far under the 16,384 byte SurrealDB
// REST body limit measured in the corpus gate proof, so one
// record per entry is safe and no splitting is needed. Wiring the
// store to the database is an attach call (attachUserDataPersistence)
// with the persister implemented beside the other adapters.

import (
	"sort"
	"sync"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/idgen"
	"criticworkbench/internal/persist"
	"criticworkbench/internal/tagging"
)

// Activity kinds recorded in the per-user log. Signup, login,
// avatar_set, and secret_set are logged by the auth, Profile, and
// secrets surfaces through the same helper; this lane wires
// run_created, upload_created, and website_added at its own call
// sites, and gate_verdict at the gate runner's verdict sink (see
// the integration wiring notes).
const (
	ActivitySignup        = "signup"
	ActivityLogin         = "login"
	ActivityRunCreated    = "run_created"
	ActivityUploadCreated = "upload_created"
	ActivityGateVerdict   = "gate_verdict"
	ActivityWebsiteAdded  = "website_added"
	ActivityAvatarSet     = "avatar_set"
	ActivitySecretSet     = "secret_set"
)

// DashboardActivityCap is how many activity entries the dashboard
// serves, newest first. The store keeps everything for the
// process lifetime; the cap bounds the response, not the record.
const DashboardActivityCap = 200

// ActivityEntry is one in-memory log line. Seq is a store-wide
// insertion counter so newest-first ordering is stable even when
// two entries share a nanosecond.
type ActivityEntry struct {
	ID     string
	UserID string
	Kind   string
	Detail string
	AtUTC  time.Time
	DateET string
	Seq    uint64
}

func activityToRecord(e ActivityEntry) persist.ActivityRecord {
	return persist.ActivityRecord{
		ID: e.ID, UserID: e.UserID, Kind: e.Kind, Detail: e.Detail,
		AtUTC: e.AtUTC, DateET: e.DateET,
	}
}

func activityEntryFromRecord(r persist.ActivityRecord) ActivityEntry {
	return ActivityEntry{
		ID: r.ID, UserID: r.UserID, Kind: r.Kind, Detail: r.Detail,
		AtUTC: r.AtUTC, DateET: r.DateET,
	}
}

// userDataPersister is the write-through seam for the activity log
// and the website registry. *persister (persist.go) satisfies it;
// attachUserData wires it at boot.
type userDataPersister interface {
	SaveActivity(rec persist.ActivityRecord) error
	SaveWebsite(rec persist.WebsiteRecord) error
	LoadUserData() ([]persist.ActivityRecord, []persist.WebsiteRecord, error)
}

// userDataStore holds the activity log and the website registry
// for every user, plus the optional write-through persister. One
// package-level instance serves the process (the app struct lives
// in main.go and cannot grow fields without an integration edit);
// user IDs are unique per account, so servers built side by side
// in tests stay isolated by key.
type userDataStore struct {
	mu        sync.Mutex
	seq       uint64
	activity  map[string][]ActivityEntry
	websites  map[string]map[string]*WebsiteEntry
	persister userDataPersister
}

var UserData = newUserDataStore()

func newUserDataStore() *userDataStore {
	return &userDataStore{
		activity: make(map[string][]ActivityEntry),
		websites: make(map[string]map[string]*WebsiteEntry),
	}
}

// reset clears all in-memory state and drops the persister. It
// exists for tests that need a clean store inside a shared
// process; production never calls it.
func (s *userDataStore) Reset() {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.seq = 0
	s.activity = make(map[string][]ActivityEntry)
	s.websites = make(map[string]map[string]*WebsiteEntry)
	s.persister = nil
}

func (s *userDataStore) setPersister(p userDataPersister) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.persister = p
}

func (s *userDataStore) PersisterRef() userDataPersister {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.persister
}

// hydrate loads persisted entries at boot. Activity is sorted by
// instant (insertion counters restart with the process), websites
// key in by user and domain.
func (s *userDataStore) hydrate(activities []persist.ActivityRecord, websites []persist.WebsiteRecord) {
	s.mu.Lock()
	defer s.mu.Unlock()
	for _, rec := range activities {
		e := activityEntryFromRecord(rec)
		s.seq++
		e.Seq = s.seq
		s.activity[e.UserID] = append(s.activity[e.UserID], e)
	}
	for _, list := range s.activity {
		sort.SliceStable(list, func(i, j int) bool { return list[i].AtUTC.Before(list[j].AtUTC) })
	}
	for _, rec := range websites {
		w := websiteEntryFromRecord(rec)
		byDomain, ok := s.websites[w.UserID]
		if !ok {
			byDomain = make(map[string]*WebsiteEntry)
			s.websites[w.UserID] = byDomain
		}
		byDomain[w.Domain] = &w
	}
}

// addActivity appends one entry stamped from the server clock.
func (s *userDataStore) addActivity(userID, kind, detail string, now time.Time) ActivityEntry {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.seq++
	e := ActivityEntry{
		ID:     idgen.NewPrefixedID("activity"),
		UserID: userID,
		Kind:   kind,
		Detail: detail,
		AtUTC:  now.UTC(),
		DateET: etDate(now),
		Seq:    s.seq,
	}
	s.activity[userID] = append(s.activity[userID], e)
	return e
}

// activityFor returns the user's entries newest first, capped at
// limit entries (a non-positive limit means the dashboard cap).
func (s *userDataStore) ActivityFor(userID string, limit int) []ActivityEntry {
	if limit <= 0 {
		limit = DashboardActivityCap
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	list := s.activity[userID]
	out := make([]ActivityEntry, 0, min(len(list), limit))
	for i := len(list) - 1; i >= 0 && len(out) < limit; i-- {
		out = append(out, list[i])
	}
	return out
}

// etLocation is America/New_York, loaded once, mirroring the
// staging service's loc(): a load failure falls back to UTC rather
// than failing the caller.
var etLocation = sync.OnceValue(func() *time.Location {
	loc, err := time.LoadLocation("America/New_York")
	if err != nil {
		return time.UTC
	}
	return loc
})

// etDate renders an instant as its America/New_York calendar day,
// the ingest dating pattern (tagging.DateLayout).
func etDate(t time.Time) string {
	return t.In(etLocation()).Format(tagging.DateLayout)
}

// logActivity records one event on a user's history. It is the
// single logging helper every surface uses: signup, login, run and
// upload creation, gate verdicts, website additions, avatar and
// secret changes. It never returns an error and never fails the
// caller's action; a failed database write-through is reported on
// the diag channel and the entry stays in memory.
func (s *Service) logActivity(userID, kind, detail string) {
	entry := UserData.addActivity(userID, kind, detail, time.Now().UTC())
	if p := UserData.PersisterRef(); p != nil {
		if err := p.SaveActivity(activityToRecord(entry)); err != nil && s.host.Log() != nil {
			s.host.Log().Warn("activity", "activity_persist_failed", "activity entry kept in memory only; the database write failed",
				"user_id", userID, "kind", kind, "error", err.Error())
		}
	}
}

// attachUserDataPersistence hydrates the activity log and website
// registry from the workbench database and turns on write-through,
// mirroring attachUploadsPersistence: a hydration failure is
// logged as an error and the store stays memory-only for this
// process, which is the honest state, never a silent one.
func AttachUserDataPersistence(p userDataPersister, log *diag.Logger) {
	activities, websites, err := p.LoadUserData()
	if err != nil {
		log.Error("workbench", "user_data_persistence_unavailable", "activity and website hydration failed; history and the website registry live in memory only", "error", err.Error())
		return
	}
	UserData.hydrate(activities, websites)
	UserData.setPersister(p)
	log.Verdict("workbench", "user_data_persistence_on", "activity log and website registry are stored in the workbench database",
		"activity_entries", len(activities), "websites", len(websites))
}
