// Package mimo is the Xiaomi MiMo client seam for the Critic Workbench.
//
// It talks to an OpenAI-compatible HTTP API using only the standard
// library. The base URL and the model ID are configuration, never
// compiled-in logic elsewhere in the program. The API key is sent only
// in the Authorization header: it is never written to a log, and it is
// scrubbed from any error string this package returns, including error
// bodies echoed back by a server.
package mimo

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"strings"
	"sync"
	"time"
)

// ImageURLPart holds a base64 data URI or image URL for multimodal
// vision messages.
type ImageURLPart struct {
	URL string `json:"url"`
}

// ContentPart is one part of a multimodal chat message (text or
// image_url).
type ContentPart struct {
	Type     string        `json:"type"`
	Text     string        `json:"text,omitempty"`
	ImageURL *ImageURLPart `json:"image_url,omitempty"`
}

// Message is one chat message in an OpenAI-compatible request.
// When Parts is empty, it marshals as a plain string content field;
// when Parts is populated, it marshals as an OpenAI content array.
type Message struct {
	Role    string        `json:"role"`
	Content string        `json:"content"`
	Parts   []ContentPart `json:"-"`
}

// MarshalJSON encodes plain-text messages as {"role":...,"content":"..."}
// and multimodal messages as {"role":...,"content":[...]}.
func (m Message) MarshalJSON() ([]byte, error) {
	if len(m.Parts) == 0 {
		return json.Marshal(struct {
			Role    string `json:"role"`
			Content string `json:"content"`
		}{Role: m.Role, Content: m.Content})
	}
	return json.Marshal(struct {
		Role    string        `json:"role"`
		Content []ContentPart `json:"content"`
	}{Role: m.Role, Content: m.Parts})
}

// Usage is the token accounting returned by the API.
type Usage struct {
	PromptTokens     int `json:"prompt_tokens"`
	CompletionTokens int `json:"completion_tokens"`
	TotalTokens      int `json:"total_tokens"`
	// PromptTokensDetails carries the provider's prompt
	// token breakdown when it sends one; CachedTokens is
	// how much of the prompt was served from the provider
	// prefix cache instead of being processed fresh (TODO
	// T-H.26 pattern 6: cached-token accounting per call).
	PromptTokensDetails *PromptTokensDetails `json:"prompt_tokens_details,omitempty"`
}

// PromptTokensDetails is the usage block's prompt breakdown.
type PromptTokensDetails struct {
	CachedTokens int `json:"cached_tokens"`
}

// CachedInputTokens returns how many of this call's input
// tokens the provider served from its prefix cache: the
// number that makes prompt-prefix stability measurable.
// Zero when the provider reported no breakdown, which is
// indistinguishable from a cold cache on the wire and is
// recorded as zero honestly.
func (u Usage) CachedInputTokens() int {
	if u.PromptTokensDetails == nil {
		return 0
	}
	return u.PromptTokensDetails.CachedTokens
}

// Timings is the server's own per-call clock, returned by
// llama.cpp-shaped servers in the completion response's
// timings block: how long the prompt took to process and
// how fast the answer was generated, measured on the
// server side. PromptPerSecond and PredictedPerSecond are
// the two rates; the millisecond and token fields ride
// along for the record. Hosted APIs do not send the block
// at all, so a nil Timings on a Result means the server
// reported nothing, never that the rates were zero.
type Timings struct {
	PromptTokens       int     `json:"prompt_n"`
	PromptMs           float64 `json:"prompt_ms"`
	PromptPerSecond    float64 `json:"prompt_per_second"`
	PredictedTokens    int     `json:"predicted_n"`
	PredictedMs        float64 `json:"predicted_ms"`
	PredictedPerSecond float64 `json:"predicted_per_second"`
}

// GenerationTokPerSec returns the server's measured
// generation rate for this call, and whether the server
// reported one at all. Generation only: the rate excludes
// prompt processing, which is exactly the separation a
// caller timing the whole request cannot make.
func (t *Timings) GenerationTokPerSec() (float64, bool) {
	if t == nil || t.PredictedPerSecond <= 0 {
		return 0, false
	}
	return t.PredictedPerSecond, true
}

// Result is the outcome of one chat completion call.
type Result struct {
	Content string
	Model   string
	Usage   Usage
	// FinishReason is the provider's stop reason for the first
	// choice ("stop", "length", ...). "length" means the answer
	// was cut off at the token ceiling, so its content is a
	// truncated reply, not a complete one.
	FinishReason string
	// Timings is the server's own per-call clock when the
	// server sends one (llama.cpp-shaped servers do);
	// nil when it does not.
	Timings *Timings
}

// Model is one entry from the models list endpoint.
type Model struct {
	ID string `json:"id"`
}

// API is the behaviour the rest of the workbench depends on. Client is
// the real implementation and Fake is the test implementation.
type API interface {
	Chat(ctx context.Context, messages []Message) (*Result, error)
	Models(ctx context.Context) ([]Model, error)
}

// APIError is the typed error returned for a non-2xx API response or a
// transport failure. StatusCode is 0 for a transport failure.
type APIError struct {
	StatusCode int
	Message    string
	Err        error
}

func (e *APIError) Error() string {
	// The wrapped cause rides the message (TODO T-H.17a):
	// "status 200: read response" alone hid for a week
	// whether the cut was a timeout, a reset, or a truncated
	// stream. Callers that log err.Error() now always carry
	// the cause; the key is never in an error (scrubbed at
	// the wrap sites).
	if e.Err != nil {
		if e.StatusCode > 0 {
			return fmt.Sprintf("mimo: api error status %d: %s: %v", e.StatusCode, e.Message, e.Err)
		}
		return fmt.Sprintf("mimo: request failed: %s: %v", e.Message, e.Err)
	}
	if e.StatusCode > 0 {
		return fmt.Sprintf("mimo: api error status %d: %s", e.StatusCode, e.Message)
	}
	return fmt.Sprintf("mimo: request failed: %s", e.Message)
}

// QuotaExhausted reports whether the failure is the provider
// saying the account's quota is spent: a 402, or a 429 whose
// body says "quota exhausted" (the Token Plan endpoint's
// shape for a spent credit window, seen live 2026-11-08 and
// again 2026-11-09). The check is case-insensitive and reads
// only the provider's message text; it never matches a bare
// rate-limit 429, which carries rate wording instead.
func QuotaExhausted(err error) bool {
	var apiErr *APIError
	if !errors.As(err, &apiErr) {
		return false
	}
	if apiErr.StatusCode == 402 {
		return true
	}
	return apiErr.StatusCode == 429 &&
		strings.Contains(strings.ToLower(apiErr.Message), "quota exhausted")
}

// CapacityClass reports whether a failure is a capacity
// refusal: the provider is out of quota or overloaded
// rather than the request being wrong (TODO T-H.26
// pattern 4). The class is HTTP 429 (rate limit or the
// Token Plan quota shape), 503, 529, and every quota
// refusal QuotaExhausted recognizes, including the 402
// pay-as-you-go shape. Auth failures and other 4xx are
// NOT capacity: falling back would send the same bad
// request to the fallback route.
func CapacityClass(err error) bool {
	if err == nil {
		return false
	}
	if QuotaExhausted(err) {
		return true
	}
	var apiErr *APIError
	if !errors.As(err, &apiErr) {
		return false
	}
	switch apiErr.StatusCode {
	case 429, 503, 529:
		return true
	}
	return false
}

// Retryable reports whether a failed call is worth a fresh
// attempt (TODO T-H.17a, the gajae-code split): transport
// failures, body read and decode failures on a 2xx reply,
// timeouts, rate-limit 429s, and 5xx are transient; auth,
// quota, and other 4xx answers are permanent and fail fast,
// because replaying them only burns time and money. One 429
// shape is NOT a rate limit: the Token Plan endpoint also
// answers 429 with the body "quota exhausted" when the
// plan's credit window is spent, and the Spades split round
// (2026-11-08) named that shape plainly. Quota exhaustion is
// quota, like 402, so it classifies permanent through
// QuotaExhausted below; a bare rate-limit 429 (a burst over a
// per-minute cap) stays transient.
func Retryable(err error) bool {
	if err == nil {
		return false
	}
	if IsTimeout(err) {
		return true
	}
	if QuotaExhausted(err) {
		return false
	}
	var apiErr *APIError
	if errors.As(err, &apiErr) {
		switch {
		case apiErr.StatusCode == 0:
			return true // transport failure: no reply ever arrived
		case apiErr.StatusCode == 429 || apiErr.StatusCode >= 500:
			return true
		case apiErr.Message == "read response" || apiErr.Message == "decode response":
			return true // the reply started; the stream broke
		default:
			return false
		}
	}
	// Errors the panel wraps around a failed call (the
	// section and critic context in the message) keep the
	// APIError reachable through the chain above when one
	// exists; a bare transport cause wrapped the same way
	// is recognized by its deadline shape and by the
	// wrapped APIError check having already run.
	if IsTimeout(err) {
		return true
	}
	return false
}

// Unwrap returns the underlying transport error, if any.
func (e *APIError) Unwrap() error { return e.Err }

// IsTimeout reports whether err is a per-request timeout: the
// HTTP client's deadline cutting a call short, in headers or
// mid-body. It exists so callers can word a timeout plainly
// ("the model did not answer in time") instead of surfacing the
// transport error. The 2026-11-01 panel failure taught the need:
// with the fetch timeout wired onto the panel client, every
// critic surfaced as "api error status 200: read response",
// which reads like a server fault and is really a clock.
func IsTimeout(err error) bool {
	if err == nil {
		return false
	}
	var netErr net.Error
	if errors.As(err, &netErr) && netErr.Timeout() {
		return true
	}
	if errors.Is(err, context.DeadlineExceeded) {
		return true
	}
	return strings.Contains(err.Error(), "Client.Timeout")
}

// IsTransport reports whether err is a transport failure:
// the call never received a usable HTTP answer because the
// connection itself failed (refused, reset, a name that
// does not resolve, a reply cut off at the socket level).
// It is the classifier the local judge route's failure
// kind reads (reliability fix, 2026-12-05): a stopped or
// unreachable endpoint is a transport failure, never a
// quota event, whatever the error text says. Timeouts are
// NOT transport here: IsTimeout owns that class and
// callers check both. A caller cancel is NOT transport
// either (gate fix round 1, 2026-12-05): Chat wraps a
// call whose context the caller cancelled into the same
// status-0 APIError shape as a dead endpoint, with
// context.Canceled as the cause, and a stop the caller
// caused must never classify as the endpoint failing. The
// shape Chat produces for a transport failure is an
// APIError with status 0 (no reply ever arrived) whose
// Err chain holds the net cause; a bare net cause wrapped
// by a caller classifies the same way, as does a mid-body
// cut whose reply had started.
func IsTransport(err error) bool {
	if err == nil || IsTimeout(err) || errors.Is(err, context.Canceled) {
		return false
	}
	var opErr *net.OpError
	if errors.As(err, &opErr) {
		return true
	}
	var dnsErr *net.DNSError
	if errors.As(err, &dnsErr) {
		return true
	}
	if errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
		return true
	}
	var apiErr *APIError
	if errors.As(err, &apiErr) && apiErr.StatusCode == 0 && apiErr.Err != nil {
		return true
	}
	return false
}

// unwrapURLError peels the url.Error and http transport
// wrappers off a failed request so APIError.Err holds the
// bare cause (a closed connection, a reset, a deadline)
// instead of the request line repeated twice, which is how
// the live log printed it. The scrubbed Message keeps the
// full text for humans; the chain keeps the kind for the
// retry classifier.
func unwrapURLError(err error) error {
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

// PanelTransport returns the HTTP transport the panel
// client uses (TODO T-H.17a, second and third lessons):
// concurrency 1 and HTTP/2 ON.
//
// Second lesson: the MiMo gateway's HTTP/2 streams die
// mid-body under panel load (INTERNAL_ERROR resets), which
// first suggested forcing HTTP/1.1. That was wrong: the
// gateway answers HTTP/1.1 requests with raw HTTP/2 frames
// anyway ("malformed HTTP response" carrying a SETTINGS
// frame, observed live), so HTTP/1.1 is not a real option.
//
// Third lesson (the actual root cause of the cross-critic
// damage): net/http multiplexes concurrent requests from
// one client onto ONE shared HTTP/2 connection by default,
// so one reset stream poisons the pooled connection for
// the next requests too. Panel calls run strictly one at a
// time per run (PanelConcurrency 1), and each critic call
// is an independent request in any case, so the client
// disables keep-alives: every call gets a fresh connection
// and a dead stream can hurt only its own call, which the
// transport retry then covers.
func PanelTransport() *http.Transport {
	tr := http.DefaultTransport.(*http.Transport).Clone()
	tr.DisableKeepAlives = true
	return tr
}

// ResponseFormatJSONObject is the response_format type that
// asks the provider for a JSON object reply. It is the only
// structured format Xiaomi's direct MiMo endpoint accepts:
// json_schema is refused there (verified against Xiaomi's API
// documentation, 2026-11-08), so callers that need a schema
// validate the JSON object strictly on their side instead.
const ResponseFormatJSONObject = "json_object"

// Thinking mode values for the request's thinking field
// (Xiaomi MiMo deep thinking control, verified against
// Xiaomi's API documentation 2026-11-08): the request body
// carries thinking {"type": "enabled"} or {"type":
// "disabled"} at the top level. Both panel models
// (mimo-v2.6-pro and mimo-v2.6-flash) default to enabled
// when the field is omitted. Provider fact that shapes the
// panel's numbers: while thinking is enabled the provider
// forces temperature 1.0 and top_p 0.95 regardless of what
// is sent, so the configured temperature only truly applies
// with thinking disabled.
const (
	ThinkingEnabled  = "enabled"
	ThinkingDisabled = "disabled"
)

// Client is the real MiMo HTTP client.
type Client struct {
	BaseURL    string
	APIKey     string
	Model      string
	HTTPClient *http.Client

	// Temperature, when non-nil, is sent as the request
	// temperature exactly as pointed to. Nil omits the field
	// and leaves the provider default in force. The panel
	// runner always sets it from configuration (default 0.1,
	// CRITIC_MIMO_TEMPERATURE): the lock is that panel calls
	// never ride the provider's unrecorded default, so the
	// value in force is the value in the config, auditable
	// and reproducible.
	Temperature *float64

	// ResponseFormatType, when non-empty, is sent as
	// response_format {"type": <value>}. Empty omits the
	// field. Panel calls set it to ResponseFormatJSONObject.
	ResponseFormatType string

	// ThinkingType, when non-empty, is sent as thinking
	// {"type": <value>} (ThinkingEnabled or
	// ThinkingDisabled). Empty omits the field and leaves
	// the provider default in force (enabled on the panel
	// models). Panel calls always set it from the run's
	// resolved thinking setting, so the mode on the wire is
	// the mode on the run record, never an unrecorded
	// default.
	ThinkingType string

	// ReasoningEffort, when non-empty, is sent as
	// reasoning_effort (an effort tier: none, low, medium,
	// high) for OpenAI-shaped providers whose reasoning
	// dialect is effort tiers (TODO T-H.26 pattern 5). The
	// reasoning resolver in internal/provider decides the
	// value from the run's thinking choice; the client only
	// carries it. Empty omits the field.
	ReasoningEffort string

	// ChatTemplateKwargs, when non-empty, is sent as
	// chat_template_kwargs: a llama.cpp server passes the
	// map to the model's chat template, which is where the
	// Qwen family's enable_thinking switch lives (release
	// 1.13.0). The workbench sets it only on local judge
	// route clients for a Qwen-family model; hosted
	// providers never see it from this client unless a
	// caller sets it deliberately. Empty omits the field.
	ChatTemplateKwargs map[string]any

	// MaxTokens, when positive, is sent as max_tokens: an
	// output ceiling the panel sets on every call (default
	// DefaultMaxTokens in NewClient). Small local models
	// ramble without one: a findings reply that never closes
	// its JSON burns the whole context and the critic fails
	// on a parse error an hour in. Zero omits the field.
	MaxTokens int

	// ExtraHeaders, when non-nil, are set on every request
	// after the default headers, so a caller can add or
	// replace a header for a provider that needs one: Azure
	// OpenAI takes its key in an api-key header, GitHub
	// Copilot requires a Copilot-Integration-Id header. Nil
	// (the default) sends nothing extra, which is the
	// behavior every existing caller relies on.
	ExtraHeaders map[string]string

	// ExtraQuery, when non-nil, is merged into every
	// request's query string: Azure OpenAI requires an
	// api-version parameter on every call. Nil (the default)
	// adds nothing.
	ExtraQuery map[string]string

	// SkipBearerAuth keeps the client from sending the API
	// key as an Authorization Bearer token even when a key
	// is set, for providers that authenticate through an
	// ExtraHeaders entry instead (Azure OpenAI's api-key
	// header). The default false keeps the Bearer behavior
	// every existing caller relies on.
	SkipBearerAuth bool
}

var _ API = (*Client)(nil)

// NewClient builds a Client with a default HTTP client and timeout.
// The timeout is a default only; callers may replace HTTPClient.
// DefaultMaxTokens is the output ceiling NewClient installs:
// large enough for a full findings array on a section, small
// enough that a rambling reply ends in seconds, not hours.
const DefaultMaxTokens = 8192

func NewClient(baseURL, apiKey, model string) *Client {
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

// scrub removes every occurrence of the API key from s.
func (c *Client) scrub(s string) string {
	if c.APIKey == "" {
		return s
	}
	return strings.ReplaceAll(s, c.APIKey, "[redacted]")
}

// applyHeaders sets the auth header (unless SkipBearerAuth
// says the key rides an extra header instead) and then any
// ExtraHeaders, so an extra header can replace a default.
func (c *Client) applyHeaders(req *http.Request) {
	if c.APIKey != "" && !c.SkipBearerAuth {
		req.Header.Set("Authorization", "Bearer "+c.APIKey)
	}
	for name, value := range c.ExtraHeaders {
		req.Header.Set(name, value)
	}
}

// withQuery merges ExtraQuery into a request URL. With no
// extra query (the default) the URL passes through unchanged.
func (c *Client) withQuery(raw string) string {
	if len(c.ExtraQuery) == 0 {
		return raw
	}
	u, err := url.Parse(raw)
	if err != nil {
		return raw
	}
	q := u.Query()
	for name, value := range c.ExtraQuery {
		q.Set(name, value)
	}
	u.RawQuery = q.Encode()
	return u.String()
}

type responseFormat struct {
	Type string `json:"type"`
}

type thinkingParam struct {
	Type string `json:"type"`
}

type chatRequest struct {
	Model              string          `json:"model"`
	Messages           []Message       `json:"messages"`
	Temperature        *float64        `json:"temperature,omitempty"`
	MaxTokens          int             `json:"max_tokens,omitempty"`
	ResponseFormat     *responseFormat `json:"response_format,omitempty"`
	Thinking           *thinkingParam  `json:"thinking,omitempty"`
	ReasoningEffort    string          `json:"reasoning_effort,omitempty"`
	ChatTemplateKwargs map[string]any  `json:"chat_template_kwargs,omitempty"`
}

type chatResponse struct {
	Model   string `json:"model"`
	Choices []struct {
		Message      Message `json:"message"`
		FinishReason string  `json:"finish_reason"`
	} `json:"choices"`
	Usage   Usage    `json:"usage"`
	Timings *Timings `json:"timings,omitempty"`
}

// Chat sends messages to POST {BaseURL}/chat/completions and returns
// the first choice content plus the token usage.
func (c *Client) Chat(ctx context.Context, messages []Message) (*Result, error) {
	if c.BaseURL == "" {
		return nil, &APIError{Message: "base URL is empty"}
	}
	if c.Model == "" {
		return nil, &APIError{Message: "model is empty"}
	}
	if len(messages) == 0 {
		return nil, &APIError{Message: "no messages supplied"}
	}
	wireReq := chatRequest{Model: c.Model, Messages: messages, Temperature: c.Temperature, MaxTokens: c.MaxTokens}
	if c.ResponseFormatType != "" {
		wireReq.ResponseFormat = &responseFormat{Type: c.ResponseFormatType}
	}
	if c.ThinkingType != "" {
		wireReq.Thinking = &thinkingParam{Type: c.ThinkingType}
	}
	if c.ReasoningEffort != "" {
		wireReq.ReasoningEffort = c.ReasoningEffort
	}
	if len(c.ChatTemplateKwargs) > 0 {
		wireReq.ChatTemplateKwargs = c.ChatTemplateKwargs
	}
	body, err := json.Marshal(wireReq)
	if err != nil {
		return nil, &APIError{Message: "encode request", Err: err}
	}
	// GetBody is set so the transport can replay the request
	// on a fresh connection: without it, net/http refuses to
	// reuse a request whose connection died mid-flight and
	// the retry classifier never gets its chance (the client
	// returns "use of closed network connection" unwrapped
	// as a permanent-looking failure; observed live on the
	// T-H.17 proof resume, 2026-11-08).
	req, err := http.NewRequestWithContext(ctx, http.MethodPost,
		c.withQuery(c.BaseURL+"/chat/completions"), bytes.NewReader(body))
	if err == nil {
		req.GetBody = func() (io.ReadCloser, error) {
			return io.NopCloser(bytes.NewReader(body)), nil
		}
	}
	if err != nil {
		return nil, &APIError{Message: "build request", Err: err}
	}
	req.Header.Set("Content-Type", "application/json")
	c.applyHeaders(req)
	resp, err := c.httpClient().Do(req)
	if err != nil {
		return nil, &APIError{Message: c.scrub(err.Error()), Err: unwrapURLError(err)}
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if err != nil {
		return nil, &APIError{StatusCode: resp.StatusCode, Message: "read response", Err: err}
	}
	if resp.StatusCode < 200 || resp.StatusCode > 299 {
		return nil, &APIError{
			StatusCode: resp.StatusCode,
			Message:    c.scrub(strings.TrimSpace(string(raw))),
		}
	}
	var decoded chatResponse
	if err := json.Unmarshal(raw, &decoded); err != nil {
		return nil, &APIError{StatusCode: resp.StatusCode, Message: "decode response", Err: err}
	}
	if len(decoded.Choices) == 0 {
		return nil, &APIError{StatusCode: resp.StatusCode, Message: "response has no choices"}
	}
	return &Result{
		Content:      decoded.Choices[0].Message.Content,
		Model:        decoded.Model,
		Usage:        decoded.Usage,
		FinishReason: decoded.Choices[0].FinishReason,
		Timings:      decoded.Timings,
	}, nil
}

type modelsResponse struct {
	Data []Model `json:"data"`
}

// Models lists the models available at GET {BaseURL}/models.
func (c *Client) Models(ctx context.Context) ([]Model, error) {
	if c.BaseURL == "" {
		return nil, &APIError{Message: "base URL is empty"}
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, c.withQuery(c.BaseURL+"/models"), nil)
	if err != nil {
		return nil, &APIError{Message: "build request", Err: err}
	}
	c.applyHeaders(req)
	resp, err := c.httpClient().Do(req)
	if err != nil {
		return nil, &APIError{Message: c.scrub(err.Error()), Err: err}
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if err != nil {
		return nil, &APIError{StatusCode: resp.StatusCode, Message: "read response", Err: err}
	}
	if resp.StatusCode < 200 || resp.StatusCode > 299 {
		return nil, &APIError{
			StatusCode: resp.StatusCode,
			Message:    c.scrub(strings.TrimSpace(string(raw))),
		}
	}
	var decoded modelsResponse
	if err := json.Unmarshal(raw, &decoded); err != nil {
		return nil, &APIError{StatusCode: resp.StatusCode, Message: "decode response", Err: err}
	}
	return decoded.Data, nil
}

// Fake is a canned API implementation for tests in other packages.
// It records calls and never touches the network.
type Fake struct {
	mu           sync.Mutex
	Content      string
	Model        string
	Usage        Usage
	ModelsResult []Model
	Err          error
	Calls        int
	LastMessages []Message
}

var _ API = (*Fake)(nil)

// Chat returns the canned result, or the canned error.
func (f *Fake) Chat(_ context.Context, messages []Message) (*Result, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.Calls++
	f.LastMessages = append([]Message(nil), messages...)
	if f.Err != nil {
		return nil, f.Err
	}
	return &Result{Content: f.Content, Model: f.Model, Usage: f.Usage}, nil
}

// Models returns the canned model list, or the canned error.
func (f *Fake) Models(_ context.Context) ([]Model, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.Calls++
	if f.Err != nil {
		return nil, f.Err
	}
	return append([]Model(nil), f.ModelsResult...), nil
}
