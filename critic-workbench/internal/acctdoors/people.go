package acctdoors

// people_api.go serves GET /api/people: the contributor directory
// behind the multi-person brain map (David, 2026-10-30: the map is
// not hardcoded to two people; every contributor gets a profile
// hub, a photo if they put one up, initials if they do not).
//
// The directory answers one question for the client: who are the
// people on this workbench, and how should each person's hub be
// drawn? It returns {people:[{id, name, owner, color, has_photo,
// initials}]}. The owner field rides along beyond the minimum
// shape so the client can join a person to their person node in
// the graph, whose identity is the owner string.
//
// Sources of truth, in order:
//   - Accounts: the auth user store, read through its persisted
//     form (table ccw_user, the same persist.UserRecord DTO persist.go
//     hydrates from). auth.Store deliberately exposes no list
//     method, and accounts are written through to the database on
//     every change, so the table is the complete registry whenever
//     persistence is configured, which production always is.
//   - Profiles: the profile lane's service (profile_api.go,
//     s.profiles().AllProfiles() over table ccw_profile). There is
//     no profileOf(userID) helper; AllProfiles is the read the
//     profile lane built for exactly this. The profile also
//     carries the person's graph identity: because auth.Owner
//     knows only david and chris, a contributor's people-graph
//     slug lives on their Profile, and the directory's owner field
//     is that slug when a profile provides one, falling back to
//     the account's owner string.
//
// Fallbacks are honest, never invented: a user with no profile
// record gets their name from their email local part, a color from
// the candy palette by a stable hash of their user id, and
// has_photo false (initials hub, which is the designed default).
// With no workbench database configured at all (unit tests, local
// runs), the directory lists the caller alone rather than failing:
// the caller is the one account this process can prove exists.

import (
	"context"
	"errors"
	"fmt"
	"hash/fnv"
	"net/http"
	"sort"
	"strings"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/persist"
	"criticworkbench/internal/surrealdb"
	"criticworkbench/internal/webapi"
)

// errPeopleNoStore marks "no workbench database is configured", a
// normal state for tests and local runs, distinct from a read
// failure against a configured database.
var errPeopleNoStore = errors.New("people: no workbench database configured")

// PersonEntry is one contributor in the directory wire shape.
type PersonEntry struct {
	ID       string `json:"id"`
	Name     string `json:"name"`
	Owner    string `json:"owner"`
	Color    string `json:"color"`
	HasPhoto bool   `json:"has_photo"`
	Initials string `json:"initials"`
}

// (The profile record DTO itself lives in profile_api.go as
// profileRecord; this file works with its in-memory profile form.)

// peopleUserSource is the account-registry read seam, a package
// variable in the buildGatePromoter pattern so tests substitute a
// fake registry without a database.
var PeopleUserSource = func(s *Service) ([]auth.User, error) {
	client, err := s.directoryClient()
	if err != nil {
		return nil, err
	}
	raws, err := client.GetAll(context.Background(), persist.TableUser)
	if err != nil {
		return nil, fmt.Errorf("people: read user registry: %w", err)
	}
	recs, err := persist.Decode[persist.UserRecord](raws)
	if err != nil {
		return nil, fmt.Errorf("people: decode user registry: %w", err)
	}
	users := make([]auth.User, 0, len(recs))
	for _, rec := range recs {
		users = append(users, rec.ToUser())
	}
	return users, nil
}

// peopleProfileSource is the profile read seam, keyed by user id,
// in the buildGatePromoter pattern so tests can substitute fakes.
// A profile read failure is not fatal to the directory (profiles
// decorate accounts, they do not create them), so buildPeople
// treats its error as "no profiles" and logs it.
var PeopleProfileSource = func(s *Service) (map[string]Profile, error) {
	profs, err := s.profiles().AllProfiles()
	if err != nil {
		return nil, fmt.Errorf("people: read profiles: %w", err)
	}
	out := make(map[string]Profile, len(profs))
	for _, p := range profs {
		if p.UserID != "" {
			out[p.UserID] = p
		}
	}
	return out, nil
}

// directoryClient builds the workbench database client from
// config, the gate runner's pattern (surrealdb.New does not dial,
// so a client per read is cheap and keeps no stale state). It
// returns errPeopleNoStore when no database is configured.
func (s *Service) directoryClient() (persist.RecordStore, error) {
	if strings.TrimSpace(s.host.Config().SurrealURL) == "" || strings.TrimSpace(s.host.Config().SurrealUser) == "" {
		return nil, errPeopleNoStore
	}
	return surrealdb.New(s.host.Config().SurrealURL, s.host.Config().SurrealNS, s.host.Config().SurrealDB, s.host.Config().SurrealUser, s.host.Config().SurrealPass, s.host.Log())
}

// buildPeople assembles the directory for a request. The caller
// is always present in the result, even if the registry read
// somehow missed the account, because the caller demonstrably
// exists (they just authenticated). A registry read failure
// against a configured database is returned as an error; the
// no-database state falls back to the caller alone.
func (s *Service) BuildPeople(caller auth.User) ([]PersonEntry, error) {
	users, err := PeopleUserSource(s)
	switch {
	case errors.Is(err, errPeopleNoStore):
		users = nil
	case err != nil:
		return nil, err
	}
	found := false
	for _, u := range users {
		if u.ID == caller.ID {
			found = true
			break
		}
	}
	if !found {
		users = append(users, caller)
	}
	profiles, perr := PeopleProfileSource(s)
	if perr != nil {
		s.host.Log().Warn("api", "people_profiles_unavailable", "profile records could not be read; the directory falls back to account data alone", "error", perr.Error())
		profiles = map[string]Profile{}
	}
	people := make([]PersonEntry, 0, len(users))
	for _, u := range users {
		people = append(people, personEntryFor(u, profiles[u.ID]))
	}
	sort.Slice(people, func(i, j int) bool {
		if people[i].Name != people[j].Name {
			return people[i].Name < people[j].Name
		}
		return people[i].ID < people[j].ID
	})
	return people, nil
}

// personEntryFor builds one directory entry from an account and
// its (possibly zero) profile. The entry's owner is the person's
// graph identity: the profile slug when one exists (that is where
// generalised contributor identity lives), else the account's
// owner string.
func personEntryFor(u auth.User, prof Profile) PersonEntry {
	name := strings.TrimSpace(prof.Name)
	if name == "" {
		name = nameFromEmail(u.Email)
	}
	owner := strings.TrimSpace(prof.Slug)
	if owner == "" {
		owner = string(u.Owner)
	}
	if name == "" {
		name = owner
	}
	color := strings.TrimSpace(prof.Color)
	if color == "" {
		color = PersonColor(u.ID)
	}
	return PersonEntry{
		ID:       u.ID,
		Name:     name,
		Owner:    owner,
		Color:    color,
		HasPhoto: prof.HasPhoto,
		Initials: PersonInitials(name),
	}
}

// nameFromEmail derives a display name from an email local part:
// david.patton becomes "david patton". It is a fallback for
// accounts with no profile name, never a claim about a person's
// real name.
func nameFromEmail(email string) string {
	local, _, _ := strings.Cut(strings.TrimSpace(email), "@")
	local = strings.NewReplacer(".", " ", "_", " ", "-", " ").Replace(local)
	return strings.TrimSpace(local)
}

// personColor picks a color from CandyPalette (declared in
// signup_api.go, which assigns the same palette at signup) for a
// user id by stable FNV-1a hash, so the fallback assignment is
// deterministic across loads and processes.
func PersonColor(userID string) string {
	h := fnv.New32a()
	_, _ = h.Write([]byte(userID))
	return CandyPalette[int(h.Sum32())%len(CandyPalette)]
}

// personInitials computes hub initials from a display name: the
// first letters of the first and last word, uppercased. A
// single-word name yields its first letter (the sample contributor
// Sam renders S, per David's concept 51 layout).
func PersonInitials(name string) string {
	words := strings.Fields(strings.TrimSpace(name))
	if len(words) == 0 {
		return "?"
	}
	first := []rune(words[0])
	if len(words) == 1 {
		return strings.ToUpper(string(first[:1]))
	}
	last := []rune(words[len(words)-1])
	return strings.ToUpper(string(first[:1]) + string(last[:1]))
}

// handlePeople serves GET /api/people. Auth first, like every
// workbench route; the directory lists accounts, so it is never
// public.
func (s *Service) HandlePeople(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		s.host.Log().Refuse("api", "people_auth_refused", "people directory refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	people, err := s.BuildPeople(user)
	if err != nil {
		s.host.Log().Refuse("api", "people_failed", "people directory failed", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusBadGateway, "", "people directory failed")
		return
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"people": people})
}
