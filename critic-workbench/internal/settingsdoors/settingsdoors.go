package settingsdoors

// settingsdoors is the settings doors module (modularity
// lane, Lane 8, Critic 8): the MiMo key and GitHub token
// settings doors, the mail settings doors and probe, and
// the per-user provider profile doors, split out of the
// flat workbench package behind the Host interface below.
// The module owns the server secrets store (attached at
// boot by Attach); the key readers are package functions
// because the store is one server-wide position, the same
// shape the judge route switch uses.

import (
	"context"
	"net/http"
	"sync"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/mailer"
	"criticworkbench/internal/provider"
	"criticworkbench/internal/secrets"
)

// Host is the narrow slice of the workbench the settings
// doors need: request authentication, the admin gate, the
// diagnostic logger, activity logging, the sign-in code
// mailer pair, the boot mailer kind, and the provider
// profile plumbing that stays with the run core.
type Host interface {
	AuthenticateUser(r *http.Request) (auth.User, error)
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	Log() *diag.Logger
	Config() config.Config
	LogActivity(userID, kind, detail string)
	CodeMailer() mailer.Mailer
	IssueAndSendCode(ctx context.Context, email, purpose string) bool
	MailKind() string
	LoadProviderProfile(ctx context.Context, userID string) (provider.Profile, bool)
	SaveProviderProfile(ctx context.Context, user auth.User, p provider.Profile) error
	ProviderKeySet(ctx context.Context, userID string) bool
	CheckProviderEndpoint(ctx context.Context, user auth.User, p provider.Profile) (string, bool)
	ProviderEndpointMessage() string
	ProviderProfilesConfigured() bool
}

// Service is the settings doors module. It owns the mail
// probe state the mail doors report.
type Service struct {
	host       Host
	probeMu    sync.Mutex
	probeState string
}

// New builds the settings doors over their host.
func New(host Host) *Service {
	return &Service{host: host}
}

// Store returns the attached secrets store, or nil when
// persistence is not configured.
func Store() *secrets.Store {
	return store
}

// SetStore swaps the secrets store (the settings test seam).
func SetStore(st *secrets.Store) {
	store = st
}
