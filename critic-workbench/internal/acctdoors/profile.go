package acctdoors

// Profiles and avatars (demo wave): every account gets a profile
// record (ccw_profile) carrying the person's display name, their
// candy palette color, their people-graph slug, their site role
// (owner or member, see signup_api.go), and whether they have a
// photo. The auth store predates multi-contributor accounts: its
// Owner type knows only david and chris and its Role type only
// admin and user, so the generalised people identity lives here,
// in the Profile, and the graph and dashboard lanes read it from
// here too.
//
// Storage follows the persistence discipline of persist.go:
// explicit DTOs with a shadow "id" field that soaks up the record
// id SurrealDB injects, never the domain structs directly. The
// backend is the same persist.RecordStore seam: a real SurrealDB client
// when one is configured (built lazily from the app config, the
// same condition attachPersistence uses), otherwise an in-memory
// record store, which is also what tests run against.
//
// Avatars obey the measured database trap: SurrealDB 2.7.0's REST
// /key endpoint refuses request bodies over 16,384 bytes (corpus
// gate proof, section 6), so an avatar is never one record. The
// base64 payload is split into ccw_avatar_part records of at most
// AvatarChunkChars each, written part first, with a small
// ccw_avatar meta record written last; reads fetch the parts one
// at a time through Get, so reassembly never needs a whole-table
// response either. A meta record whose parts are missing fails
// loud instead of serving a truncated image.

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"regexp"
	"strings"
	"sync"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/limit"
	"criticworkbench/internal/persist"
	"criticworkbench/internal/surrealdb"
	"criticworkbench/internal/webapi"
)

const (
	TableProfile    = "ccw_profile"
	TableAvatarMeta = "ccw_avatar"
	TableAvatarPart = "ccw_avatar_part"
)

// Avatar limits: configuration-shaped constants of this module.
// maxAvatarBytes caps the uploaded image; AvatarChunkChars caps
// one part's base64 payload so a whole part record stays far
// under the 16,384 byte body limit (the JSON envelope around an
// 8,192 character payload is a few hundred bytes).
const (
	maxAvatarBytes   = 512 << 10
	AvatarChunkChars = 8192
)

// Site roles: the generalised permission level for the public
// workbench. Privileged accounts (signup_api.go) are owners with
// no website limit; everyone else is a member.
const (
	SiteRoleOwner  = "owner"
	SiteRoleMember = "member"
)

// DefaultMemberWebsiteLimit is the per-member website cap David
// set for the demo wave; CRITIC_MEMBER_WEBSITE_LIMIT overrides.
const DefaultMemberWebsiteLimit = 3

// ProfileRecord is the stored shape of one profile in ccw_profile,
// keyed by user ID. Every field is explicitly tagged, and
// SurrealID is the shadow described in persist.go: it soaks up
// the injected record id on read and is omitted on write, so the
// clean UserID always wins.
type ProfileRecord struct {
	SurrealID string `json:"id,omitempty"`
	UserID    string `json:"user_id"`
	Slug      string `json:"slug"`
	Name      string `json:"name"`
	Color     string `json:"color"`
	HasPhoto  bool   `json:"has_photo"`
	SiteRole  string `json:"site_role"`
}

func (r ProfileRecord) toProfile() Profile {
	return Profile{
		UserID: r.UserID, Slug: r.Slug, Name: r.Name, Color: r.Color,
		HasPhoto: r.HasPhoto, SiteRole: r.SiteRole,
	}
}

// profile is the in-memory form handlers work with.
type Profile struct {
	UserID   string
	Slug     string
	Name     string
	Color    string
	HasPhoto bool
	SiteRole string
}

func profileToRecord(p Profile) ProfileRecord {
	return ProfileRecord{
		UserID: p.UserID, Slug: p.Slug, Name: p.Name, Color: p.Color,
		HasPhoto: p.HasPhoto, SiteRole: p.SiteRole,
	}
}

// avatarMetaRecord is the stored shape of one avatar header in
// ccw_avatar, keyed by user ID. Parts counts the ccw_avatar_part
// records that hold the base64 payload, in index order.
type avatarMetaRecord struct {
	SurrealID   string `json:"id,omitempty"`
	UserID      string `json:"user_id"`
	ContentType string `json:"content_type"`
	Parts       int    `json:"parts"`
	Bytes       int    `json:"bytes"`
}

// avatarPartRecord is one slice of an avatar's base64 payload in
// ccw_avatar_part, keyed by AvatarPartID(userID, idx).
type avatarPartRecord struct {
	SurrealID string `json:"id,omitempty"`
	UserID    string `json:"user_id"`
	Idx       int    `json:"idx"`
	Data      string `json:"data"`
}

func AvatarPartID(userID string, idx int) string {
	return fmt.Sprintf("%s-%06d", userID, idx)
}

// ProfileService is the profile and avatar store over one
// persist.RecordStore backend.
type ProfileService struct {
	store persist.RecordStore
	// mintMu serializes slug assignment: the read of the
	// stored profile set, the uniqueness decision, and the
	// save are one atomic step (AssignAndSaveProfile), the
	// same atomicity the auth store gives owner assignment.
	mintMu sync.Mutex
	// log is the diag channel the set read reports skipped
	// records on; the app fills it from its own logger (see
	// profiles()). Nil is safe: the read then skips silently,
	// which only test-constructed services accept.
	log *diag.Logger
	// logMu guards the lazy log fill in profiles() and the
	// set read's use of the logger: profiles() runs on
	// concurrent handler goroutines, so the first callers
	// after a process start (or a test reset) can fill the
	// field at the same moment, and an unguarded fill races
	// the read in profiles() itself and in AllProfiles.
	logMu sync.Mutex
}

// The live service is resolved lazily from the first app config
// that asks: persistence is configured exactly when attachPersistence
// would configure it (Surreal URL and user both set). A configured
// but unbuildable client falls back to memory with a loud log, the
// same honesty rule as the other attach paths: profiles then live
// for this process only, never silently "saved".
var (
	profileSvcOnce sync.Once
	profileSvc     *ProfileService
)

func (s *Service) profiles() *ProfileService {
	profileSvcOnce.Do(func() {
		profileSvc = &ProfileService{store: persist.NewMemRecordStore()}
		if s.host.Config().SurrealURL != "" && s.host.Config().SurrealUser != "" {
			client, err := surrealdb.New(s.host.Config().SurrealURL, s.host.Config().SurrealNS, s.host.Config().SurrealDB, s.host.Config().SurrealUser, s.host.Config().SurrealPass, s.host.Log())
			if err != nil {
				if s.host.Log() != nil {
					s.host.Log().Error("profile", "profile_persistence_unavailable", "workbench database configured but the client could not be built; profiles and avatars live in memory only", "error", err.Error())
				}
				return
			}
			profileSvc.store = client
		}
	})
	// The lazy fill stays outside the Once (the Once body
	// resolves the store from the first caller's config, but
	// the logger fill must also land for a service a test
	// reset installed, whose Once is already spent), so it
	// takes the field's own mutex instead: every caller
	// writes the same value, the one app's logger, and the
	// guard keeps concurrent first callers from racing the
	// fill or a set read already using it.
	profileSvc.logMu.Lock()
	if profileSvc.log == nil {
		profileSvc.log = s.host.Log()
	}
	profileSvc.logMu.Unlock()
	return profileSvc
}

// ResetProfileServiceForTest installs a fresh service over store.
// Test-only seam: the live service is a process singleton, so
// tests swap in an isolated backend instead of sharing state.
// NewProfileService builds a profile and avatar service
// over one record store (tests and the lazy singleton use
// it; production resolves through profiles()).
func NewProfileService(store persist.RecordStore, log *diag.Logger) *ProfileService {
	return &ProfileService{store: store, log: log}
}

func ResetProfileServiceForTest(store persist.RecordStore) {
	profileSvcOnce = sync.Once{}
	profileSvc = &ProfileService{store: store}
	profileSvcOnce.Do(func() {})
}

func (s *ProfileService) GetProfile(userID string) (Profile, bool, error) {
	raw, found, err := s.store.Get(context.Background(), TableProfile, userID)
	if err != nil || !found {
		return Profile{}, found, err
	}
	var rec ProfileRecord
	if err := json.Unmarshal(raw, &rec); err != nil {
		return Profile{}, false, err
	}
	return rec.toProfile(), true, nil
}

func (s *ProfileService) SaveProfile(p Profile) error {
	return s.store.Put(context.Background(), TableProfile, p.UserID, profileToRecord(p))
}

// AssignAndSaveProfile gives p the slug uniqueSlug decides
// against the CURRENT stored profile set and saves it, as one
// atomic step under the mint lock (security gate round 3,
// finding 3). Before this, both mint paths computed the slug
// from an AllProfiles snapshot and saved in a separate call,
// so two accounts minting their first profile at the same
// moment (two provisioned accounts under one owner scope,
// both profile-less, both loading /api/me together) could
// read the same snapshot, both take the same slug, and both
// save it, colliding in the people graph, which keys person
// hubs by slug. The returned profile carries the slug
// actually stored. An error means nothing was saved: the
// caller defers the mint rather than save an unchecked slug.
func (s *ProfileService) AssignAndSaveProfile(p Profile, base string) (Profile, error) {
	s.mintMu.Lock()
	defer s.mintMu.Unlock()
	set, err := s.readProfileSet()
	if err != nil {
		return Profile{}, err
	}
	p.Slug = uniqueSlug(base, p.UserID, set.profiles, set.skippedSlugs)
	if err := s.SaveProfile(p); err != nil {
		return Profile{}, err
	}
	return p, nil
}

// profileSet is one read of the stored profile set: the
// profiles that decoded, plus the slugs probed out of the
// records that did not. A skipped record's slug still counts
// as taken in a mint decision (see readProfileSet), so the
// two halves travel together.
type profileSet struct {
	profiles     []Profile
	skippedSlugs []string
}

// AllProfiles returns the readable stored profiles. Callers
// that decide a slug use readProfileSet instead, so the
// skipped records' probed slugs count in their decision.
func (s *ProfileService) AllProfiles() ([]Profile, error) {
	set, err := s.readProfileSet()
	if err != nil {
		return nil, err
	}
	return set.profiles, nil
}

func (s *ProfileService) readProfileSet() (profileSet, error) {
	// The paged read, never plain GetAll: the production
	// client's plain GetAll is capped by the server (at most
	// 100 records come back, per its GetAllPaged comment), so
	// a uniqueness decision made against it silently decides
	// against a truncated set once the profile table passes
	// the cap, and the atomic mint would persist a duplicate
	// slug with no error anywhere (security gate round 4,
	// finding 3). GetAllPaged pages past the cap, so the mint
	// always decides against the full stored set.
	raws, err := s.store.GetAllPaged(context.Background(), TableProfile)
	if err != nil {
		return profileSet{}, err
	}
	// Records decode one by one, and an undecodable record is
	// SKIPPED, never fatal (security gate round 4, finding 5):
	// the whole-set decode this replaces errored if ANY record
	// failed to unmarshal, so one corrupt profile record
	// poisoned every mint and every /api/me synthesis for
	// every profile-less user until the record was repaired,
	// with no self-serve recovery (every door that could save
	// a profile goes through this read). The set is decided
	// against every READABLE stored profile instead. A skipped
	// record is not invisible to a slug decision, though: its
	// slug usually still reads out of the raw record with the
	// same lenient probe the skip report names records by, and
	// a probed slug joins the taken set (security gate round
	// 5, finding 3). Without that, a mint could take the
	// skipped record's slug, and the day the record is
	// repaired the duplicate resurrects in the people graph.
	// Only a record whose slug cannot be probed either is the
	// true cannot-judge case. Every skip is named on the diag
	// channel with the records it could identify.
	out := make([]Profile, 0, len(raws))
	skipped := []string{}
	skippedSlugs := []string{}
	for _, raw := range raws {
		var rec ProfileRecord
		if err := json.Unmarshal(raw, &rec); err != nil {
			skipped = append(skipped, skippedProfileRecordName(raw))
			if slug := skippedProfileRecordSlug(raw); slug != "" {
				skippedSlugs = append(skippedSlugs, slug)
			}
			continue
		}
		out = append(out, rec.toProfile())
	}
	if len(skipped) > 0 {
		s.logMu.Lock()
		lg := s.log
		s.logMu.Unlock()
		if lg != nil {
			lg.Warn("profile", "profile_record_skipped", "stored profile records that did not decode were skipped when reading the profile set; decisions were made against the readable records only", "count", len(skipped), "records", strings.Join(skipped, ", "))
		}
	}
	return profileSet{profiles: out, skippedSlugs: skippedSlugs}, nil
}

// skippedProfileRecordSlug probes the slug out of a profile
// record that did not decode, with the same lenient read
// skippedProfileRecordName names records by: the record as a
// whole is unusable, but a slug field that still reads is a
// claim a mint must respect. An empty result means the slug
// could not be probed either.
func skippedProfileRecordSlug(raw json.RawMessage) string {
	var bySlug struct {
		Slug string `json:"slug"`
	}
	if err := json.Unmarshal(raw, &bySlug); err == nil {
		return bySlug.Slug
	}
	return ""
}

// skippedProfileRecordName names a profile record that did
// not decode, for the skip report: its user_id when that much
// of the record still reads, else its record id, else
// "unknown".
func skippedProfileRecordName(raw json.RawMessage) string {
	var byUser struct {
		UserID string `json:"user_id"`
	}
	if err := json.Unmarshal(raw, &byUser); err == nil && byUser.UserID != "" {
		return byUser.UserID
	}
	var byID struct {
		ID string `json:"id"`
	}
	if err := json.Unmarshal(raw, &byID); err == nil && byID.ID != "" {
		return byID.ID
	}
	return "unknown"
}

// deleteAvatarPart deletes one avatar part record and logs a
// failure at Warn (Lane 6 fix round 1, gate finding 2). The
// shrink cleanup in SaveAvatar used to discard this delete's
// error outright, the same swallowed-delete class item 9
// ended in persist.go. The delete stays non-fatal: a part
// that survives is never read, because LoadAvatar reads
// exactly the meta record's part count. But a failure now
// names the table, the record ID, and the error on the diag
// channel, under the same event name and field shape as the
// persister's deleteRecord, instead of vanishing.
func (s *ProfileService) deleteAvatarPart(ctx context.Context, id string) {
	if err := s.store.Delete(ctx, TableAvatarPart, id); err != nil {
		s.logMu.Lock()
		lg := s.log
		s.logMu.Unlock()
		if lg != nil {
			lg.Warn("profile", "persist_delete_failed", "an avatar part delete failed; the stale part survives but is never read, because the meta record names the live part count", "table", TableAvatarPart, "record_id", id, "error", err.Error())
		}
	}
}

// SaveAvatar stores data split into part records under the body
// limit, then the meta record, then deletes any part records a
// previous, larger avatar left beyond the new part count.
func (s *ProfileService) SaveAvatar(userID, contentType string, data []byte) (int, error) {
	ctx := context.Background()
	encoded := base64.StdEncoding.EncodeToString(data)
	parts := 0
	for offset := 0; offset < len(encoded); offset += AvatarChunkChars {
		end := offset + AvatarChunkChars
		if end > len(encoded) {
			end = len(encoded)
		}
		rec := avatarPartRecord{UserID: userID, Idx: parts, Data: encoded[offset:end]}
		if err := s.store.Put(ctx, TableAvatarPart, AvatarPartID(userID, parts), rec); err != nil {
			return 0, err
		}
		parts++
	}
	old, hadOld, err := s.avatarMeta(userID)
	if err != nil {
		return 0, err
	}
	meta := avatarMetaRecord{UserID: userID, ContentType: contentType, Parts: parts, Bytes: len(data)}
	if err := s.store.Put(ctx, TableAvatarMeta, userID, meta); err != nil {
		return 0, err
	}
	if hadOld {
		for idx := parts; idx < old.Parts; idx++ {
			s.deleteAvatarPart(ctx, AvatarPartID(userID, idx))
		}
	}
	return parts, nil
}

func (s *ProfileService) avatarMeta(userID string) (avatarMetaRecord, bool, error) {
	raw, found, err := s.store.Get(context.Background(), TableAvatarMeta, userID)
	if err != nil || !found {
		return avatarMetaRecord{}, found, err
	}
	var meta avatarMetaRecord
	if err := json.Unmarshal(raw, &meta); err != nil {
		return avatarMetaRecord{}, false, err
	}
	return meta, true, nil
}

var errAvatarIncomplete = errors.New("profile: avatar parts missing")

// LoadAvatar reassembles one avatar from its meta and part
// records. A missing part is errAvatarIncomplete: serving a
// truncated image quietly would be worse than a loud 500.
func (s *ProfileService) LoadAvatar(userID string) (avatarMetaRecord, []byte, bool, error) {
	ctx := context.Background()
	meta, found, err := s.avatarMeta(userID)
	if err != nil || !found {
		return avatarMetaRecord{}, nil, found, err
	}
	var encoded strings.Builder
	for idx := 0; idx < meta.Parts; idx++ {
		raw, ok, err := s.store.Get(ctx, TableAvatarPart, AvatarPartID(userID, idx))
		if err != nil {
			return avatarMetaRecord{}, nil, false, err
		}
		if !ok {
			return avatarMetaRecord{}, nil, false, errAvatarIncomplete
		}
		var part avatarPartRecord
		if err := json.Unmarshal(raw, &part); err != nil {
			return avatarMetaRecord{}, nil, false, err
		}
		encoded.WriteString(part.Data)
	}
	data, err := base64.StdEncoding.DecodeString(encoded.String())
	if err != nil {
		return avatarMetaRecord{}, nil, false, err
	}
	return meta, data, true, nil
}

// uniqueSlug returns base, or base with a numeric suffix (base-2,
// base-3, ...) when another user already holds it. A slug the
// caller themselves hold is returned unchanged. extraTaken
// carries claims that are not readable profiles: the slugs
// probed out of stored records that did not decode, which
// count as held even though their records could not be read
// whole (security gate round 5, finding 3).
func uniqueSlug(base, selfID string, all []Profile, extraTaken []string) string {
	taken := map[string]bool{}
	for _, p := range all {
		if p.UserID != selfID {
			taken[p.Slug] = true
		}
	}
	for _, slug := range extraTaken {
		taken[slug] = true
	}
	if !taken[base] {
		return base
	}
	for n := 2; ; n++ {
		candidate := fmt.Sprintf("%s-%d", base, n)
		if !taken[candidate] {
			return candidate
		}
	}
}

// siteRoleFor maps an email to its site role: privileged emails
// (signup_api.go) own their work with no website limit.
func SiteRoleFor(email string) string {
	if privilegedEmails()[normaliseEmailForProfile(email)] {
		return SiteRoleOwner
	}
	return SiteRoleMember
}

// normaliseEmailForProfile matches the auth store's normalisation
// (lowercase, trimmed) without exporting its private helper.
func normaliseEmailForProfile(email string) string {
	return strings.ToLower(strings.TrimSpace(email))
}

// websiteLimitFor resolves a site role to its website cap: owners
// are unlimited, reported as -1; members get the configured cap.
func websiteLimitFor(siteRole string) int {
	if siteRole == SiteRoleOwner {
		return -1
	}
	return limit.EnvIntOr("CRITIC_MEMBER_WEBSITE_LIMIT", DefaultMemberWebsiteLimit)
}

// websiteUsageFn is the websites lane seam: when that lane lands
// it registers its per-user usage counter here, and /api/me
// reports the real number. Until then websites_used reports 0.
var websiteUsageFn func(userID string) (int, bool)

// SetWebsiteUsage registers the websites lane's usage counter.
func SetWebsiteUsage(fn func(userID string) (int, bool)) { websiteUsageFn = fn }

func websitesUsed(userID string) int {
	if websiteUsageFn != nil {
		if n, ok := websiteUsageFn(userID); ok {
			return n
		}
	}
	return 0
}

// slugBaseFor computes the slug base a minted profile starts
// from for one account. The base is the account's owner scope:
// the auth store uniquified it atomically, so minting from it
// keeps the slug namespace and the owner namespace from
// diverging when an earlier profile save was lost (security
// gate round 2, finding 4), and the reserved-name treatment
// is already inside the owner itself (memberOwnerFor prefixed
// it at signup; the provisioned david and chris accounts hold
// the reserved owners and so keep their real slugs).
//
// One exception, for a RESERVED scope: CreateUserProvisioned
// lets an operator seat a second account under one scope (a
// second agent account under one owner is an operator
// decision), but that account is not the scope's identity and
// must never mint the scope's slug, bare or suffixed
// (security gate round 3, finding 5). The scope's own account
// is named by the primary test: its address is the one
// forcedSlug pins to this scope. A shared-scope account that
// fails the primary test falls through to the email
// derivation, so its slug comes from its own address, never
// from the shared owner.
//
// The email derivation is also the fallback for an account
// record with no owner scope stamped. Its reserved-name rule
// is the same primary test: a derived slug naming a reserved
// scope is prefixed member- unless the account's own address
// is the one pinned to that scope.
func slugBaseFor(user auth.User) string {
	if owner := string(user.Owner); owner != "" {
		if !auth.ReservedOwner(user.Owner) || forcedSlug(user.Email) == owner {
			return owner
		}
	}
	base := forcedSlug(user.Email)
	if base == "" {
		base = slugify(emailLocalPart(user.Email))
	}
	if auth.ReservedOwner(auth.Owner(base)) && forcedSlug(user.Email) != base {
		base = "member-" + base
	}
	return base
}

// synthesizeProfile computes the default profile for a user who
// has none yet, without saving it: slug from the account's owner
// scope, display name from the local part, the deterministic
// palette color, and the site role for the address.
func (s *Service) synthesizeProfile(user auth.User) (Profile, error) {
	svc := s.profiles()
	// The slug base comes from slugBaseFor: the account's
	// owner scope, with the shared-reserved-scope exception
	// and the email fallback for unstamped records. A profile
	// slug already stored is never reminted: ensureProfile
	// only calls this for a user with no profile.
	base := slugBaseFor(user)
	set, err := svc.readProfileSet()
	if err != nil {
		return Profile{}, err
	}
	name := emailLocalPart(user.Email)
	if name == "" {
		name = base
	}
	p := Profile{
		UserID:   user.ID,
		Slug:     uniqueSlug(base, user.ID, set.profiles, set.skippedSlugs),
		Name:     name,
		Color:    colorForEmail(user.Email),
		SiteRole: SiteRoleFor(user.Email),
	}
	if _, found, merr := svc.avatarMeta(user.ID); merr == nil && found {
		p.HasPhoto = true
	}
	return p, nil
}

// ensureProfile returns the user's Profile, synthesising and
// saving a default when none exists yet (bootstrap accounts and
// admin-provisioned accounts predate profiles). A mint failure
// is RETURNED, never papered over with the synthesized
// profile: that profile's slug was decided from an unlocked
// snapshot, and a caller that saves the returned record
// (handlePatchMe did exactly that) persists the unchecked slug
// the atomic mint exists to prevent (security gate round 4,
// finding 4). The deferral contract of AssignAndSaveProfile
// therefore holds for every caller: an error means nothing
// was saved and no handler may save anything on the strength
// of this call.
func (s *Service) ensureProfile(user auth.User) (Profile, error) {
	svc := s.profiles()
	if p, found, err := svc.GetProfile(user.ID); err != nil {
		return Profile{}, err
	} else if found {
		return p, nil
	}
	p, err := s.synthesizeProfile(user)
	if err != nil {
		return Profile{}, err
	}
	// The save goes through the atomic mint: the synthesized
	// slug was decided from a snapshot another first mint
	// could be acting on at the same moment, so the stored set
	// is re-read and the slug re-decided under the mint lock
	// before the record is written (AssignAndSaveProfile).
	saved, serr := svc.AssignAndSaveProfile(p, slugBaseFor(user))
	if serr != nil {
		if s.host.Log() != nil {
			s.host.Log().Error("profile", "profile_save_failed", "default profile could not be saved", "user_id", user.ID, "error", serr.Error())
		}
		return Profile{}, serr
	}
	return saved, nil
}

// profileForRead returns the user's profile for read-only
// payloads: the stored record when one exists, otherwise the
// synthesized default, computed in memory and NOT saved. A read
// must never mint a record: profiles are people in the Cortex
// graph, and a dashboard fetch that ensured profiles put phantom
// people into the graph for accounts that had never saved one
// (caught by the graph tests, 2026-11-04). Write paths keep using
// ensureProfile, which persists the default on first edit.
func (s *Service) profileForRead(user auth.User) (Profile, error) {
	svc := s.profiles()
	if p, found, err := svc.GetProfile(user.ID); err != nil {
		return Profile{}, err
	} else if found {
		return p, nil
	}
	return s.synthesizeProfile(user)
}

// mePayload is the GET /api/me response shape, shared by the GET
// and PATCH handlers.
func (s *Service) mePayload(user auth.User, p Profile) map[string]any {
	return map[string]any{
		"id":            user.ID,
		"email":         user.Email,
		"name":          p.Name,
		"slug":          p.Slug,
		"color":         p.Color,
		"has_photo":     p.HasPhoto,
		"role":          p.SiteRole,
		"website_limit": s.UserWebsiteLimit(user),
		"websites_used": websitesUsed(user.ID),
	}
}

func (s *Service) HandleGetMe(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	p, err := s.ensureProfile(user)
	if err != nil {
		// The mint failed and nothing was saved (ensureProfile
		// logged the failure). A WRITE caller must stop there,
		// as handlePatchMe does: persisting anything on the
		// strength of a failed mint is how an unchecked slug
		// gets stored. But this handler persists nothing: it
		// only renders the Profile, so it falls back to the
		// read-only synthesis and serves the same defaults base
		// served here, unstored, instead of failing the read
		// for a transient store write (security gate round 5,
		// finding 2). When the failure is in the read itself,
		// the fallback fails the same way and the 500 stands.
		p, err = s.ProfileForRead(user)
		if err != nil {
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "profile failed")
			return
		}
	}
	webapi.WriteJSON(w, http.StatusOK, s.MePayload(user, p))
}

var colorPattern = regexp.MustCompile(`^#[0-9A-Fa-f]{6}$`)

func (s *Service) HandlePatchMe(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	var body struct {
		Name  *string `json:"name"`
		Color *string `json:"color"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	p, err := s.ensureProfile(user)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "profile failed")
		return
	}
	if body.Name != nil {
		name := strings.TrimSpace(*body.Name)
		if name == "" {
			webapi.WriteAPIError(w, http.StatusBadRequest, "", "name must not be empty")
			return
		}
		p.Name = name
	}
	if body.Color != nil {
		if !colorPattern.MatchString(*body.Color) {
			webapi.WriteAPIError(w, http.StatusBadRequest, "", "color must be a hex color like #29D3EE")
			return
		}
		p.Color = strings.ToUpper(*body.Color)
	}
	if err := s.profiles().SaveProfile(p); err != nil {
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "profile save failed")
		return
	}
	if s.host.Log() != nil {
		s.host.Log().Verdict("profile", "profile_updated", "profile updated", "user_id", user.ID)
	}
	webapi.WriteJSON(w, http.StatusOK, s.MePayload(user, p))
}

// handleUploadAvatar accepts one image under the multipart field
// "avatar", validates it by its actual bytes (never the claimed
// header), stores it split under the database body limit, and
// marks the profile as having a photo.
func (s *Service) HandleUploadAvatar(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	r.Body = http.MaxBytesReader(w, r.Body, maxAvatarBytes+(64<<10))
	if err := r.ParseMultipartForm(1 << 20); err != nil {
		webapi.WriteAPIError(w, http.StatusRequestEntityTooLarge, "", "upload too large or malformed; avatars are capped at 512 KiB")
		return
	}
	file, _, err := r.FormFile("avatar")
	if err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "multipart field avatar is required")
		return
	}
	defer file.Close()
	data, err := io.ReadAll(io.LimitReader(file, maxAvatarBytes+1))
	if err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "could not read the upload")
		return
	}
	if len(data) > maxAvatarBytes {
		webapi.WriteAPIError(w, http.StatusRequestEntityTooLarge, "", "avatar is larger than 512 KiB")
		return
	}
	contentType := http.DetectContentType(data)
	if contentType != "image/png" && contentType != "image/jpeg" {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "avatar must be a PNG or JPEG image")
		return
	}
	parts, err := s.profiles().SaveAvatar(user.ID, contentType, data)
	if err != nil {
		if s.host.Log() != nil {
			s.host.Log().Error("profile", "avatar_save_failed", "avatar could not be stored", "user_id", user.ID, "error", err.Error())
		}
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "avatar save failed")
		return
	}
	p, err := s.ensureProfile(user)
	if err == nil && !p.HasPhoto {
		p.HasPhoto = true
		_ = s.profiles().SaveProfile(p)
	}
	s.LogActivity(user.ID, ActivityAvatarSet, fmt.Sprintf("%s, %d bytes", contentType, len(data)))
	if s.host.Log() != nil {
		s.host.Log().Verdict("profile", "avatar_updated", "avatar stored", "user_id", user.ID, "bytes", len(data), "parts", parts)
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"ok": true, "bytes": len(data), "parts": parts, "content_type": contentType,
	})
}

// serveAvatar writes one user's reassembled avatar, or 404 when
// they have none.
func (s *Service) serveAvatar(w http.ResponseWriter, userID string) {
	meta, data, found, err := s.profiles().LoadAvatar(userID)
	if err != nil {
		if s.host.Log() != nil {
			s.host.Log().Error("profile", "avatar_load_failed", "avatar could not be reassembled", "user_id", userID, "error", err.Error())
		}
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "avatar failed to load")
		return
	}
	if !found {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "no avatar")
		return
	}
	w.Header().Set("Content-Type", meta.ContentType)
	w.Header().Set("Content-Length", fmt.Sprintf("%d", len(data)))
	w.Header().Set("Cache-Control", "private, max-age=300")
	_, _ = w.Write(data)
}

func (s *Service) HandleGetMyAvatar(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	s.serveAvatar(w, user.ID)
}

// handleGetPersonAvatar serves a contributor's photo for the
// people graph: the path id is a user ID, or a profile slug when
// no user ID matches. The route requires a signed-in caller like
// every other people surface (security fix, 2026-12-04): photos
// were world-readable by URL alone before, which handed any
// unauthenticated visitor the contributor directory's faces.
// Initials are the fallback when a contributor has no photo
// (this route 404s and the client draws initials).
func (s *Service) HandleGetPersonAvatar(w http.ResponseWriter, r *http.Request) {
	if _, err := s.host.AuthenticateUser(r); err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	id := r.PathValue("id")
	userID := id
	if _, found, err := s.profiles().avatarMeta(id); err != nil || !found {
		all, err := s.profiles().AllProfiles()
		if err != nil {
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "avatar lookup failed")
			return
		}
		userID = ""
		for _, p := range all {
			if p.Slug == id {
				userID = p.UserID
				break
			}
		}
		if userID == "" {
			webapi.WriteAPIError(w, http.StatusNotFound, "", "no avatar")
			return
		}
	}
	s.serveAvatar(w, userID)
}

// emailLocalPart returns the part of an email before the at sign,
// or the whole string when there is none.
func emailLocalPart(email string) string {
	if at := strings.LastIndex(email, "@"); at > 0 {
		return email[:at]
	}
	return email
}
