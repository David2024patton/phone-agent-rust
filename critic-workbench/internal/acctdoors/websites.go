package acctdoors

// Website registry and plan limit (demo wave 2026-10-30): every
// website a user works on is tracked per account, and member
// accounts may work on at most the configured member cap of
// distinct websites (DefaultMemberWebsiteLimit in profile_api.go,
// default 3). David's rule: anyone besides the owners is capped,
// and the dashboard shows the full tracked history
// (dashboard_api.go serves this registry).
//
// A "website" is a domain: the host of an http or https source
// URL, lowercased, with the port and one leading "www." removed.
// Subdomains other than www are distinct websites (app.example.com
// is not example.com). Sources that are not URLs at all (uploaded
// files, pasted text, repo text) carry no website and never touch
// the registry.
//
// Enforcement lives at the creation call sites (handleCreateRun,
// handleCreateUpload): when a submitted URL's domain would be NEW
// for a capped user already at the limit, creation is refused
// before anything exists, with a 403 and a plain message, and
// nothing is written to the registry or the activity log.

import (
	"net/url"
	"sort"
	"strings"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/persist"
)

// WebsiteLimitMessage is the exact plain refusal served when a
// capped user submits a new website past their limit.
const WebsiteLimitMessage = "Website limit reached: your plan covers 3 websites."

// userWebsiteLimit resolves an account's effective website cap
// through the profile lane's site role (profile_api.go):
// privileged emails are owners, everyone else is a member at the
// configured member cap (DefaultMemberWebsiteLimit, env
// CRITIC_MEMBER_WEBSITE_LIMIT). Auth admins are never capped.
// The dashboard and this lane report unlimited as 0, so the
// profile lane's -1 is translated here.
func (s *Service) userWebsiteLimit(u auth.User) int {
	if u.Role == auth.RoleAdmin {
		return 0
	}
	if limit := websiteLimitFor(SiteRoleFor(u.Email)); limit < 0 {
		return 0
	} else {
		return limit
	}
}

// WebsiteEntry is one tracked website for one user: when the user
// first and last worked on it, and how many runs and uploads it
// has seen.
type WebsiteEntry struct {
	UserID    string
	Domain    string
	FirstSeen time.Time
	LastSeen  time.Time
	Runs      int
	Uploads   int
}

// persist.WebsiteRecord is the stored shape of one registry row in
// ccw_website (DTO discipline from persist.go: explicit tags,
// shadow id). One small record per (user, domain); far under the
// 16,384 byte SurrealDB REST body limit, so no splitting is
// needed.
func websiteToRecord(w WebsiteEntry) persist.WebsiteRecord {
	return persist.WebsiteRecord{
		UserID: w.UserID, Domain: w.Domain, FirstSeen: w.FirstSeen,
		LastSeen: w.LastSeen, Runs: w.Runs, Uploads: w.Uploads,
	}
}

func websiteEntryFromRecord(r persist.WebsiteRecord) WebsiteEntry {
	return WebsiteEntry{
		UserID: r.UserID, Domain: r.Domain, FirstSeen: r.FirstSeen,
		LastSeen: r.LastSeen, Runs: r.Runs, Uploads: r.Uploads,
	}
}

// extractDomain returns the website domain carried by a source
// string, or "" when the source is not an http or https URL (and
// not a bare domain, which repo sources sometimes arrive as). It
// never guesses: free text that merely mentions a domain is not a
// website.
func extractDomain(raw string) string {
	raw = strings.TrimSpace(raw)
	if raw == "" || len(raw) > 2048 || strings.ContainsAny(raw, " \t\r\n") {
		return ""
	}
	if strings.Contains(raw, "://") {
		return domainFromURL(raw)
	}
	// Bare host form (example.com or example.com/some/path): only
	// a conservative host shape counts, so git remotes, file
	// paths, and prose never register as websites.
	host := raw
	if i := strings.IndexByte(host, '/'); i >= 0 {
		host = host[:i]
	}
	if strings.ContainsAny(host, "@:") && !strings.Contains(host, "]:") {
		// An @ means userinfo or a git remote; a bare colon means
		// a scheme or a path separator. A port colon is the one
		// exception, handled by domainFromURL below via the
		// prepended scheme.
		if !bareHostWithPort(host) {
			return ""
		}
	}
	if !strings.Contains(host, ".") {
		return ""
	}
	return domainFromURL("https://" + raw)
}

// bareHostWithPort reports whether host is of the form name.tld:port.
func bareHostWithPort(host string) bool {
	i := strings.LastIndexByte(host, ':')
	if i <= 0 || i == len(host)-1 {
		return false
	}
	for _, c := range host[i+1:] {
		if c < '0' || c > '9' {
			return false
		}
	}
	return strings.Contains(host[:i], ".")
}

// domainFromURL parses one absolute URL and normalizes its host
// into a website domain: http and https only, host lowercased,
// port removed, one leading "www." removed, one trailing dot
// removed.
func domainFromURL(raw string) string {
	u, err := url.Parse(raw)
	if err != nil {
		return ""
	}
	if u.Scheme != "http" && u.Scheme != "https" {
		return ""
	}
	host := strings.ToLower(u.Hostname())
	host = strings.TrimSuffix(host, ".")
	host = strings.TrimPrefix(host, "www.")
	if host == "" {
		return ""
	}
	return host
}

// countWebsites reports how many distinct websites a user
// tracks. It backs the profile lane's usage seam (SetWebsiteUsage)
// as well as the app helper below.
func (s *userDataStore) CountWebsites(userID string) int {
	s.mu.Lock()
	defer s.mu.Unlock()
	return len(s.websites[userID])
}

// websiteCount reports how many distinct websites a user tracks.
func (s *Service) websiteCount(userID string) int {
	return UserData.CountWebsites(userID)
}

// init registers this lane's per-user website usage counter with
// the profile lane's seam, so /api/me reports the real
// websites_used number instead of the placeholder 0.
func init() {
	SetWebsiteUsage(func(userID string) (int, bool) {
		return UserData.CountWebsites(userID), true
	})
}

// websiteKnown reports whether a domain is already tracked for
// the user (a repeat website never counts against the cap).
func (s *Service) websiteKnown(userID, domain string) bool {
	if domain == "" {
		return false
	}
	UserData.mu.Lock()
	defer UserData.mu.Unlock()
	_, ok := UserData.websites[userID][domain]
	return ok
}

// websitesFor returns a copy of the user's registry, most recently
// seen first, domain order breaking ties, for the dashboard.
func (s *Service) websitesFor(userID string) []WebsiteEntry {
	UserData.mu.Lock()
	defer UserData.mu.Unlock()
	byDomain := UserData.websites[userID]
	out := make([]WebsiteEntry, 0, len(byDomain))
	for _, w := range byDomain {
		out = append(out, *w)
	}
	sort.Slice(out, func(i, j int) bool {
		if !out[i].LastSeen.Equal(out[j].LastSeen) {
			return out[i].LastSeen.After(out[j].LastSeen)
		}
		return out[i].Domain < out[j].Domain
	})
	return out
}

// registerWebsite records that a user worked on the website a
// source URL belongs to. A source with no URL domain (files,
// pasted text) is a no-op returning an empty domain. A domain the
// user already tracks only refreshes its last-seen stamp and
// reports isNew false; a first sighting creates the row and
// reports isNew true. The error return is the database
// write-through result; callers at the creation sites ignore it
// (it is already reported on the diag channel inside), because a
// registry write failure must never fail the user's run or
// upload.
func (s *Service) registerWebsite(userID, rawURL string) (domain string, isNew bool, err error) {
	domain = extractDomain(rawURL)
	if domain == "" {
		return "", false, nil
	}
	now := time.Now().UTC()
	UserData.mu.Lock()
	byDomain, ok := UserData.websites[userID]
	if !ok {
		byDomain = make(map[string]*WebsiteEntry)
		UserData.websites[userID] = byDomain
	}
	w, known := byDomain[domain]
	if !known {
		w = &WebsiteEntry{UserID: userID, Domain: domain, FirstSeen: now}
		byDomain[domain] = w
		isNew = true
	}
	w.LastSeen = now
	snapshot := *w
	UserData.mu.Unlock()
	if p := UserData.PersisterRef(); p != nil {
		if perr := p.SaveWebsite(websiteToRecord(snapshot)); perr != nil {
			if s.host.Log() != nil {
				s.host.Log().Warn("websites", "website_persist_failed", "website registry row kept in memory only; the database write failed",
					"user_id", userID, "domain", domain, "error", perr.Error())
			}
			return domain, isNew, perr
		}
	}
	return domain, isNew, nil
}

// bumpWebsiteCount credits one use of a tracked website: a run
// when isUpload is false, an upload when it is true. It is a no-op
// for an untracked domain (registerWebsite runs first at the call
// sites).
func (s *Service) bumpWebsiteCount(userID, domain string, isUpload bool) {
	if domain == "" {
		return
	}
	UserData.mu.Lock()
	w, ok := UserData.websites[userID][domain]
	if !ok {
		UserData.mu.Unlock()
		return
	}
	if isUpload {
		w.Uploads++
	} else {
		w.Runs++
	}
	w.LastSeen = time.Now().UTC()
	snapshot := *w
	UserData.mu.Unlock()
	if p := UserData.PersisterRef(); p != nil {
		if err := p.SaveWebsite(websiteToRecord(snapshot)); err != nil && s.host.Log() != nil {
			s.host.Log().Warn("websites", "website_persist_failed", "website registry counter kept in memory only; the database write failed",
				"user_id", userID, "domain", domain, "error", err.Error())
		}
	}
}

// checkWebsiteLimit reports whether creating with this source
// would break the user's website cap: true only when the source
// carries a domain that is NEW for the user, the user has a cap,
// and the user is already at it. Repeat websites, URL-less
// sources, and unlimited accounts always pass.
func (s *Service) checkWebsiteLimit(u auth.User, rawSource string) (domain string, refused bool) {
	limit := s.UserWebsiteLimit(u)
	if limit == 0 {
		return "", false
	}
	domain = extractDomain(rawSource)
	if domain == "" || s.websiteKnown(u.ID, domain) {
		return domain, false
	}
	return domain, s.websiteCount(u.ID) >= limit
}

// trackWebsiteUse is the post-creation bookkeeping shared by the
// run and upload call sites: register the website (if the source
// carried one), bump the run or upload counter, and log
// website_added on a first sighting.
func (s *Service) trackWebsiteUse(u auth.User, rawSource string, isUpload bool) {
	domain, isNew, _ := s.registerWebsite(u.ID, rawSource)
	if domain == "" {
		return
	}
	s.bumpWebsiteCount(u.ID, domain, isUpload)
	if isNew {
		s.LogActivity(u.ID, ActivityWebsiteAdded, domain)
	}
}

// Website returns one registry entry by user and domain,
// or nil when the user tracks no such domain (a read the
// account module's restart tests pin through).
func (s *userDataStore) Website(userID, domain string) *WebsiteEntry {
	s.mu.Lock()
	defer s.mu.Unlock()
	byDomain, ok := s.websites[userID]
	if !ok {
		return nil
	}
	return byDomain[domain]
}
