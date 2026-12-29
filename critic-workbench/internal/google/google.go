// Package google is the Google Gemini client seam for the
// Critic Workbench.
//
// It implements mimo.API, so a Client can stand in for
// *mimo.Client anywhere the panel takes the interface. It
// talks to the Gemini generateContent API using only the
// standard library. The base URL and the model ID are
// configuration, never compiled-in logic elsewhere in the
// program. The API key is sent only in the x-goog-api-key
// header: it is never written to a log, and it is scrubbed
// from any error string this package returns, including
// error bodies echoed back by a server.
//
// The wire shape differs from the OpenAI-compatible shape
// mimo speaks, and the differences live entirely inside this
// package: the model rides in the URL path
// ({base}/v1beta/models/{model}:generateContent), the system
// prompt travels as a systemInstruction, conversation roles
// are user and model (never assistant), sampling settings
// ride a generationConfig, and usage arrives as
// usageMetadata with prompt and candidate token counts.
// Gemini takes no response_format field on this API;
// structured findings JSON is enforced workbench-side by the
// strict parser plus a fresh retry, exactly as for the other
// non-MiMo shapes.
//
// Error classification: this package adds none of its own.
// mimo.Retryable's status rules classify Gemini failures the
// same way they classify MiMo ones (429 and 5xx transient,
// other 4xx permanent).
package google

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"io"
	"net"
	"net/http"
	"net/url"
	"strings"
	"time"

	"criticworkbench/internal/mimo"
)

// DefaultBaseURL is the public Gemini API root including its
// version segment, used when a client is built with an empty
// base URL. A base URL that already ends in /v1beta is used
// as-is; any other root gains the segment (see apiRoot).
const DefaultBaseURL = "https://generativelanguage.googleapis.com/v1beta"

// DefaultMaxTokens is the maxOutputTokens value NewClient
// installs: room for a full findings reply from a panel
// critic, small enough that a rambling reply ends quickly.
const DefaultMaxTokens = 8192

// Client is the real Gemini HTTP client. It mirrors the shape
// of mimo.Client so provider choice stays a construction
// detail.
type Client struct {
	BaseURL    string
	APIKey     string
	Model      string
	HTTPClient *http.Client

	// Temperature, when non-nil, is sent in the request's
	// generationConfig exactly as pointed to. Nil omits the
	// field and leaves the provider default in force. The
	// panel runner sets it from configuration whenever the
	// locked temperature applies to the chosen provider, so
	// the value in force is the value in the config,
	// auditable and reproducible.
	Temperature *float64

	// MaxTokens is sent as maxOutputTokens on every request.
	// NewClient installs DefaultMaxTokens; a value at or
	// below zero falls back to that default at call time.
	MaxTokens int
}

var _ mimo.API = (*Client)(nil)

// NewClient builds a Client with a default HTTP client and
// timeout. The timeout is a default only; callers may replace
// HTTPClient. An empty baseURL selects DefaultBaseURL.
func NewClient(baseURL, apiKey, model string) *Client {
	if strings.TrimSpace(baseURL) == "" {
		baseURL = DefaultBaseURL
	}
	return &Client{
		BaseURL: strings.TrimRight(baseURL, "/"),
		APIKey:  apiKey,
		Model:   model,
		HTTPClient: &http.Client{
			Timeout: 120 * time.Second,
		},
		MaxTokens: DefaultMaxTokens,
	}
}

func (c *Client) httpClient() *http.Client {
	if c.HTTPClient != nil {
		return c.HTTPClient
	}
	return http.DefaultClient
}

func (c *Client) baseURL() string {
	if strings.TrimSpace(c.BaseURL) == "" {
		return DefaultBaseURL
	}
	return strings.TrimRight(c.BaseURL, "/")
}

// apiRoot returns the versioned API root the model paths hang
// off. The catalog default already ends in /v1beta; a root
// without the segment (a bare host, a test server) gains it,
// so the version segment is never doubled and never missing.
func (c *Client) apiRoot() string {
	base := c.baseURL()
	if strings.HasSuffix(base, "/v1beta") {
		return base
	}
	return base + "/v1beta"
}

func (c *Client) maxTokens() int {
	if c.MaxTokens > 0 {
		return c.MaxTokens
	}
	return DefaultMaxTokens
}

// scrub removes every occurrence of the API key from s.
func (c *Client) scrub(s string) string {
	if c.APIKey == "" {
		return s
	}
	return strings.ReplaceAll(s, c.APIKey, "[redacted]")
}

// unwrapTransportError peels the url.Error and http transport
// wrappers off a failed request so mimo.APIError.Err holds the
// bare cause (a closed connection, a reset, a deadline) instead
// of the request line repeated twice. It follows the same
// pattern as mimo's unwrap helper, so mimo.Retryable classifies
// a transport failure from this client identically to one from
// the mimo client.
func unwrapTransportError(err error) error {
	for {
		var urlErr *url.Error
		if errors.As(err, &urlErr) && urlErr.Err != nil && !errors.Is(err, urlErr.Err) {
			err = urlErr.Err
			continue
		}
		type unwrapper interface{ Unwrap() error }
		if u, ok := err.(unwrapper); ok && u.Unwrap() != nil {
			inner := u.Unwrap()
			if _, isNetOp := inner.(*net.OpError); isNetOp {
				err = inner
				continue
			}
		}
		return err
	}
}

// setHeaders applies the headers every Gemini request carries:
// the API key (when one is configured).
func (c *Client) setHeaders(req *http.Request) {
	if c.APIKey != "" {
		req.Header.Set("x-goog-api-key", c.APIKey)
	}
}

type contentPart struct {
	Text string `json:"text"`
}

type content struct {
	Role  string        `json:"role,omitempty"`
	Parts []contentPart `json:"parts"`
}

type generationConfig struct {
	Temperature     *float64 `json:"temperature,omitempty"`
	MaxOutputTokens int      `json:"maxOutputTokens,omitempty"`
}

type generateRequest struct {
	SystemInstruction *content          `json:"systemInstruction,omitempty"`
	Contents          []content         `json:"contents"`
	GenerationConfig  *generationConfig `json:"generationConfig,omitempty"`
}

type generateResponse struct {
	Candidates []struct {
		Content struct {
			Parts []contentPart `json:"parts"`
		} `json:"content"`
		FinishReason string `json:"finishReason"`
	} `json:"candidates"`
	UsageMetadata struct {
		PromptTokenCount     int `json:"promptTokenCount"`
		CandidatesTokenCount int `json:"candidatesTokenCount"`
		TotalTokenCount      int `json:"totalTokenCount"`
	} `json:"usageMetadata"`
	ModelVersion string `json:"modelVersion"`
}

// splitMessages divides mimo-shaped messages into Gemini's two
// channels: the systemInstruction and the contents. Every
// system-role message joins the system text (multiple system
// messages are joined with a blank line between them, in
// order). The remaining messages keep their order; the
// assistant role maps to Gemini's model role and every other
// role maps to user, because the contents channel knows only
// those two roles.
func splitMessages(messages []mimo.Message) (string, []content) {
	var system []string
	var contents []content
	for _, m := range messages {
		switch m.Role {
		case "system":
			system = append(system, m.Content)
		case "assistant":
			contents = append(contents, content{Role: "model", Parts: []contentPart{{Text: m.Content}}})
		default:
			contents = append(contents, content{Role: "user", Parts: []contentPart{{Text: m.Content}}})
		}
	}
	return strings.Join(system, "\n\n"), contents
}

// finishReason maps Gemini's finish reasons onto the values
// the panel records: MAX_TOKENS means the reply was cut off
// at the token ceiling, which mimo.Result calls "length";
// every other reason lowercases (STOP becomes stop).
func finishReason(raw string) string {
	if raw == "MAX_TOKENS" {
		return "length"
	}
	return strings.ToLower(raw)
}

// Chat sends messages to POST {base}/v1beta/models/{model}:generateContent
// and returns the first candidate's text plus the token usage.
func (c *Client) Chat(ctx context.Context, messages []mimo.Message) (*mimo.Result, error) {
	if c.Model == "" {
		return nil, &mimo.APIError{Message: "model is empty"}
	}
	if len(messages) == 0 {
		return nil, &mimo.APIError{Message: "no messages supplied"}
	}
	system, contents := splitMessages(messages)
	if len(contents) == 0 {
		return nil, &mimo.APIError{Message: "messages hold no user or assistant turn"}
	}
	wireReq := generateRequest{Contents: contents}
	if system != "" {
		wireReq.SystemInstruction = &content{Parts: []contentPart{{Text: system}}}
	}
	wireReq.GenerationConfig = &generationConfig{
		Temperature:     c.Temperature,
		MaxOutputTokens: c.maxTokens(),
	}
	body, err := json.Marshal(wireReq)
	if err != nil {
		return nil, &mimo.APIError{Message: "encode request", Err: err}
	}
	// GetBody is set so the transport can replay the request
	// on a fresh connection: without it, net/http refuses to
	// reuse a request whose connection died mid-flight and
	// the retry classifier never gets its chance (the same
	// lesson the mimo client records for its own replay).
	req, err := http.NewRequestWithContext(ctx, http.MethodPost,
		c.apiRoot()+"/models/"+url.PathEscape(c.Model)+":generateContent", bytes.NewReader(body))
	if err != nil {
		return nil, &mimo.APIError{Message: "build request", Err: err}
	}
	req.GetBody = func() (io.ReadCloser, error) {
		return io.NopCloser(bytes.NewReader(body)), nil
	}
	req.Header.Set("Content-Type", "application/json")
	c.setHeaders(req)
	resp, err := c.httpClient().Do(req)
	if err != nil {
		return nil, &mimo.APIError{Message: c.scrub(err.Error()), Err: unwrapTransportError(err)}
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if err != nil {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "read response", Err: err}
	}
	if resp.StatusCode < 200 || resp.StatusCode > 299 {
		return nil, &mimo.APIError{
			StatusCode: resp.StatusCode,
			Message:    c.scrub(strings.TrimSpace(string(raw))),
		}
	}
	var decoded generateResponse
	if err := json.Unmarshal(raw, &decoded); err != nil {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "decode response", Err: err}
	}
	if len(decoded.Candidates) == 0 {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "response has no candidates"}
	}
	candidate := decoded.Candidates[0]
	var text strings.Builder
	for _, part := range candidate.Content.Parts {
		text.WriteString(part.Text)
	}
	if text.Len() == 0 {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "response has no text content"}
	}
	total := decoded.UsageMetadata.TotalTokenCount
	if total == 0 {
		total = decoded.UsageMetadata.PromptTokenCount + decoded.UsageMetadata.CandidatesTokenCount
	}
	model := decoded.ModelVersion
	if model == "" {
		model = c.Model
	}
	return &mimo.Result{
		Content: text.String(),
		Model:   model,
		Usage: mimo.Usage{
			PromptTokens:     decoded.UsageMetadata.PromptTokenCount,
			CompletionTokens: decoded.UsageMetadata.CandidatesTokenCount,
			TotalTokens:      total,
		},
		FinishReason: finishReason(candidate.FinishReason),
	}, nil
}

type modelsResponse struct {
	Models []struct {
		Name string `json:"name"`
	} `json:"models"`
}

// Models lists the models available at GET {base}/v1beta/models.
// Gemini names its models "models/<id>"; the prefix is stripped
// so the IDs match the form a profile carries.
func (c *Client) Models(ctx context.Context) ([]mimo.Model, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, c.apiRoot()+"/models", nil)
	if err != nil {
		return nil, &mimo.APIError{Message: "build request", Err: err}
	}
	c.setHeaders(req)
	resp, err := c.httpClient().Do(req)
	if err != nil {
		return nil, &mimo.APIError{Message: c.scrub(err.Error()), Err: unwrapTransportError(err)}
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if err != nil {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "read response", Err: err}
	}
	if resp.StatusCode < 200 || resp.StatusCode > 299 {
		return nil, &mimo.APIError{
			StatusCode: resp.StatusCode,
			Message:    c.scrub(strings.TrimSpace(string(raw))),
		}
	}
	var decoded modelsResponse
	if err := json.Unmarshal(raw, &decoded); err != nil {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "decode response", Err: err}
	}
	models := make([]mimo.Model, 0, len(decoded.Models))
	for _, entry := range decoded.Models {
		models = append(models, mimo.Model{ID: strings.TrimPrefix(entry.Name, "models/")})
	}
	return models, nil
}

// PanelTransport returns the HTTP transport panel clients
// use: a clone of the default transport with keep-alives
// disabled, mirroring mimo.PanelTransport. Every panel call
// gets a fresh connection, so one dead stream can hurt only
// its own call, which the caller's transport retry then
// covers. It exists here so cmd/workbench can build a Gemini
// panel client without importing net/http transport
// internals at the call site.
func PanelTransport() *http.Transport {
	tr := http.DefaultTransport.(*http.Transport).Clone()
	tr.DisableKeepAlives = true
	return tr
}
