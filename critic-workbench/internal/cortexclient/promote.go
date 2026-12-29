package cortexclient

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"
)

// This file is the write side of the seam: the Cortex promote door.
//
// The door contract (Cortex repo, docs/RUNBOOK.md, "The Critic
// promote door"): POST /api/promote with the bearer token the client
// carries as APIKey. The token is CORTEX_API_TOKEN in the server
// deploy env. Owner scope and a complete passport on every chunk are
// enforced by the door; any incomplete chunk refuses the whole batch
// before anything is written. Chunks are embedded and the vector
// index rebuilt inside the same call, and re-promoting an existing
// chunk id replaces its text.

// Passport is the provenance record every promoted chunk must carry.
// Corpus, Path, License, and Pulled are required by the door;
// Repo, Site, and URL are optional context.
type Passport struct {
	Corpus  string `json:"corpus"`
	Repo    string `json:"repo,omitempty"`
	Site    string `json:"site,omitempty"`
	Path    string `json:"path"`
	URL     string `json:"url,omitempty"`
	License string `json:"license"`
	Pulled  string `json:"pulled"` // YYYY-MM-DD the material was harvested
}

// Complete reports whether the passport has every field the door
// requires.
func (p Passport) Complete() bool {
	return strings.TrimSpace(p.Corpus) != "" && strings.TrimSpace(p.Path) != "" &&
		strings.TrimSpace(p.License) != "" && strings.TrimSpace(p.Pulled) != ""
}

// PromoteChunk is one chunk offered through the promote door. ID is
// optional: the door derives one from a hash of the text when absent.
type PromoteChunk struct {
	ID        string   `json:"id,omitempty"`
	NodeID    string   `json:"node_id"`
	NodeType  string   `json:"node_type"`
	NodeName  string   `json:"node_name"`
	Text      string   `json:"text"`
	Heading   string   `json:"heading,omitempty"`
	SpanStart int      `json:"span_start,omitempty"`
	SpanEnd   int      `json:"span_end,omitempty"`
	Passport  Passport `json:"passport"`
}

// PromoteRequest is one gated batch through the door. Trust is the
// S11 trust tag for the batch; empty lets the door apply its own
// default (ai_generated_unverified).
type PromoteRequest struct {
	Owner    string         `json:"owner"`
	UploadID string         `json:"upload_id,omitempty"`
	Trust    string         `json:"trust,omitempty"`
	Chunks   []PromoteChunk `json:"chunks"`
}

// Promote sends one batch through the Cortex promote door. It
// refuses locally, before any network call, when the owner is empty,
// the batch is empty, no API key is configured, or any chunk's
// passport is incomplete, so a caller can never mistake a local
// refusal for a write that happened. Door answers map to typed
// errors: 401 ErrUnauthorized, 400 ErrPromoteRefused (with the
// door's explanation), 503 ErrPromoteUnavailable.
func (c *Client) Promote(ctx context.Context, req PromoteRequest) error {
	if strings.TrimSpace(req.Owner) == "" {
		return ErrOwnerRequired
	}
	if len(req.Chunks) == 0 {
		return fmt.Errorf("cortexclient: promote requires at least one chunk")
	}
	if strings.TrimSpace(c.APIKey) == "" {
		return ErrNoAPIKey
	}
	for i, ch := range req.Chunks {
		if strings.TrimSpace(ch.NodeID) == "" || strings.TrimSpace(ch.Text) == "" {
			return fmt.Errorf("cortexclient: chunk %d: node_id and text are required", i)
		}
		if !ch.Passport.Complete() {
			return fmt.Errorf("%w (chunk %d, node %q)", ErrIncompletePassport, i, ch.NodeID)
		}
	}
	base, err := c.baseURL()
	if err != nil {
		return err
	}
	body, err := json.Marshal(req)
	if err != nil {
		return fmt.Errorf("cortexclient: encode promote request: %w", err)
	}
	httpReq, err := http.NewRequestWithContext(ctx, http.MethodPost, base+"/api/promote", bytes.NewReader(body))
	if err != nil {
		return fmt.Errorf("cortexclient: build promote request: %w", err)
	}
	httpReq.Header.Set("Content-Type", "application/json")
	httpReq.Header.Set("Accept", "application/json")
	httpReq.Header.Set("Authorization", "Bearer "+c.APIKey)

	// The door embeds the batch and rebuilds the vector index inside
	// the call, which can run well past the 30 second default the
	// read paths use. A caller-supplied HTTPClient still wins.
	hc := c.httpClient()
	if c.HTTPClient == nil {
		hc = &http.Client{Timeout: 180 * time.Second}
	}
	resp, err := hc.Do(httpReq)
	if err != nil {
		return fmt.Errorf("cortexclient: promote request: %w", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode >= 200 && resp.StatusCode < 300 {
		_, _ = io.Copy(io.Discard, io.LimitReader(resp.Body, 4096))
		return nil
	}
	respBody, _ := io.ReadAll(io.LimitReader(resp.Body, 4096))
	detail := strings.TrimSpace(string(respBody))
	switch resp.StatusCode {
	case http.StatusUnauthorized:
		return ErrUnauthorized
	case http.StatusBadRequest:
		return fmt.Errorf("%w: %s", ErrPromoteRefused, detail)
	case http.StatusServiceUnavailable:
		return fmt.Errorf("%w: %s", ErrPromoteUnavailable, detail)
	default:
		return fmt.Errorf("cortexclient: promote returned status %d: %s", resp.StatusCode, detail)
	}
}
