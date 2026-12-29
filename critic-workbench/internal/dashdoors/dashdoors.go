package dashdoors

// dashdoors is the dashboard door module (modularity lane,
// Lane 8, Critic 8): the signed-in dashboard read door,
// split out of the flat workbench package behind the Host
// interface below. The dashboard composes account module
// reads (profile, websites, activity, the caller's payload)
// through the host.

import (
	"net/http"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/auth"
	"criticworkbench/internal/diag"
)

// Host is the narrow slice of the workbench the dashboard
// door needs: request authentication, the diagnostic
// logger, and the account module's read surface.
type Host interface {
	AuthenticateUser(r *http.Request) (auth.User, error)
	Log() *diag.Logger
	ProfileForRead(user auth.User) (acctdoors.Profile, error)
	WebsitesFor(userID string) []acctdoors.WebsiteEntry
	MePayload(user auth.User, p acctdoors.Profile) map[string]any
	UserWebsiteLimit(user auth.User) int
	ActivityFor(userID string, limit int) []acctdoors.ActivityEntry
}

// Service is the dashboard door module.
type Service struct {
	host Host
}

// New builds the module over its host.
func New(host Host) *Service {
	return &Service{host: host}
}
