package acctdoors

// acctdoors is the account doors module (modularity lane,
// Lane 8, Critic 8): setup, code and link sign-in, signup,
// admin account doors, the people directory, profiles and
// avatars, the per-user activity log, and the website
// registry, split out of the flat workbench package behind
// the Host interface below. The module owns the user data
// store (activity and websites) and the lazily built profile
// service, the same owned state the flat package carried as
// package variables, now behind the module's own doors.

import (
	"context"
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/grants"
	"criticworkbench/internal/limit"
	"criticworkbench/internal/mailer"
)

// Host is the narrow slice of the workbench the account
// doors need: the server config, the diagnostic logger, the
// auth store, the code mailer, the grant checker, and the
// two request gates the doors share with the other modules.
type Host interface {
	Config() config.Config
	Log() *diag.Logger
	LogFor(r *http.Request) *diag.Logger
	Auth() *auth.Store
	Mailer() mailer.Mailer
	Grants() grants.Checker
	LoginLimiter() *limit.Limiter
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	AuthenticateUser(r *http.Request) (auth.User, error)
}

// Service is the account doors module.
type Service struct {
	host Host
}

// New builds the account doors over their host.
func New(host Host) *Service {
	return &Service{host: host}
}

// Exported cross-module surface: the helpers the dashboard,
// upload, and queue doors read through their hosts.

// LogActivity records one entry in a user's activity log.
func (s *Service) LogActivity(userID, kind, detail string) { s.logActivity(userID, kind, detail) }

// ActivityFor returns a user's activity entries newest
// first, capped at limit.
func (s *Service) ActivityFor(userID string, limit int) []ActivityEntry {
	return UserData.ActivityFor(userID, limit)
}

// WebsitesFor returns a user's registered websites.
func (s *Service) WebsitesFor(userID string) []WebsiteEntry { return s.websitesFor(userID) }

// UserWebsiteLimit is the website cap for a user's role.
func (s *Service) UserWebsiteLimit(u auth.User) int { return s.userWebsiteLimit(u) }

// CheckWebsiteLimit resolves a source URL to its domain and
// reports whether registering it would break the user's cap.
func (s *Service) CheckWebsiteLimit(u auth.User, rawSource string) (string, bool) {
	return s.checkWebsiteLimit(u, rawSource)
}

// TrackWebsiteUse registers a source's domain and counts
// the use against it.
func (s *Service) TrackWebsiteUse(u auth.User, rawSource string, isUpload bool) {
	s.trackWebsiteUse(u, rawSource, isUpload)
}

// ProfileForRead resolves the profile a read door serves.
func (s *Service) ProfileForRead(user auth.User) (Profile, error) { return s.profileForRead(user) }

// MePayload builds the /api/me response body for a user and
// profile.
func (s *Service) MePayload(user auth.User, p Profile) map[string]any { return s.mePayload(user, p) }

// Profiles returns the profile and avatar service.
func (s *Service) Profiles() *ProfileService { return s.profiles() }

// CodeMailer returns the configured code mailer, building
// the log fallback when the app was wired without one.
func (s *Service) CodeMailer() mailer.Mailer { return s.codeMailer() }

// PersonEntryFor builds one directory entry from an account
// and its (possibly zero) profile.
func PersonEntryFor(u auth.User, prof Profile) PersonEntry { return personEntryFor(u, prof) }

// IssueAndSendCode mints a sign-in code for an email under a
// purpose and hands it to the mailer (the mail settings
// self-test rides it too).
func (s *Service) IssueAndSendCode(ctx context.Context, email, purpose string) bool {
	return s.issueAndSendCode(ctx, email, purpose)
}

// EnsureProfile resolves a user's profile, synthesizing the
// default when none is saved (the profile tests and the
// synthesis pins ride it).
func (s *Service) EnsureProfile(user auth.User) (Profile, error) { return s.ensureProfile(user) }
