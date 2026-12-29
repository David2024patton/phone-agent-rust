// Package anthropic is the Anthropic Messages API client seam for
// the Critic Workbench.
//
// It implements mimo.API, so a Client can stand in for *mimo.Client
// anywhere the panel takes the interface. It talks to the Anthropic
// HTTP API using only the standard library. The base URL and the
// model ID are configuration, never compiled-in logic elsewhere in
// the program. The API key is sent only in the x-api-key header: it
// is never written to a log, and it is scrubbed from any error string
// this package returns, including error bodies echoed back by a
// server.
//
// The wire shape differs from the OpenAI-compatible shape mimo
// speaks, and the differences live entirely inside this package:
// Anthropic takes the system prompt as a top-level system field
// rather than a system-role message, requires max_tokens on every
// request, and answers with an array of content blocks plus usage
// counted as input_tokens and output_tokens. Anthropic takes no
// response_format and no thinking field; structured findings JSON
// is enforced workbench-side by the strict parser plus a fresh
// retry, exactly as it is for mimo.
//
// Error classification: this package adds none of its own.
// Anthropic's Messages API documents typed errors
// (authentication_error, rate_limit_error, overloaded_error,
// api_error) and no 402 and no distinct quota or billing status, so
// quota-shaped failures arrive as ordinary statuses and
// mimo.Retryable's status rules classify Anthropic failures the
// same way they classify MiMo ones (429 and 5xx transient, other
// 4xx permanent).
package anthropic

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

// DefaultBaseURL is the public Anthropic API root, used when a
// client is built with an empty base URL.
const DefaultBaseURL = "https://api.anthropic.com"

// DefaultMaxTokens is the max_tokens value NewClient installs.
// Anthropic requires the field on every Messages request; 8192
// leaves room for a full findings reply from a panel critic.
const DefaultMaxTokens = 8192

// apiVersion is the anthropic-version header value sent on every
// request. It pins the Messages API shape this client speaks.
const apiVersion = "2023-06-01"

// Client is the real Anthropic HTTP client. It mirrors the shape
// of mimo.Client so provider choice stays a construction detail.
type Client struct {
	BaseURL    string
	APIKey     string
	Model      string
	HTTPClient *http.Client

	// Temperature, when non-nil, is sent as the request
	// temperature exactly as pointed to. Nil omits the field
	// and leaves the provider default in force. The panel
	// runner sets it from configuration whenever the locked
	// temperature applies to the chosen provider, so the
	// value in force is the value in the config, auditable
	// and reproducible.
	Temperature *float64

	// ThinkingBudget, when positive, turns Anthropic
	// extended thinking on with this token budget (the
	// budget dialect of the reasoning resolver, TODO
	// T-H.26 pattern 5). ThinkingDisabled sends an
	// explicit thinking {"type": "disabled"} instead.
	// Both unset omits the thinking field entirely, the
	// behavior every caller had before the resolver.
	ThinkingBudget   int
	ThinkingDisabled bool

	// MaxTokens is sent as max_tokens on every request;
	// Anthropic refuses a Messages call without it. NewClient
	// installs DefaultMaxTokens; a value at or below zero
	// falls back to that default at call time.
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

// setHeaders applies the headers every Anthropic request carries:
// the API key (when one is configured) and the pinned API version.
func (c *Client) setHeaders(req *http.Request) {
	if c.APIKey != "" {
		req.Header.Set("x-api-key", c.APIKey)
	}
	req.Header.Set("anthropic-version", apiVersion)
}

type messageParam struct {
	Role    string `json:"role"`
	Content string `json:"content"`
}

type thinkingParam struct {
	Type         string `json:"type"`
	BudgetTokens int    `json:"budget_tokens,omitempty"`
}

type messagesRequest struct {
	Model       string         `json:"model"`
	MaxTokens   int            `json:"max_tokens"`
	System      string         `json:"system,omitempty"`
	Messages    []messageParam `json:"messages"`
	Temperature *float64       `json:"temperature,omitempty"`
	Thinking    *thinkingParam `json:"thinking,omitempty"`
}

type contentBlock struct {
	Type string `json:"type"`
	Text string `json:"text"`
}

type messagesResponse struct {
	Model   string         `json:"model"`
	Content []contentBlock `json:"content"`
	Usage   struct {
		InputTokens           int `json:"input_tokens"`
		OutputTokens          int `json:"output_tokens"`
		CacheReadInputTokens  int `json:"cache_read_input_tokens"`
		CacheCreationInputTok int `json:"cache_creation_input_tokens"`
	} `json:"usage"`
}

// splitMessages divides mimo-shaped messages into Anthropic's two
// channels: the system field and the conversation. Every
// system-role message joins the system text (multiple system
// messages are joined with a blank line between them, in order).
// The remaining messages keep their order; the assistant role
// survives as assistant and every other role maps to user, because
// the conversation channel knows only those two roles. Anthropic
// combines consecutive same-role turns server-side, so no merging
// is needed here.
func splitMessages(messages []mimo.Message) (string, []messageParam) {
	var system []string
	var convo []messageParam
	for _, m := range messages {
		switch m.Role {
		case "system":
			system = append(system, m.Content)
		case "assistant":
			convo = append(convo, messageParam{Role: "assistant", Content: m.Content})
		default:
			convo = append(convo, messageParam{Role: "user", Content: m.Content})
		}
	}
	return strings.Join(system, "\n\n"), convo
}

// Chat sends messages to POST {BaseURL}/v1/messages and returns the
// concatenated text blocks plus the token usage.
func (c *Client) Chat(ctx context.Context, messages []mimo.Message) (*mimo.Result, error) {
	if c.Model == "" {
		return nil, &mimo.APIError{Message: "model is empty"}
	}
	if len(messages) == 0 {
		return nil, &mimo.APIError{Message: "no messages supplied"}
	}
	system, convo := splitMessages(messages)
	if len(convo) == 0 {
		return nil, &mimo.APIError{Message: "messages hold no user or assistant turn"}
	}
	wireReq := messagesRequest{
		Model:       c.Model,
		MaxTokens:   c.maxTokens(),
		System:      system,
		Messages:    convo,
		Temperature: c.Temperature,
	}
	if c.ThinkingBudget > 0 {
		wireReq.Thinking = &thinkingParam{Type: "enabled", BudgetTokens: c.ThinkingBudget}
	} else if c.ThinkingDisabled {
		wireReq.Thinking = &thinkingParam{Type: "disabled"}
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
		c.baseURL()+"/v1/messages", bytes.NewReader(body))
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
	var decoded messagesResponse
	if err := json.Unmarshal(raw, &decoded); err != nil {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "decode response", Err: err}
	}
	if len(decoded.Content) == 0 {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "response has no content blocks"}
	}
	var text strings.Builder
	for _, block := range decoded.Content {
		if block.Type == "text" {
			text.WriteString(block.Text)
		}
	}
	if text.Len() == 0 {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "response has no text content"}
	}
	return &mimo.Result{
		Content: text.String(),
		Model:   decoded.Model,
		Usage: mimo.Usage{
			PromptTokens:     decoded.Usage.InputTokens,
			CompletionTokens: decoded.Usage.OutputTokens,
			TotalTokens:      decoded.Usage.InputTokens + decoded.Usage.OutputTokens,
			PromptTokensDetails: &mimo.PromptTokensDetails{
				CachedTokens: decoded.Usage.CacheReadInputTokens,
			},
		},
	}, nil
}

type modelsResponse struct {
	Data []struct {
		ID string `json:"id"`
	} `json:"data"`
}

// Models lists the models available at GET {BaseURL}/v1/models.
func (c *Client) Models(ctx context.Context) ([]mimo.Model, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, c.baseURL()+"/v1/models", nil)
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
	models := make([]mimo.Model, 0, len(decoded.Data))
	for _, entry := range decoded.Data {
		models = append(models, mimo.Model{ID: entry.ID})
	}
	return models, nil
}

// PanelTransport returns the HTTP transport panel clients
// use: a clone of the default transport with keep-alives
// disabled, mirroring mimo.PanelTransport. Every panel call
// gets a fresh connection, so one dead stream can hurt only
// its own call, which the caller's transport retry then
// covers. It exists here so cmd/workbench can build an
// Anthropic panel client without importing net/http
// transport internals at the call site.
func PanelTransport() *http.Transport {
	tr := http.DefaultTransport.(*http.Transport).Clone()
	tr.DisableKeepAlives = true
	return tr
}
