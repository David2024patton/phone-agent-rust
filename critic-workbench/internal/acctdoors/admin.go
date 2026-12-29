package acctdoors

import (
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"errors"
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/webapi"
)

// Admin provisioning: an admin creates an agent-ready account in one
// call, user plus API key, so the account's owner (and their agent)
// never has to open the site. The account gets a random password
// nobody knows: it is vestigial (the store's account shape requires
// one), never a sign-in path, since people sign in with an email
// code and the API key is the working agent credential. If a key is
// lost, the admin issues another with /api/admin/keys; nothing
// forces the human to a browser.
//
// Both routes require an authenticated ADMIN account. The new key's
// plaintext is returned exactly once, in this response, and must be
// handed to the receiving agent through a secure channel, never
// pasted into a group chat or a repo.

func randomPassword() (string, error) {
	buf := make([]byte, 24)
	if _, err := rand.Read(buf); err != nil {
		return "", err
	}
	return base64.RawURLEncoding.EncodeToString(buf), nil
}

func (s *Service) HandleAdminCreateUser(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	var body struct {
		Owner   string `json:"owner"`
		Email   string `json:"email"`
		Role    string `json:"role"`
		KeyName string `json:"key_name"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	owner := auth.Owner(body.Owner)
	role := auth.Role(body.Role)
	if role == "" {
		role = auth.RoleUser
	}
	if !owner.Valid() || (role != auth.RoleUser && role != auth.RoleAdmin) {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "owner must be a slug of lowercase letters, digits, and dashes; role must be user or admin")
		return
	}
	password, err := randomPassword()
	if err != nil {
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "random source failed")
		return
	}
	// Admin provisioning is the operator path: the scope named
	// here is assigned deliberately, reserved scopes included.
	user, err := s.host.Auth().CreateUserProvisioned(owner, body.Email, role, password)
	if err != nil {
		s.host.Log().Refuse("admin", "provision_failed", "account not created", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "could not create the account: "+err.Error())
		return
	}
	if err := s.host.Auth().SetApproved(user.ID, true); err != nil {
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "approval failed")
		return
	}
	keyName := body.KeyName
	if keyName == "" {
		keyName = "agent"
	}
	rec, plaintext, err := s.host.Auth().CreateAPIKey(user.ID, keyName)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "key creation failed")
		return
	}
	s.host.Log().Verdict("admin", "account_provisioned", "agent-ready account created",
		"by_user_id", admin.ID, "owner", string(user.Owner), "user_id", user.ID, "key_prefix", rec.Prefix)
	webapi.WriteJSON(w, http.StatusCreated, map[string]any{
		"user": map[string]any{
			"id": user.ID, "owner": string(user.Owner),
			"email": user.Email, "role": string(user.Role), "approved": true,
		},
		"api_key":    plaintext,
		"key_prefix": rec.Prefix,
		"mcp_url":    "https://" + s.host.Config().Domain + "/mcp",
		"note":       "Shown once. Hand the key to the agent through a secure channel. The account password is random, unclaimed, and not a sign-in path: people sign in with an email code, agents use this key.",
	})
}

func (s *Service) HandleAdminCreateKey(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	var body struct {
		Email   string `json:"email"`
		KeyName string `json:"key_name"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil || body.Email == "" {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "email is required")
		return
	}
	user, err := s.host.Auth().GetUserByEmail(body.Email)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "user not found")
		return
	}
	keyName := body.KeyName
	if keyName == "" {
		keyName = "agent"
	}
	rec, plaintext, err := s.host.Auth().CreateAPIKey(user.ID, keyName)
	if err != nil {
		if errors.Is(err, auth.ErrAPIKeyCapExceeded) {
			s.host.Log().Refuse("admin", "key_cap_reached", "api key issue refused: per-user live key cap reached", "user_id", user.ID, "cap", s.host.Auth().APIKeyCap())
			webapi.WriteAPIError(w, http.StatusConflict, "key_cap_reached", "live api key cap reached for this account; revoke a key before issuing another")
			return
		}
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "key creation failed")
		return
	}
	s.host.Log().Verdict("admin", "key_issued", "api key issued for account",
		"by_user_id", admin.ID, "user_id", user.ID, "key_prefix", rec.Prefix)
	webapi.WriteJSON(w, http.StatusCreated, map[string]any{
		"api_key":    plaintext,
		"key_prefix": rec.Prefix,
		"email":      user.Email,
		"note":       "Shown once. Hand it to the agent through a secure channel.",
	})
}
