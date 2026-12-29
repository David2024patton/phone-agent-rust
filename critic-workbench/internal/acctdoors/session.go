package acctdoors

// The password login door and the API key doors, split out
// of cmd/workbench's main.go (modularity lane, Lane 8,
// Critic 8): same handlers, same shapes, behind the module
// Host.

import (
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"strings"

	"criticworkbench/internal/auth"

	"criticworkbench/internal/limit"
	"criticworkbench/internal/webapi"
)

// handleLogin answers POST /api/login. The human shape is
// {email, code}: a code from POST /api/login/code, verified
// against the auth store, minting the same session this handler
// has always minted. The {email, password} shape survives only
// for the test-account allowlist (see codelogin.go): any other
// address presenting a password gets the same generic 401 as a
// bad code, with no hint that the door is closed rather than the
// password wrong. Every failure on either path is the one 401
// "invalid credentials".
func (s *Service) HandleLogin(w http.ResponseWriter, r *http.Request) {
	// The request-bound logger (Lane 6 item 7): every event
	// this sign-in emits carries the request's ID, so a
	// reported failure can be followed from the http_request
	// line to the refusal it produced.
	log := s.host.LogFor(r)
	if !s.host.LoginLimiter().Allow(limit.LoginClientIP(r)) {
		log.Refuse("api", "login_rate_limited", "login refused: rate limit reached for this client", "ip", limit.LoginClientIP(r))
		webapi.WriteAPIError(w, http.StatusTooManyRequests, "", "too many login attempts, try again later")
		return
	}
	var body struct {
		Email    string `json:"email"`
		Password string `json:"password"`
		Code     string `json:"code"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	email := normaliseEmailForProfile(body.Email)

	if strings.TrimSpace(body.Code) != "" {
		if err := s.host.Auth().VerifyCode(email, auth.CodePurposeLogin, strings.TrimSpace(body.Code)); err != nil {
			log.Refuse("api", "login_refused", "login refused: bad or expired code")
			webapi.WriteAPIError(w, http.StatusUnauthorized, "", "invalid credentials")
			return
		}
		user, err := s.host.Auth().GetUserByEmail(email)
		if err != nil || !user.Approved {
			log.Refuse("api", "login_refused", "login refused: account missing or not approved")
			webapi.WriteAPIError(w, http.StatusUnauthorized, "", "invalid credentials")
			return
		}
		log.Verdict("api", "login", "signed in with an email code", "user_id", user.ID)
		s.writeSession(w, http.StatusOK, user, nil)
		return
	}

	if body.Password != "" {
		if !PasswordLoginAllowed(email) {
			// The password door is closed for this address. The
			// refusal names the exception on the diag channel so
			// the closed door is auditable, while the client sees
			// only the generic 401.
			log.Refuse("api", "password_login_refused", "password sign-in refused: address is not on the test-account exception list (CRITIC_PASSWORD_LOGIN_EMAILS)")
			webapi.WriteAPIError(w, http.StatusUnauthorized, "", "invalid credentials")
			return
		}
		user, err := s.host.Auth().Authenticate(body.Email, body.Password)
		if err != nil {
			log.Refuse("api", "login_refused", "login refused", "error", err.Error())
			webapi.WriteAPIError(w, http.StatusUnauthorized, "", "invalid credentials")
			return
		}
		// The exception path is a verdict, not a quiet success:
		// every password sign-in is visible on the diag channel
		// as what it is, a test-account login.
		log.Verdict("api", "password_login_exception", "signed in with a password under the test-account exception (CRITIC_PASSWORD_LOGIN_EMAILS)", "user_id", user.ID)
		s.writeSession(w, http.StatusOK, user, nil)
		return
	}

	webapi.WriteAPIError(w, http.StatusUnauthorized, "", "invalid credentials")
}

func (s *Service) HandleCreateKey(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	var body struct {
		Name string `json:"name"`
	}
	// The decode error used to be swallowed (API contracts
	// lane item 40, Critic 5, 2026-12-07): a malformed or
	// empty body minted a live key with an empty name, so a
	// broken client got a credential it never asked for in a
	// shape it could not read back. Any decode failure now
	// refuses plainly and no key is created.
	if derr := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); derr != nil {
		s.host.Log().Refuse("api", "key_bad_request", "api key creation refused: body is not valid JSON", "owner", string(user.Owner), "error", derr.Error())
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "request body must be a JSON object")
		return
	}
	rec, plaintext, err := s.host.Auth().CreateAPIKey(user.ID, body.Name)
	if err != nil {
		if errors.Is(err, auth.ErrAPIKeyCapExceeded) {
			cap := s.host.Auth().APIKeyCap()
			s.host.Log().Refuse("api", "key_cap_reached", "api key creation refused: per-user live key cap reached", "owner", string(user.Owner), "cap", cap)
			webapi.WriteAPIError(w, http.StatusConflict, "key_cap_reached", fmt.Sprintf("live api key cap reached (%d); revoke a key before minting another", cap))
			return
		}
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "key creation failed")
		return
	}
	s.host.Log().Verdict("api", "key_created", "api key created", "owner", string(user.Owner), "prefix", rec.Prefix)
	webapi.WriteJSON(w, http.StatusCreated, map[string]any{
		"key":       rec,
		"plaintext": plaintext,
		"note":      "Shown once. Store it in the agent's credential store, never in chat or a repo.",
	})
}

func (s *Service) HandleListKeys(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"keys": s.host.Auth().ListAPIKeys(user.ID)})
}

func (s *Service) HandleRevokeKey(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	// The key id rides the path (DELETE /api/keys/{id}), the
	// REST shape every other door uses (API contracts lane
	// item 43, Critic 5, 2026-12-07). The ?id= query alias
	// kept for one release was removed as shim S3 of the
	// modularity lane; the path form is the only door.
	id := r.PathValue("id")
	if err := s.host.Auth().RevokeAPIKey(user.ID, id); err != nil {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "key not found")
		return
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"revoked": id})
}
