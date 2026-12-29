// Package walk is the workbench's client for the live page
// walker sidecar (cmd/walker, PLAN S13, TODO T-E.4). A URL run
// walks its page at desktop, tablet, and phone widths and stores
// the screenshots as report evidence; this package is the wire
// half of that, and cmd/workbench owns storage and endpoints.
//
// The panel stays text only: screenshots are evidence for the
// report and the human reader, never model input in this lane.
//
// Failure contract: a walk never fails a run. Every error here is
// typed so the caller can log a precise diag refusal and record
// the run's walk status as unavailable:
//
//   - ErrNotConfigured: no walker URL is configured at all.
//   - ErrRefused: the walker refused the URL itself (SSRF guard
//     or a malformed target). Retrying will not help.
//   - ErrUnavailable: the walker could not be reached, timed
//     out, or answered a server error. The page may be fine; the
//     walker is the problem.
//   - ErrBadResponse: the walker answered but its payload was
//     not a usable walk (bad JSON, missing shots, non PNG data).
package walk

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"

	"criticworkbench/internal/diag"
)

// Typed walk failures. Callers match with errors.Is.
var (
	ErrNotConfigured = errors.New("walk: walker is not configured")
	ErrRefused       = errors.New("walk: walker refused the URL")
	ErrUnavailable   = errors.New("walk: walker unavailable")
	ErrBadResponse   = errors.New("walk: walker response was not usable")
)

// Spec is one viewport the walk captures.
type Spec struct {
	Name   string
	Width  int
	Height int
}

// Specs is the closed set of viewports, in report order: desktop,
// tablet, phone (Critic UX-RUP-001 walks exactly these widths).
// cmd/walker's captures mirror this list; the client refuses a
// response whose shots do not cover it exactly.
var Specs = []Spec{
	{Name: "desktop", Width: 1440, Height: 900},
	{Name: "tablet", Width: 834, Height: 1112},
	{Name: "phone", Width: 390, Height: 844},
}

// KnownSpec reports whether name is one of the walk viewports.
func KnownSpec(name string) (Spec, bool) {
	for _, s := range Specs {
		if s.Name == name {
			return s, true
		}
	}
	return Spec{}, false
}

// SpecNames returns the viewport names in report order.
func SpecNames() []string {
	names := make([]string, len(Specs))
	for i, s := range Specs {
		names[i] = s.Name
	}
	return names
}

// maxShotBytes caps one decoded screenshot on the client side.
// The walker enforces its own cap; this is the second gate so a
// misbehaving walker cannot flood workbench memory or storage.
const maxShotBytes = 16 << 20

// maxResponseBytes caps the whole walker response body read.
const maxResponseBytes = 64 << 20

var pngMagic = []byte{0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n'}

// IsPNG reports whether b starts with the PNG magic bytes.
func IsPNG(b []byte) bool {
	return len(b) >= len(pngMagic) && bytes.Equal(b[:len(pngMagic)], pngMagic)
}

// BudgetMargin is the slack the client timeout must keep over
// the walker's own total walk budget. A walk whose two budgets
// sit closer than this is incoherent: the client deadline can
// fire while a capture is still legitimately running, which
// cancels the request and gets the walker's Chromium killed
// mid-capture (the production failure of 2026-10-30, client 45s
// against a walker budget of 90s).
const BudgetMargin = 10 * time.Second

// BudgetsCoherent reports whether a client timeout leaves at
// least BudgetMargin over a walker total budget:
// walkerTotal + BudgetMargin <= clientTimeout.
func BudgetsCoherent(clientTimeout, walkerTotal time.Duration) bool {
	if clientTimeout <= 0 || walkerTotal <= 0 {
		return false
	}
	return walkerTotal+BudgetMargin <= clientTimeout
}

// Shot is one captured screenshot.
type Shot struct {
	Name   string
	Width  int
	Height int
	PNG    []byte
}

// Result is one completed walk: where the page ended up, what it
// called itself, and the three screenshots in Specs order.
type Result struct {
	FinalURL   string
	PageTitle  string
	HTTPStatus int // 0 when the walker could not know it
	Shots      []Shot
	Telemetry  *Telemetry
}

// Client calls one walker. The zero value is not usable; build
// with New.
type Client struct {
	baseURL string
	timeout time.Duration
	http    *http.Client
	log     *diag.Logger
}

// New builds a Client for the walker at baseURL (for example
// http://walker:8099). An empty baseURL yields a client whose
// Configured reports false and whose Walk returns
// ErrNotConfigured. timeout bounds the whole HTTP exchange; the
// caller additionally bounds the walk with its own context.
func New(baseURL string, timeout time.Duration, log *diag.Logger) *Client {
	if log == nil {
		log = diag.Discard("walk")
	}
	if timeout <= 0 {
		timeout = 120 * time.Second
	}
	return &Client{
		baseURL: strings.TrimRight(strings.TrimSpace(baseURL), "/"),
		timeout: timeout,
		http:    &http.Client{Timeout: timeout},
		log:     log,
	}
}

// Timeout returns the client's whole-request timeout, the
// client half of the budget invariant BudgetsCoherent checks.
func (c *Client) Timeout() time.Duration {
	if c == nil {
		return 0
	}
	return c.timeout
}

// Configured reports whether a walker URL is set.
func (c *Client) Configured() bool {
	return c != nil && c.baseURL != ""
}

// healthz mirrors the walker's /healthz wire shape. The walker
// advertises its total walk budget there so the workbench can
// check the two timeout surfaces against each other at boot.
type healthz struct {
	OK             bool `json:"ok"`
	WalkTimeoutSec int  `json:"walk_timeout_sec"`
}

// WalkerBudget fetches the walker's /healthz and returns the
// total walk budget it advertises. The caller's context bounds
// the fetch; a boot-time probe passes a short deadline, so an
// unreachable walker is a quick error, never a hang.
func (c *Client) WalkerBudget(ctx context.Context) (time.Duration, error) {
	if !c.Configured() {
		return 0, ErrNotConfigured
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, c.baseURL+"/healthz", nil)
	if err != nil {
		return 0, fmt.Errorf("%w: build health request: %v", ErrBadResponse, err)
	}
	resp, err := c.http.Do(req)
	if err != nil {
		return 0, fmt.Errorf("%w: %v", ErrUnavailable, err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return 0, fmt.Errorf("%w: walker health answered status %d", ErrUnavailable, resp.StatusCode)
	}
	var hz healthz
	if err := json.NewDecoder(io.LimitReader(resp.Body, 16<<10)).Decode(&hz); err != nil {
		return 0, fmt.Errorf("%w: decode walker health: %v", ErrBadResponse, err)
	}
	if hz.WalkTimeoutSec <= 0 {
		return 0, fmt.Errorf("%w: walker health advertises no walk budget", ErrBadResponse)
	}
	return time.Duration(hz.WalkTimeoutSec) * time.Second, nil
}

// wire shapes, kept private so the contract lives in one place.
type walkRequest struct {
	URL string `json:"url"`
}

type wireShot struct {
	Name      string `json:"name"`
	Width     int    `json:"width"`
	Height    int    `json:"height"`
	PNGBase64 string `json:"png_base64"`
}

type wireResult struct {
	FinalURL   string     `json:"final_url"`
	PageTitle  string     `json:"page_title"`
	HTTPStatus int        `json:"http_status,omitempty"`
	Shots      []wireShot `json:"shots"`
	Telemetry  *Telemetry `json:"telemetry,omitempty"`
}

type wireError struct {
	Error string `json:"error"`
	Kind  string `json:"kind"`
}

// Walk asks the walker to capture rawURL at the three viewports.
func (c *Client) Walk(ctx context.Context, rawURL string) (*Result, error) {
	if !c.Configured() {
		return nil, ErrNotConfigured
	}
	payload, err := json.Marshal(walkRequest{URL: rawURL})
	if err != nil {
		return nil, fmt.Errorf("%w: encode request: %v", ErrBadResponse, err)
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, c.baseURL+"/walk", bytes.NewReader(payload))
	if err != nil {
		return nil, fmt.Errorf("%w: build request: %v", ErrBadResponse, err)
	}
	req.Header.Set("Content-Type", "application/json")
	resp, err := c.http.Do(req)
	if err != nil {
		c.log.Refuse("walk", "walk_unreachable", "walker request failed", "url", rawURL, "error", err.Error())
		return nil, fmt.Errorf("%w: %v", ErrUnavailable, err)
	}
	defer resp.Body.Close()
	body, err := io.ReadAll(io.LimitReader(resp.Body, maxResponseBytes+1))
	if err != nil {
		return nil, fmt.Errorf("%w: read response: %v", ErrUnavailable, err)
	}
	if int64(len(body)) > maxResponseBytes {
		return nil, fmt.Errorf("%w: response exceeds %d bytes", ErrBadResponse, maxResponseBytes)
	}

	if resp.StatusCode == http.StatusBadRequest || resp.StatusCode == http.StatusForbidden {
		var we wireError
		_ = json.Unmarshal(body, &we)
		c.log.Refuse("walk", "walk_refused", "walker refused the URL", "url", rawURL, "status", resp.StatusCode, "walker_error", we.Error)
		return nil, fmt.Errorf("%w: walker answered %d: %s", ErrRefused, resp.StatusCode, we.Error)
	}
	if resp.StatusCode != http.StatusOK {
		c.log.Refuse("walk", "walk_unavailable", "walker answered a server error", "url", rawURL, "status", resp.StatusCode)
		return nil, fmt.Errorf("%w: walker answered status %d", ErrUnavailable, resp.StatusCode)
	}

	var wr wireResult
	if err := json.Unmarshal(body, &wr); err != nil {
		return nil, fmt.Errorf("%w: decode response: %v", ErrBadResponse, err)
	}
	res, err := decodeResult(wr)
	if err != nil {
		c.log.Refuse("walk", "walk_bad_response", "walker response was not a usable walk", "url", rawURL, "error", err.Error())
		return nil, err
	}
	c.log.Verdict("walk", "walk_received", "walk screenshots received", "url", rawURL, "final_url", res.FinalURL, "shots", len(res.Shots))
	return res, nil
}

// decodeResult validates a wire result strictly: exactly the
// Specs viewports, matching dimensions, real PNG bytes under the
// per-shot cap. A partial walk is no walk: the run records
// unavailable rather than storing half the evidence.
func decodeResult(wr wireResult) (*Result, error) {
	if len(wr.Shots) != len(Specs) {
		return nil, fmt.Errorf("%w: got %d shots, want %d", ErrBadResponse, len(wr.Shots), len(Specs))
	}
	res := &Result{FinalURL: wr.FinalURL, PageTitle: wr.PageTitle, HTTPStatus: wr.HTTPStatus, Telemetry: wr.Telemetry}
	seen := map[string]bool{}
	byName := map[string]wireShot{}
	for _, ws := range wr.Shots {
		spec, ok := KnownSpec(ws.Name)
		if !ok {
			return nil, fmt.Errorf("%w: unknown viewport %q", ErrBadResponse, ws.Name)
		}
		if seen[ws.Name] {
			return nil, fmt.Errorf("%w: duplicate viewport %q", ErrBadResponse, ws.Name)
		}
		seen[ws.Name] = true
		if ws.Width != spec.Width || ws.Height != spec.Height {
			return nil, fmt.Errorf("%w: viewport %s is %dx%d, want %dx%d", ErrBadResponse, ws.Name, ws.Width, ws.Height, spec.Width, spec.Height)
		}
		byName[ws.Name] = ws
	}
	for _, spec := range Specs {
		ws := byName[spec.Name]
		png, err := base64.StdEncoding.DecodeString(ws.PNGBase64)
		if err != nil {
			return nil, fmt.Errorf("%w: viewport %s is not base64: %v", ErrBadResponse, spec.Name, err)
		}
		if len(png) == 0 || int64(len(png)) > maxShotBytes {
			return nil, fmt.Errorf("%w: viewport %s is %d bytes, cap is %d", ErrBadResponse, spec.Name, len(png), maxShotBytes)
		}
		if !IsPNG(png) {
			return nil, fmt.Errorf("%w: viewport %s is not a PNG", ErrBadResponse, spec.Name)
		}
		res.Shots = append(res.Shots, Shot{Name: spec.Name, Width: spec.Width, Height: spec.Height, PNG: png})
	}
	return res, nil
}
