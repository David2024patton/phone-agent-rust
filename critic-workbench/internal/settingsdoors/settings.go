package settingsdoors

// settings_api.go serves the secrets settings surface and the key
// resolution helpers the panel and fetch paths consult.
//
// Routes (registered in buildServer, see the integration notes in
// this lane's report):
//
//	PUT /api/settings/mimo   admin only; body {api_key} or {clear:true}
//	GET /api/settings/mimo   admin only; returns {set} and nothing else
//	PUT /api/me/github       any approved account; body {token} or {clear:true}
//	GET /api/me/github       returns {set} and nothing else
//
// Values are stored encrypted by internal/secrets and are never
// returned, in whole or in part: the GET reads answer only whether
// a value is set. When the encryption key is not configured on the
// server (CRITIC_SETTINGS_KEY absent), every route refuses with
// the plain message in SecretsNotConfiguredMessage.

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"strings"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/secrets"
	"criticworkbench/internal/surrealdb"
	"criticworkbench/internal/webapi"
)

// SecretsNotConfiguredMessage is the plain refusal served when the
// server has no secrets encryption key configured.
const SecretsNotConfiguredMessage = "secrets storage not configured"

// store is the process-wide secrets store, wired once at
// boot by attachSecrets. Nil means the workbench database is not
// configured, so there is nowhere durable to keep secrets.
var store *secrets.Store

// Every successful change also lands on the actor's activity
// history through the app logActivity helper (activity.go), kind
// "secret_set" for a set and "secret_cleared" for a clear, with a
// detail naming which key changed, never its value.

// attachSecrets builds the secrets store over the workbench
// SurrealDB, mirroring attachPersistence: no database configured
// leaves the store nil and says so once; a configured database with
// a missing or invalid CRITIC_SETTINGS_KEY leaves the endpoints
// refusing plainly rather than storing anything in the clear.
func Attach(cfg config.Config, log *diag.Logger) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "secrets_off", "no workbench database configured; secrets settings are unavailable")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "secrets_unavailable", "workbench database configured but the client could not be built; secrets settings are unavailable", "error", err.Error())
		return
	}
	st, err := secrets.New(client, log)
	if err != nil {
		log.Error("workbench", "secrets_unavailable", "the configured secrets encryption key is invalid; secrets settings are unavailable", "error", err.Error())
		return
	}
	store = st
	if !st.Configured() {
		log.Warn("workbench", "secrets_not_configured", "secrets storage is not configured ("+secrets.EnvKey+" is not set); the secrets settings endpoints will refuse")
		return
	}
	log.Verdict("workbench", "secrets_on", "encrypted secrets storage is configured")
}

// secretsReady returns the store when secrets can actually be
// stored, or writes the plain not-configured refusal and returns
// false. Authentication always runs before this check in the
// handlers, so the configuration state is not leaked to anonymous
// callers.
func (s *Service) secretsReady(w http.ResponseWriter) (*secrets.Store, bool) {
	if store == nil || !store.Configured() {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", SecretsNotConfiguredMessage)
		return nil, false
	}
	return store, true
}

func (s *Service) HandlePutMiMoSetting(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	st, ok := s.secretsReady(w)
	if !ok {
		return
	}
	var body struct {
		APIKey string `json:"api_key"`
		Clear  bool   `json:"clear"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	s.applySecretChange(w, r, st, admin, secrets.ScopeGlobal, secrets.KeyMiMoAPIKey, body.APIKey, body.Clear)
}

func (s *Service) HandleGetMiMoSetting(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	st, ok := s.secretsReady(w)
	if !ok {
		return
	}
	s.writeSecretState(w, r, st, secrets.ScopeGlobal, secrets.KeyMiMoAPIKey)
}

func (s *Service) HandlePutGitHubToken(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	st, ok := s.secretsReady(w)
	if !ok {
		return
	}
	var body struct {
		Token string `json:"token"`
		Clear bool   `json:"clear"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	s.applySecretChange(w, r, st, user, user.ID, secrets.KeyGitHubToken, body.Token, body.Clear)
}

func (s *Service) HandleGetGitHubToken(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	st, ok := s.secretsReady(w)
	if !ok {
		return
	}
	s.writeSecretState(w, r, st, user.ID, secrets.KeyGitHubToken)
}

// applySecretChange is the shared tail of both PUT handlers: an
// explicit clear deletes the stored secret; otherwise the value
// must be non-empty and is stored encrypted. Surrounding whitespace
// is trimmed (keys and tokens never contain any; it only ever comes
// from a paste). The response reports only the resulting set state.
func (s *Service) applySecretChange(w http.ResponseWriter, r *http.Request, st *secrets.Store, actor auth.User, scope, keyName, value string, clear bool) {
	ctx := r.Context()
	if clear {
		if err := st.Clear(ctx, scope, keyName, actor.ID); err != nil {
			s.host.Log().Error("settings", "secret_clear_failed", "clearing a secret failed", "scope", scope, "key", keyName, "error", err.Error())
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "clearing the secret failed")
			return
		}
		s.host.LogActivity(actor.ID, "secret_cleared", keyName+" cleared")
		webapi.WriteJSON(w, http.StatusOK, map[string]any{"set": false})
		return
	}
	value = strings.TrimSpace(value)
	if value == "" {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "secret value must not be empty; send clear:true to remove a stored secret")
		return
	}
	if err := st.Set(ctx, scope, keyName, value, actor.ID); err != nil {
		if errors.Is(err, secrets.ErrNoKey) {
			webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", SecretsNotConfiguredMessage)
			return
		}
		s.host.Log().Error("settings", "secret_set_failed", "storing a secret failed", "scope", scope, "key", keyName, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "storing the secret failed")
		return
	}
	s.host.LogActivity(actor.ID, "secret_set", keyName+" set")
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"set": true})
}

// writeSecretState answers a GET settings read: {set} only, never
// any part of the stored value.
func (s *Service) writeSecretState(w http.ResponseWriter, r *http.Request, st *secrets.Store, scope, keyName string) {
	set, err := st.IsSet(r.Context(), scope, keyName)
	if err != nil {
		s.host.Log().Error("settings", "secret_state_failed", "reading secret state failed", "scope", scope, "key", keyName, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "reading secret state failed")
		return
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"set": set})
}

// ---------------------------------------------------------------------------
// Resolution helpers (integration call sites are spelled out in this
// lane's report; the helpers themselves live here so the wiring is a
// one-line change at each site).
// ---------------------------------------------------------------------------

// mimoKey resolves the MiMo API key for a panel run: the stored
// global key (set through PUT /api/settings/mimo) first, then the
// MIMO_API_KEY environment fallback carried in config. The boolean
// reports whether any key is available. A stored key that fails to
// decrypt is logged and skipped, never served.
func (s *Service) MiMoKey(ctx context.Context) (string, bool) {
	// The key lives in the module's store singleton, so a
	// nil receiver (a caller holding no wired service)
	// still resolves the stored key; only the log line and
	// the config fallback need the receiver.
	if store != nil && store.Configured() {
		v, found, err := store.Get(ctx, secrets.ScopeGlobal, secrets.KeyMiMoAPIKey)
		switch {
		case err != nil:
			if s != nil {
				s.host.Log().Error("settings", "mimo_key_read_failed", "reading the stored MiMo key failed; falling back to the environment key", "error", err.Error())
			}
		case found && v != "":
			return v, true
		}
	}
	if s != nil {
		if v := strings.TrimSpace(s.host.Config().MiMoAPIKey); v != "" {
			return v, true
		}
	}
	return "", false
}

// githubTokenFor resolves the GitHub token stored by the given
// user (PUT /api/me/github). The boolean reports whether the user
// has one stored. Tokens are strictly per user: no other scope is
// ever consulted.
func (s *Service) GitHubTokenFor(ctx context.Context, userID string) (string, bool) {
	if userID == "" || store == nil || !store.Configured() {
		return "", false
	}
	v, found, err := store.Get(ctx, userID, secrets.KeyGitHubToken)
	if err != nil {
		if s != nil {
			s.host.Log().Error("settings", "github_token_read_failed", "reading a stored GitHub token failed", "user_id", userID, "error", err.Error())
		}
		return "", false
	}
	if !found || v == "" {
		return "", false
	}
	return v, true
}

// githubAuthHeader returns the Authorization header value for a
// GitHub API request made on behalf of userID, or "" when that user
// has no stored token (the request then goes out unauthenticated,
// exactly as before). The fetch path consults it per request; see
// the integration notes.
func (s *Service) GitHubAuthHeader(ctx context.Context, userID string) string {
	if tok, ok := s.GitHubTokenFor(ctx, userID); ok {
		return "Bearer " + tok
	}
	return ""
}
