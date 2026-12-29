package cortexdoors

// cortex_api.go serves GET /api/cortex/search: the HTTP twin of the
// MCP search_cortex tool, for the Flutter Cortex tab (PLAN S10,
// PLAN S11).
//
// Fidelity rule (David's law): search results carry their passports
// and trust states through UNTOUCHED, and unverified material is
// never presented as fact. cortexclient.Search cannot honour that
// rule: it decodes the live Cortex shape into cortexclient.Result,
// which keeps only a flattened source string and drops the rest of
// the passport (license, pulled date, trust tags). So the fetch
// goes through cortexclient.SearchRaw, which returns every chunk
// exactly as Cortex sent it, with the owner re-check applied
// inside the client.
//
// One part of the upstream payload is deliberately NOT forwarded:
// the trace and the nodes (audit 2026-10-29, finding 5 remainder).
// They carry no owner model, so there is no way to re-check them
// against the caller's scope the way chunks are re-checked, and the
// app does not render them. SearchRaw does not even decode them.
// Dropping them keeps the response to data this layer can stand
// behind: the query, the owner, an honest count, and the
// owner-checked chunks.
//
// Auth first, like every workbench route: session token or ccw_ API
// key via authenticateUser, and the search runs under the
// authenticated account's owner scope. The caller never supplies the
// owner. Upstream failure is a 502 with a diag refusal and an honest
// error body, never an empty fake success.

import (
	"context"
	"encoding/json"
	"errors"
	"net"
	"net/http"
	"net/url"
	"strings"

	"criticworkbench/internal/cortexclient"
	"criticworkbench/internal/webapi"
)

// SearchResult is one owner-checked search response. Chunks
// are verbatim upstream JSON; Trace and Nodes from upstream are
// dropped, never carried here (see the header). The Cortex graph
// handler consumes this same shape.
type SearchResult struct {
	Chunks json.RawMessage
	Count  int
}

func (s *Service) HandleCortexSearch(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		s.host.Log().Refuse("api", "cortex_search_auth_refused", "cortex search refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	q := strings.TrimSpace(r.URL.Query().Get("q"))
	if q == "" {
		s.host.Log().Refuse("api", "cortex_search_refused", "cortex search refused: empty query", "owner", string(user.Owner))
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "q is required")
		return
	}
	owner := string(user.Owner)
	res, err := s.SearchCortexRaw(r.Context(), owner, q)
	if err != nil {
		s.host.Log().Refuse("api", "cortex_search_failed", "cortex search failed upstream", "owner", owner, "error", err.Error())
		status := http.StatusBadGateway
		if errors.Is(err, cortexclient.ErrOwnerRequired) {
			status = http.StatusBadRequest
		}
		// The wire gets the failure category only (audit
		// 2026-10-29, finding 15). The real error, upstream
		// text included, stays in the diag refusal above;
		// echoing it would leak upstream internals to callers.
		webapi.WriteAPIErrorFields(w, status, "", "cortex search failed", map[string]any{
			"detail": FailureCategory(err),
		})
		return
	}
	// No trace and no nodes in this response: they are dropped
	// upstream payload, not forwarded (finding 5 remainder). Count
	// is the number of chunks actually returned, after the owner
	// re-check, so it always matches the chunks array.
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"query":  q,
		"owner":  owner,
		"count":  res.Count,
		"chunks": res.Chunks,
	})
}

// searchCortexRaw is the thin adapter between the HTTP handlers
// (search here, the Cortex graph in graph_api.go) and
// cortexclient.SearchRaw: the fetch, the decoding, and the owner
// re-check all live in the client now. What stays here is the diag
// count when the re-check drops chunks, because the upstream owner
// filter is not a trusted boundary and a drop is an event this
// layer reports.
func (s *Service) SearchCortexRaw(ctx context.Context, owner, query string) (SearchResult, error) {
	res, err := s.host.Cortex().SearchRaw(ctx, owner, query)
	if err != nil {
		return SearchResult{}, err
	}
	if res.Dropped > 0 {
		s.host.Log().Refuse("api", "cortex_search_owner_drops",
			"cortex search dropped chunks owned by another owner; upstream owner filtering is not trusted",
			"owner", owner, "dropped", res.Dropped, "returned", res.Count()+res.Dropped)
	}
	return SearchResult{
		Chunks: res.Chunks,
		Count:  res.Count(),
	}, nil
}

// cortexFailureCategory reduces an upstream Cortex failure to a
// short, stable category for the wire (audit 2026-10-29, finding
// 15). The full error stays server-side in the cortex_search_failed
// diag refusal; clients learn only which kind of failure it was,
// never upstream error text, internal paths, or wrapped Go error
// strings. The Flutter app does not render this field (it maps any
// 502 to its own unreachable message), so the category serves API
// consumers and support, at no leak cost.
func FailureCategory(err error) string {
	if errors.Is(err, cortexclient.ErrUnknownOwner) {
		return "unknown_owner"
	}
	if errors.Is(err, cortexclient.ErrNoBaseURL) {
		return "unreachable"
	}
	if errors.Is(err, context.DeadlineExceeded) {
		return "timeout"
	}
	var urlErr *url.Error
	if errors.As(err, &urlErr) {
		if urlErr.Timeout() {
			return "timeout"
		}
		return "unreachable"
	}
	var netErr net.Error
	if errors.As(err, &netErr) && netErr.Timeout() {
		return "timeout"
	}
	msg := err.Error()
	switch {
	case strings.Contains(msg, "returned status"):
		return "upstream_status"
	case strings.Contains(msg, "decode"), strings.Contains(msg, "not an array"):
		return "bad_response"
	default:
		return "unreachable"
	}
}

// scrubCortexKey was removed by Lane 6 item 8 (Critic 9,
// 2026-12-07): the lint gate's unused check found no call
// site anywhere in the tree. If an upstream error ever
// needs scrubbing before it leaves the process, the
// scrubber comes back with its call site, not before it.
