package dashdoors

// Dashboard API (demo wave 2026-10-30): GET /api/dashboard serves
// the signed-in user's own panel in one response: their profile
// (the same user block /api/me serves), the websites they have
// worked on with per-website run and upload counts, how many of
// their plan's websites they have used, and their recent activity
// history, newest first, capped at acctdoors.DashboardActivityCap entries.
// Everything is scoped to the caller; there is no way to read
// another user's dashboard.
//
// The user block joined the response 2026-11-04: the dashboard
// screen has always parsed name, email, role, and color out of
// this payload, and without the block every one of them silently
// fell back to the session copy, so a name or color saved through
// PATCH /api/me never showed on the dashboard that saved it.

import (
	"net/http"
	"time"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/webapi"
)

// WebsiteView is the wire shape of one tracked website.
type WebsiteView struct {
	Domain    string    `json:"domain"`
	FirstSeen time.Time `json:"first_seen"`
	LastSeen  time.Time `json:"last_seen"`
	Runs      int       `json:"runs"`
	Uploads   int       `json:"uploads"`
}

// ActivityView is the wire shape of one activity entry.
type ActivityView struct {
	Kind   string    `json:"kind"`
	Detail string    `json:"detail"`
	AtUTC  time.Time `json:"at_utc"`
	DateET string    `json:"date_et"`
}

// DashboardView is the wire shape of GET /api/dashboard.
// WebsiteLimit is 0 for unlimited (owner and admin accounts).
// User is the caller's own /api/me payload (see mePayload).
type DashboardView struct {
	User         map[string]any `json:"user"`
	Websites     []WebsiteView  `json:"websites"`
	WebsitesUsed int            `json:"websites_used"`
	WebsiteLimit int            `json:"website_limit"`
	Activity     []ActivityView `json:"activity"`
}

// handleDashboard serves GET /api/dashboard.
func (s *Service) HandleDashboard(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		s.host.Log().Refuse("api", "auth_refused", "dashboard refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	p, err := s.host.ProfileForRead(user)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "profile failed")
		return
	}
	websites := s.host.WebsitesFor(user.ID)
	view := DashboardView{
		User:         s.host.MePayload(user, p),
		Websites:     make([]WebsiteView, 0, len(websites)),
		WebsitesUsed: len(websites),
		WebsiteLimit: s.host.UserWebsiteLimit(user),
		Activity:     make([]ActivityView, 0),
	}
	for _, site := range websites {
		view.Websites = append(view.Websites, WebsiteView{
			Domain: site.Domain, FirstSeen: site.FirstSeen, LastSeen: site.LastSeen,
			Runs: site.Runs, Uploads: site.Uploads,
		})
	}
	for _, e := range s.host.ActivityFor(user.ID, acctdoors.DashboardActivityCap) {
		view.Activity = append(view.Activity, ActivityView{
			Kind: e.Kind, Detail: e.Detail, AtUTC: e.AtUTC, DateET: e.DateET,
		})
	}
	webapi.WriteJSON(w, http.StatusOK, view)
}
