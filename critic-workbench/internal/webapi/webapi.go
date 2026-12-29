package webapi

// The one API error contract (API contracts lane item 32,
// Critic 5, 2026-12-07). Every refusal on an /api/* door is
// written through WriteAPIError and carries the same shape:
//
//	{"error": {"code": "<stable code>", "message": "<plain words>"}}
//
// Before this lane the API answered refusals about 190 different
// ways (bare http.Error text at most doors, a string "error" at
// a few, a nested object nowhere), so a client could not branch
// on anything but the status. The code is the stable part: it
// names the refusal kind and never changes wording between
// releases; the message is for people and may be reworded. The
// published code list lives in the Critic Workbench connector
// doc (custom.critic-workbench/CONNECTOR.md).
//
// Two surfaces are deliberately NOT on this contract, by name:
// the /setup browser flow (setup.go), whose audience is a
// browser filling in an HTML form, and the GitHub webhook
// receiver (ghapp_api.go), whose audience is GitHub's delivery
// machinery. The MCP door speaks JSON-RPC and has its own error
// shape (internal/mcp). A sweep test
// (TestNoBareHTTPErrorOutsideNamedSurfaces) holds every other
// handler to the contract.

import (
	"encoding/json"
	"net/http"
	"strings"
)

// codeForStatus is the default code for a refusal: the
// code derives from the status, so a call site that has nothing
// more specific to say still answers with a stable code.
func codeForStatus(status int) string {
	switch status {
	case http.StatusBadRequest:
		return "bad_request"
	case http.StatusUnauthorized:
		return "unauthorized"
	case http.StatusForbidden:
		return "forbidden"
	case http.StatusNotFound:
		return "not_found"
	case http.StatusMethodNotAllowed:
		return "method_not_allowed"
	case http.StatusConflict:
		return "conflict"
	case http.StatusRequestEntityTooLarge:
		return "payload_too_large"
	case http.StatusTooManyRequests:
		return "too_many_requests"
	case http.StatusBadGateway:
		return "bad_gateway"
	case http.StatusServiceUnavailable:
		return "unavailable"
	case http.StatusInternalServerError:
		return "internal"
	default:
		return "error"
	}
}

// WriteAPIError writes one refusal in the contract shape. An
// empty code takes the status default; an empty message takes
// the status text.
func WriteAPIError(w http.ResponseWriter, status int, code, message string) {
	WriteAPIErrorFields(w, status, code, message, nil)
}

// WriteAPIErrorFields is WriteAPIError with sibling fields the
// door's own vocabulary needs next to the error object (the
// sign-in code doors answer {"sent": false} beside it).
func WriteAPIErrorFields(w http.ResponseWriter, status int, code, message string, extra map[string]any) {
	if code == "" {
		code = codeForStatus(status)
	}
	if message == "" {
		message = http.StatusText(status)
	}
	body := map[string]any{
		"error": map[string]any{"code": code, "message": message},
	}
	for k, v := range extra {
		body[k] = v
	}
	WriteJSON(w, status, body)
}

// WriteJSON writes one JSON response in the shape every door
// shares: the JSON content type, the status, and the encoded
// value. It lived in the workbench main package until the
// modularity lane gave the shared HTTP helpers this home.
func WriteJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

// CredentialFromRequest extracts the credential a request
// carries, in the one order every auth path reads it: the bearer
// header, the x-api-key header, then the first-run setup flow's
// session cookie. The value may be an API key (ccw_ prefix) or a
// session credential; telling them apart is the caller's business.
func CredentialFromRequest(r *http.Request) string {
	cred := ""
	if h := r.Header.Get("Authorization"); strings.HasPrefix(h, "Bearer ") {
		cred = strings.TrimSpace(strings.TrimPrefix(h, "Bearer "))
	}
	if cred == "" {
		cred = strings.TrimSpace(r.Header.Get("X-API-Key"))
	}
	if cred == "" {
		// The first-run setup flow signs the browser in with a
		// session cookie; honor it so that sign-in is real.
		if c, err := r.Cookie("ccw_session"); err == nil {
			cred = strings.TrimSpace(c.Value)
		}
	}
	return cred
}
