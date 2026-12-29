package settingsdoors

import (
	"context"
	"criticworkbench/internal/provider"
	"criticworkbench/internal/secrets"
	"criticworkbench/internal/webapi"
	"encoding/json"
	"net/http"
	"strings"
)

type ProviderProfileView struct {
	Provider   string `json:"provider"`
	BaseURL    string `json:"base_url"`
	Model      string `json:"model"`
	Sequential bool   `json:"sequential"`
	KeySet     bool   `json:"key_set"`
	// FallbackToLocal mirrors the profile's opt-in (TODO
	// T-H.26 pattern 4).
	FallbackToLocal bool `json:"fallback_to_local"`
}

func (s *Service) ProviderView(ctx context.Context, userID string) ProviderProfileView {
	p, _ := s.host.LoadProviderProfile(ctx, userID)
	if p.Provider == "" {
		p.Provider = provider.Server
	}
	return ProviderProfileView{
		Provider: p.Provider, BaseURL: p.BaseURL, Model: p.Model,
		Sequential: p.Sequential, KeySet: s.host.ProviderKeySet(ctx, userID),
		FallbackToLocal: p.FallbackToLocal,
	}
}

func (s *Service) HandleGetProviderProfile(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	webapi.WriteJSON(w, http.StatusOK, s.ProviderView(r.Context(), user.ID))
}

func (s *Service) HandlePutProviderProfile(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	var body struct {
		Provider        string `json:"provider"`
		BaseURL         string `json:"base_url"`
		Model           string `json:"model"`
		Sequential      bool   `json:"sequential"`
		FallbackToLocal bool   `json:"fallback_to_local"`
		APIKey          string `json:"api_key"`
		ClearKey        bool   `json:"clear_key"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	p := provider.Profile{
		Provider: body.Provider, BaseURL: body.BaseURL,
		Model: body.Model, Sequential: body.Sequential,
		FallbackToLocal: body.FallbackToLocal,
	}
	p.Normalize()
	if err := p.Validate(); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", err.Error())
		return
	}
	if reason, refused := s.host.CheckProviderEndpoint(r.Context(), user, p); refused {
		s.host.Log().Refuse("settings", "provider_endpoint_refused", "provider profile save refused by the endpoint guard", "user_id", user.ID, "provider", p.Provider, "reason", reason)
		webapi.WriteAPIError(w, http.StatusBadRequest, "", s.host.ProviderEndpointMessage())
		return
	}
	if !s.host.ProviderProfilesConfigured() {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "provider settings storage is not configured on this server")
		return
	}
	if err := s.host.SaveProviderProfile(r.Context(), user, p); err != nil {
		s.host.Log().Error("settings", "provider_profile_save_failed", "saving a provider profile failed", "user_id", user.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "saving the provider settings failed")
		return
	}
	// The key rides the same save: an explicit clear removes it,
	// a non-empty value replaces it, and an absent or empty
	// value leaves the stored key untouched, so flipping any
	// other setting never wipes the key by accident. The key
	// change writes through the store directly rather than the
	// shared secret-change helper: that helper answers with
	// its own {set} body, while this endpoint owes the caller
	// the full saved profile.
	if body.ClearKey || strings.TrimSpace(body.APIKey) != "" {
		if store == nil || !store.Configured() {
			webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", SecretsNotConfiguredMessage)
			return
		}
		var kerr error
		if body.ClearKey {
			kerr = store.Clear(r.Context(), user.ID, secrets.KeyProviderAPIKey, user.ID)
		} else {
			kerr = store.Set(r.Context(), user.ID, secrets.KeyProviderAPIKey, strings.TrimSpace(body.APIKey), user.ID)
		}
		if kerr != nil {
			s.host.Log().Error("settings", "provider_key_change_failed", "storing the provider key failed", "user_id", user.ID, "error", kerr.Error())
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "saving the provider key failed")
			return
		}
	}
	s.host.LogActivity(user.ID, "provider_profile_set", "provider set to "+p.Provider)
	webapi.WriteJSON(w, http.StatusOK, s.ProviderView(r.Context(), user.ID))
}

// runProvider is one run's resolved provider route, registered
// at panel start beside the run's model settings: everything
// buildPanelRunner needs to build the right client for the
// run's account without re-reading settings per section.
