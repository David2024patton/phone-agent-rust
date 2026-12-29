package ghdoors

import (
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"strconv"
	"strings"

	"criticworkbench/internal/ghapp"
	"criticworkbench/internal/ghinstall"
	"criticworkbench/internal/webapi"
)

// GitHub App tenant surface (multi-tenant installation model,
// David's design note 2026-11-07, TODO T-H.12). One app,
// registered once. Each workbench account connects its own
// installations:
//
//	POST   /api/github/installations       bind an installation id
//	GET    /api/github/installations       list the caller's own
//	DELETE /api/github/installations/{id}  disconnect one's own
//	POST   /api/github/webhook             GitHub lifecycle events
//
// The bind never trusts the caller: the server asks GitHub, as
// the app, whether the installation exists and which GitHub
// account it belongs to, and records that answer. The webhook is
// the only unauthenticated route in this file, and it is not
// open: every delivery must carry a valid HMAC signature under
// the app's webhook secret, and with no secret configured the
// endpoint refuses outright (fail closed).

func ghinstallView(rec ghinstall.Record) map[string]any {
	return map[string]any{
		"installation_id": rec.InstallationID,
		"github_login":    rec.GitHubLogin,
		"target_type":     rec.TargetType,
		"status":          rec.Status,
		"kind":            rec.KindOf(),
		"repo":            rec.Repo,
		"created_at":      rec.CreatedAt,
		"updated_at":      rec.UpdatedAt,
	}
}

func (s *Service) HandleBindGitHubInstallation(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	if s.host.GHApp() == nil {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "the GitHub App is not configured on this server yet")
		return
	}
	var body struct {
		InstallationID int64 `json:"installation_id"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil || body.InstallationID <= 0 {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "send the installation_id GitHub gave when you installed the app")
		return
	}
	info, err := s.host.GHApp().Installation(r.Context(), body.InstallationID)
	if err != nil {
		if errors.Is(err, ghapp.ErrNotFound) {
			s.host.Log().Refuse("ghapp", "bind_unknown_installation", "bind refused: GitHub has no such installation for this app", "owner", string(user.Owner), "installation", body.InstallationID)
			webapi.WriteAPIError(w, http.StatusNotFound, "", "GitHub has no installation with that id for this app. Install the app on your GitHub account first, then connect it here.")
			return
		}
		s.host.Log().Refuse("ghapp", "bind_lookup_failed", "bind failed: the installation could not be verified with GitHub", "owner", string(user.Owner), "installation", body.InstallationID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusBadGateway, "", "GitHub could not be reached to verify that installation; try again in a moment")
		return
	}
	status := ghinstall.StatusActive
	if info.Suspended {
		status = ghinstall.StatusSuspended
	}
	rec, err := s.host.GHInstall().Bind(ghinstall.Record{
		Owner: string(user.Owner), InstallationID: info.ID,
		GitHubLogin: info.AccountLogin, TargetType: info.TargetType, Status: status,
	})
	if err != nil {
		s.host.Log().Refuse("ghapp", "bind_conflict", "bind refused by the installation registry", "owner", string(user.Owner), "installation", info.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusConflict, "", err.Error())
		return
	}
	s.host.Log().Info("ghapp", "installation_bound", "GitHub App installation connected to a workbench account", "owner", string(user.Owner), "installation", info.ID, "github_login", info.AccountLogin)
	webapi.WriteJSON(w, http.StatusCreated, ghinstallView(rec))
}

func (s *Service) HandleListGitHubInstallations(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	recs := s.host.GHInstall().ListByOwner(string(user.Owner))
	views := make([]map[string]any, 0, len(recs))
	for _, rec := range recs {
		views = append(views, ghinstallView(rec))
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"installations": views})
}

func (s *Service) HandleDeleteGitHubInstallation(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	id, err := strconv.ParseInt(r.PathValue("id"), 10, 64)
	if err != nil || id <= 0 {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad installation id")
		return
	}
	if !s.host.GHInstall().Remove(string(user.Owner), id) {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "no such installation is connected to your account")
		return
	}
	s.host.Log().Info("ghapp", "installation_removed", "GitHub App installation disconnected", "owner", string(user.Owner), "installation", id)
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"removed": true})
}

// webhookEnvelope is the slice of a GitHub webhook delivery this
// server acts on. Repository membership changes carry repo lists;
// the record does not mirror them (membership resolves live at
// fetch time), so only their counts are read, for the log.
type webhookEnvelope struct {
	Action       string `json:"action"`
	Installation struct {
		ID          int64  `json:"id"`
		SuspendedAt string `json:"suspended_at"`
		Account     struct {
			Login string `json:"login"`
			Type  string `json:"type"`
		} `json:"account"`
	} `json:"installation"`
	RepositoriesAdded   []json.RawMessage `json:"repositories_added"`
	RepositoriesRemoved []json.RawMessage `json:"repositories_removed"`
}

func (s *Service) HandleGitHubWebhook(w http.ResponseWriter, r *http.Request) {
	event := r.Header.Get("X-GitHub-Event")
	if event == "ping" {
		// GitHub's reachability probe: it carries no state and
		// moves nothing, so it is answered before any credential
		// checks, in every mode.
		s.host.Log().Info("ghapp", "webhook_ping", "GitHub webhook ping received")
		webapi.WriteJSON(w, http.StatusOK, map[string]any{"ok": true})
		return
	}
	secret := s.host.Config().GHAppWebhookSecret
	if secret == "" {
		// No secret set on either side yet (the app was created
		// before its secret): payloads are not trusted, events
		// are reconciled against GitHub's API instead.
		s.HandleGitHubWebhookUnverified(w, r, event)
		return
	}
	body, err := io.ReadAll(http.MaxBytesReader(w, r.Body, 8<<20))
	if err != nil {
		http.Error(w, "unreadable body", http.StatusBadRequest)
		return
	}
	if !validWebhookSignature(secret, r.Header.Get("X-Hub-Signature-256"), body) {
		s.host.Log().Refuse("ghapp", "webhook_bad_signature", "webhook refused: signature did not verify", "event", r.Header.Get("X-GitHub-Event"))
		http.Error(w, "signature did not verify", http.StatusUnauthorized)
		return
	}
	var env webhookEnvelope
	if err := json.Unmarshal(body, &env); err != nil || env.Installation.ID <= 0 {
		http.Error(w, "unreadable delivery", http.StatusBadRequest)
		return
	}
	id := env.Installation.ID
	switch event {
	case "installation":
		switch env.Action {
		case "created":
			// A created event for an installation nobody has
			// bound yet is normal (install first, connect
			// second): it is logged, never auto-bound, because
			// the webhook cannot know which workbench account
			// the installer belongs to. For a bound record it
			// refreshes the GitHub identity and reactivates.
			if existing, ok := s.host.GHInstall().Get(id); ok {
				status := ghinstall.StatusActive
				if env.Installation.SuspendedAt != "" {
					status = ghinstall.StatusSuspended
				}
				_, berr := s.host.GHInstall().Bind(ghinstall.Record{
					Owner: existing.Owner, InstallationID: id,
					GitHubLogin: env.Installation.Account.Login, TargetType: env.Installation.Account.Type,
					Status: status,
				})
				if berr != nil {
					s.host.Log().Error("ghapp", "webhook_refresh_failed", "installation refresh from the created event failed", "installation", id, "error", berr.Error())
				}
			} else {
				s.host.Log().Info("ghapp", "webhook_installation_unbound", "installation created on GitHub; not connected to any workbench account yet", "installation", id, "github_login", env.Installation.Account.Login)
			}
		case "deleted":
			if s.host.GHInstall().SetStatus(id, ghinstall.StatusRevoked) {
				s.host.Log().Info("ghapp", "webhook_installation_deleted", "installation deleted on GitHub; its record is revoked and its repos refuse cleanly", "installation", id)
			}
		case "suspend":
			if s.host.GHInstall().SetStatus(id, ghinstall.StatusSuspended) {
				s.host.Log().Info("ghapp", "webhook_installation_suspended", "installation suspended on GitHub; its repos stop resolving until it is unsuspended", "installation", id)
			}
		case "unsuspend":
			if s.host.GHInstall().SetStatus(id, ghinstall.StatusActive) {
				s.host.Log().Info("ghapp", "webhook_installation_unsuspended", "installation unsuspended on GitHub; its repos resolve again", "installation", id)
			}
		default:
			s.host.Log().Info("ghapp", "webhook_installation_ignored", "installation event noted, no state change", "installation", id, "action", env.Action)
		}
	case "pull_request", "push":
		// Review intake (TODO T-H.22 wave 5a): the signature
		// has already verified above, exactly like every
		// other event. The intake applies the tenant wall
		// and records a pending review; it starts no work.
		s.RecordWebhookPRPush(event, body)
	case "installation_repositories":
		// Repo picks changed on GitHub's side. Membership is
		// resolved live at fetch time, so there is no per-repo
		// state to update; the event is logged for the record.
		s.host.Log().Info("ghapp", "webhook_repositories_changed", "installation repository selection changed on GitHub", "installation", id, "action", env.Action, "added", len(env.RepositoriesAdded), "removed", len(env.RepositoriesRemoved))
	default:
		s.host.Log().Info("ghapp", "webhook_event_ignored", "webhook event noted, not acted on", "event", event, "installation", id)
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"ok": true})
}

// handleGitHubWebhookUnverified is the no-secret mode. Payloads
// are never trusted here: an installation event is treated as a
// pointer, and the record is reconciled against what GitHub's
// API says about that installation right now (see
// reconcileInstallation). With no app identity configured
// either, nothing can be verified and the endpoint refuses
// outright, fail closed, exactly as it did before this mode
// existed.
func (s *Service) HandleGitHubWebhookUnverified(w http.ResponseWriter, r *http.Request, event string) {
	if s.host.GHApp() == nil {
		s.host.Log().Refuse("ghapp", "webhook_refused_unconfigured", "webhook refused: no webhook secret is configured and the app identity is not configured, so the delivery cannot be verified")
		http.Error(w, "webhooks are not configured on this server", http.StatusServiceUnavailable)
		return
	}
	body, err := io.ReadAll(http.MaxBytesReader(w, r.Body, 8<<20))
	if err != nil {
		http.Error(w, "unreadable body", http.StatusBadRequest)
		return
	}
	var env webhookEnvelope
	if err := json.Unmarshal(body, &env); err != nil {
		http.Error(w, "unreadable delivery", http.StatusBadRequest)
		return
	}
	switch event {
	case "installation":
		if env.Installation.ID <= 0 {
			http.Error(w, "unreadable delivery", http.StatusBadRequest)
			return
		}
		if err := s.ReconcileInstallation(r.Context(), env.Installation.ID); err != nil {
			s.host.Log().Refuse("ghapp", "webhook_verify_failed", "unverified webhook could not be reconciled against GitHub; no state changed", "installation", env.Installation.ID, "error", err.Error())
			http.Error(w, "the delivery could not be verified with GitHub; no state changed", http.StatusBadGateway)
			return
		}
	case "installation_repositories":
		s.host.Log().Info("ghapp", "webhook_repositories_noted_unverified", "repository selection event noted in unverified mode; membership resolves live at fetch time", "installation", env.Installation.ID)
	default:
		s.host.Log().Info("ghapp", "webhook_event_ignored", "webhook event noted, not acted on", "event", event, "installation", env.Installation.ID)
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"ok": true})
}

// reconcileInstallation makes the record for one installation
// match what GitHub's API says about it right now: gone means
// revoked, a suspended_at means suspended, otherwise active,
// with the GitHub identity refreshed from the API answer. An
// installation nobody has bound is logged, never auto-bound.
func (s *Service) ReconcileInstallation(ctx context.Context, installationID int64) error {
	existing, bound := s.host.GHInstall().Get(installationID)
	info, err := s.host.GHApp().Installation(ctx, installationID)
	if err != nil {
		if errors.Is(err, ghapp.ErrNotFound) {
			if bound {
				s.host.GHInstall().SetStatus(installationID, ghinstall.StatusRevoked)
				s.host.Log().Info("ghapp", "webhook_installation_gone", "GitHub reports the installation no longer exists; its record is revoked", "installation", installationID)
			}
			return nil
		}
		return err
	}
	if !bound {
		s.host.Log().Info("ghapp", "webhook_installation_unbound", "installation exists on GitHub; not connected to any workbench account yet", "installation", installationID, "github_login", info.AccountLogin)
		return nil
	}
	status := ghinstall.StatusActive
	if info.Suspended {
		status = ghinstall.StatusSuspended
	}
	_, err = s.host.GHInstall().Bind(ghinstall.Record{
		Owner: existing.Owner, InstallationID: installationID,
		GitHubLogin: info.AccountLogin, TargetType: info.TargetType, Status: status,
	})
	return err
}

// validWebhookSignature verifies GitHub's HMAC-SHA256 delivery
// signature in constant time.
func validWebhookSignature(secret, header string, body []byte) bool {
	const prefix = "sha256="
	if !strings.HasPrefix(header, prefix) {
		return false
	}
	got, err := hex.DecodeString(strings.TrimPrefix(header, prefix))
	if err != nil {
		return false
	}
	mac := hmac.New(sha256.New, []byte(secret))
	mac.Write(body)
	return hmac.Equal(got, mac.Sum(nil))
}
