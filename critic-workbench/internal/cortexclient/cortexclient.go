// Package cortexclient is the seam between the workbench and Cortex.
//
// Module: cortexclient
// Search is live against the Cortex query API, and Promote is the
// live write path through the Cortex promote door (POST /api/promote,
// gated ingest). The older Ingest seam keeps refusing with
// ErrNotImplemented: its chunk shape (title, text, source) cannot
// carry the complete passport the door requires, and a write must
// never be faked.
package cortexclient

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"
)

// Errors returned by this module. Callers should test them with
// errors.Is, never by matching message text.
var (
	// ErrOwnerRequired is returned when owner is empty. Cortex is
	// owner scoped, so a search or ingest without an owner is refused
	// before any network call is made.
	ErrOwnerRequired = errors.New("cortexclient: owner is required")
	// ErrNotImplemented is returned by the ingest seam in this phase.
	ErrNotImplemented = errors.New("cortexclient: ingest not implemented: Cortex ingest API lands in a later phase")
	// ErrNoBaseURL is returned when the client has no BaseURL set.
	ErrNoBaseURL = errors.New("cortexclient: BaseURL is required")
	// ErrUnknownOwner is returned when Cortex answers a search with
	// a 400 "unknown owner": the owner scope is well formed but has
	// no presence in Cortex yet (a brand new member, for example).
	// It is a fact about the owner, not an upstream outage, and
	// callers that can render an empty result set should do so
	// instead of reporting a failure.
	ErrUnknownOwner = errors.New("cortexclient: owner is not known to Cortex")
	// ErrNoAPIKey is returned by Promote when the client carries no
	// API key. The promote door requires the bearer token, so the
	// call is refused locally instead of being sent to fail.
	ErrNoAPIKey = errors.New("cortexclient: API key is required for promote (CORTEX_API_TOKEN)")
	// ErrUnauthorized is returned when Cortex rejects the bearer
	// token on the promote door (401).
	ErrUnauthorized = errors.New("cortexclient: promote unauthorized: bearer token rejected")
	// ErrPromoteRefused is returned when the promote door refuses
	// the batch itself (400), for example an incomplete passport.
	// The door's own explanation is carried in the wrapped message.
	ErrPromoteRefused = errors.New("cortexclient: promote refused by Cortex")
	// ErrPromoteUnavailable is returned when the promote door is
	// closed or cannot complete the write (503): no token configured
	// on the Cortex side, or an embedding failure that wrote nothing.
	ErrPromoteUnavailable = errors.New("cortexclient: promote unavailable on Cortex")
	// ErrIncompletePassport is returned locally when a promote chunk
	// lacks a passport field the door requires (corpus, path,
	// license, pulled). The door would refuse the whole batch; the
	// local check names the chunk before any network call is made.
	ErrIncompletePassport = errors.New("cortexclient: chunk passport incomplete")
)

// Client talks to one Cortex instance.
//
// BaseURL is the root of the Cortex service, for example
// https://cortex.alphaflux.net. APIKey, when set, is sent as a bearer
// token. HTTPClient may be nil, in which case a client with a 30
// second timeout is used.
type Client struct {
	BaseURL    string
	APIKey     string
	HTTPClient *http.Client
}

func (c *Client) httpClient() *http.Client {
	if c != nil && c.HTTPClient != nil {
		return c.HTTPClient
	}
	return &http.Client{Timeout: 30 * time.Second}
}

func (c *Client) baseURL() (string, error) {
	if c == nil || strings.TrimSpace(c.BaseURL) == "" {
		return "", ErrNoBaseURL
	}
	return strings.TrimRight(strings.TrimSpace(c.BaseURL), "/"), nil
}

// Result is one Cortex search result.
type Result struct {
	ID      string  `json:"id"`
	NodeID  string  `json:"node_id"`
	Title   string  `json:"title"`
	Heading string  `json:"heading"`
	Text    string  `json:"text"`
	Snippet string  `json:"snippet"`
	Score   float64 `json:"score"`
	Owner   string  `json:"owner"`
	Source  string  `json:"source"`
}

// searchResponse is the wire shape of GET /api/search.
//
// The live Cortex service returns {"chunks": [...], "trace": ...,
// "nodes": ...} where each chunk carries id, node_id, owner, text,
// heading, and a passport. The {"results": [...]} shape is also
// accepted so test doubles and future Cortex versions keep working.
type searchResponse struct {
	Results []Result    `json:"results"`
	Chunks  []liveChunk `json:"chunks"`
}

// liveChunk mirrors the Cortex model.Chunk JSON shape.
type liveChunk struct {
	ID       string `json:"id"`
	NodeID   string `json:"node_id"`
	Owner    string `json:"owner"`
	Text     string `json:"text"`
	Heading  string `json:"heading"`
	Passport struct {
		Corpus string `json:"corpus"`
		Path   string `json:"path"`
		URL    string `json:"url"`
	} `json:"passport"`
}

func (c liveChunk) toResult() Result {
	source := c.Passport.Corpus
	if c.Passport.Path != "" {
		if source != "" {
			source += ":"
		}
		source += c.Passport.Path
	}
	return Result{
		ID:      c.ID,
		NodeID:  c.NodeID,
		Heading: c.Heading,
		Text:    c.Text,
		Owner:   c.Owner,
		Source:  source,
	}
}

// Search queries Cortex for owner with query q.
//
// It issues GET /api/search?owner=<owner>&q=<query> and parses the
// JSON results array. An empty owner is refused with
// ErrOwnerRequired and no request is sent.
//
// The upstream owner filter is never trusted on its own: every
// returned record is re-checked here, and a record whose owner is
// present and differs from the requested owner is dropped before
// the caller sees it. A record with no owner field passes through
// (shape tolerance for ownerless shared records); SearchRaw
// applies the same rule to the raw chunk shape.
func (c *Client) Search(ctx context.Context, owner string, query string) ([]Result, error) {
	if strings.TrimSpace(owner) == "" {
		return nil, ErrOwnerRequired
	}
	base, err := c.baseURL()
	if err != nil {
		return nil, err
	}
	params := url.Values{}
	params.Set("owner", owner)
	params.Set("q", query)
	endpoint := base + "/api/search?" + params.Encode()

	req, err := http.NewRequestWithContext(ctx, http.MethodGet, endpoint, nil)
	if err != nil {
		return nil, fmt.Errorf("cortexclient: build search request: %w", err)
	}
	req.Header.Set("Accept", "application/json")
	if c.APIKey != "" {
		req.Header.Set("Authorization", "Bearer "+c.APIKey)
	}

	resp, err := c.httpClient().Do(req)
	if err != nil {
		return nil, fmt.Errorf("cortexclient: search request: %w", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		body, _ := io.ReadAll(io.LimitReader(resp.Body, 4096))
		if resp.StatusCode == http.StatusBadRequest && strings.Contains(string(body), "unknown owner") {
			return nil, fmt.Errorf("%w (owner %q)", ErrUnknownOwner, owner)
		}
		return nil, fmt.Errorf("cortexclient: search returned status %d: %s", resp.StatusCode, strings.TrimSpace(string(body)))
	}
	var decoded searchResponse
	if err := json.NewDecoder(resp.Body).Decode(&decoded); err != nil {
		return nil, fmt.Errorf("cortexclient: decode search response: %w", err)
	}
	var out []Result
	if decoded.Results != nil {
		out = decoded.Results
	} else {
		out = make([]Result, 0, len(decoded.Chunks))
		for _, ch := range decoded.Chunks {
			out = append(out, ch.toResult())
		}
	}
	// Owner re-check (audit 2026-10-29, finding 5): drop any record
	// whose owner is present and is not the requested owner. The
	// result stays non-nil even when everything drops.
	kept := make([]Result, 0, len(out))
	for _, r := range out {
		if r.Owner == "" || r.Owner == owner {
			kept = append(kept, r)
		}
	}
	return kept, nil
}

// RawSearch is one fidelity-preserving search result: the chunk
// payloads exactly as Cortex sent them, with the owner re-check
// applied. Search decodes into Result and is lossy by design (it
// flattens the passport into a source string and drops fields it
// does not model); RawSearch exists for callers bound by the rule
// that passports and trust states pass through untouched.
type RawSearch struct {
	// Chunks is the owner-checked chunk array as JSON. When the
	// re-check dropped nothing, these are the upstream array bytes
	// untouched; when it dropped chunks, the array is rebuilt from
	// the kept chunk bytes, each element still verbatim.
	Chunks json.RawMessage
	// Items holds the same chunks one element at a time, each
	// verbatim upstream JSON, in upstream order.
	Items []json.RawMessage
	// Dropped counts the chunks the owner re-check removed. It is
	// reported rather than logged here so the caller decides how
	// to surface it; the REST handler emits the diag count.
	Dropped int
}

// Count reports how many chunks survived the owner re-check.
func (r RawSearch) Count() int { return len(r.Items) }

// rawSearchResponse mirrors the /api/search envelope without
// decoding the parts that must pass through untouched. Upstream
// trace and nodes are not even declared: they carry no owner model
// and are never forwarded by callers of this package.
type rawSearchResponse struct {
	Chunks  json.RawMessage `json:"chunks"`
	Results json.RawMessage `json:"results"`
}

// SearchRaw queries Cortex for owner with query q and returns the
// chunk payloads verbatim, passports and trust fields included.
//
// It issues the same GET /api/search?owner=<owner>&q=<query> as
// Search and accepts both the {"chunks": [...]} live shape and the
// {"results": [...]} shape. An empty owner is refused with
// ErrOwnerRequired and a missing BaseURL with ErrNoBaseURL, both
// before any network call is made.
//
// The owner re-check is identical to Search and to the rule the
// REST proxy used to apply by hand: a chunk whose owner field is
// present and differs from the requested owner is dropped and
// counted in Dropped; a chunk with no owner field passes through
// (shape tolerance for ownerless shared or legacy chunks); a chunk
// whose owner field is present but not a string fails closed and
// drops.
func (c *Client) SearchRaw(ctx context.Context, owner string, query string) (RawSearch, error) {
	if strings.TrimSpace(owner) == "" {
		return RawSearch{}, ErrOwnerRequired
	}
	base, err := c.baseURL()
	if err != nil {
		return RawSearch{}, err
	}
	params := url.Values{}
	params.Set("owner", owner)
	params.Set("q", query)
	endpoint := base + "/api/search?" + params.Encode()

	req, err := http.NewRequestWithContext(ctx, http.MethodGet, endpoint, nil)
	if err != nil {
		return RawSearch{}, fmt.Errorf("cortexclient: build raw search request: %w", err)
	}
	req.Header.Set("Accept", "application/json")
	if c.APIKey != "" {
		req.Header.Set("Authorization", "Bearer "+c.APIKey)
	}

	resp, err := c.httpClient().Do(req)
	if err != nil {
		return RawSearch{}, fmt.Errorf("cortexclient: raw search request: %w", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		body, _ := io.ReadAll(io.LimitReader(resp.Body, 4096))
		if resp.StatusCode == http.StatusBadRequest && strings.Contains(string(body), "unknown owner") {
			return RawSearch{}, fmt.Errorf("%w (owner %q)", ErrUnknownOwner, owner)
		}
		return RawSearch{}, fmt.Errorf("cortexclient: raw search returned status %d: %s",
			resp.StatusCode, strings.TrimSpace(string(body)))
	}
	var wire rawSearchResponse
	if err := json.NewDecoder(resp.Body).Decode(&wire); err != nil {
		return RawSearch{}, fmt.Errorf("cortexclient: decode raw search response: %w", err)
	}

	chunks := wire.Chunks
	if chunks == nil {
		chunks = wire.Results
	}
	if chunks == nil {
		chunks = json.RawMessage(`[]`)
	}
	var items []json.RawMessage
	if err := json.Unmarshal(chunks, &items); err != nil {
		return RawSearch{}, fmt.Errorf("cortexclient: chunks field is not an array: %w", err)
	}
	if items == nil {
		items = []json.RawMessage{}
	}
	kept, dropped := filterChunksForOwner(items, owner)
	out := chunks
	switch {
	case dropped > 0:
		rebuilt, err := json.Marshal(kept)
		if err != nil {
			return RawSearch{}, fmt.Errorf("cortexclient: rebuild filtered chunks: %w", err)
		}
		out = rebuilt
	case len(kept) == 0:
		// The contract is that Chunks is always a JSON array,
		// even when upstream sent null or an empty payload.
		out = json.RawMessage(`[]`)
	}
	return RawSearch{Chunks: out, Items: kept, Dropped: dropped}, nil
}

// filterChunksForOwner re-checks raw upstream chunks against the
// requested owner. A chunk whose owner field is present and
// differs is dropped and counted. A chunk with NO owner field
// passes through: a deliberate shape-tolerance choice, not an
// oversight, because ownerless shared or legacy chunks exist
// upstream and dropping them would silently shrink legitimate
// results. A chunk whose owner field is present but not a string
// fails closed and drops.
func filterChunksForOwner(items []json.RawMessage, owner string) ([]json.RawMessage, int) {
	kept := make([]json.RawMessage, 0, len(items))
	dropped := 0
	for _, item := range items {
		var probe struct {
			Owner json.RawMessage `json:"owner"`
		}
		if err := json.Unmarshal(item, &probe); err != nil || probe.Owner == nil {
			// Not a JSON object, or no owner field: ownerless.
			kept = append(kept, item)
			continue
		}
		var chunkOwner string
		if err := json.Unmarshal(probe.Owner, &chunkOwner); err != nil || chunkOwner != owner {
			dropped++
			continue
		}
		kept = append(kept, item)
	}
	return kept, dropped
}

// IngestChunk is one chunk offered to Cortex for ingest.
type IngestChunk struct {
	Title  string `json:"title"`
	Text   string `json:"text"`
	Source string `json:"source"`
}

// Ingester is the ingest seam. The workbench depends on this
// interface, not on a concrete transport, so the real Cortex ingest
// transport can be dropped in when that API lands.
type Ingester interface {
	Ingest(ctx context.Context, owner string, chunks []IngestChunk) error
}

// Ingest satisfies Ingester for Client. It still refuses with
// ErrNotImplemented on purpose: the seam's IngestChunk shape (title,
// text, source) cannot carry the complete passport the real write
// path requires. The live write path is Client.Promote (promote.go),
// which speaks the promote door contract in full. Ingest never
// reports success for a write that did not happen.
func (c *Client) Ingest(ctx context.Context, owner string, chunks []IngestChunk) error {
	if strings.TrimSpace(owner) == "" {
		return ErrOwnerRequired
	}
	return ErrNotImplemented
}

// Compile time proof that Client satisfies the Ingester seam.
var _ Ingester = (*Client)(nil)
