// Package bedrock is the Amazon Bedrock client seam for the
// Critic Workbench.
//
// It implements mimo.API, so a Client can stand in for
// *mimo.Client anywhere the panel takes the interface. It
// talks to the Bedrock Runtime Converse API using only the
// standard library, including the AWS Signature Version 4
// request signing (crypto/hmac, crypto/sha256), which AWS
// requires on every call.
//
// The stored key packs the AWS credentials in one string,
// because the workbench stores exactly one provider key per
// account:
//
//	accessKeyID|secretAccessKey|region
//
// for example "AKIA...|wJalr...|us-east-1". The region picks
// the endpoint: POST
// https://bedrock-runtime.{region}.amazonaws.com/model/{model}/converse.
// The region is validated strictly against the AWS region
// shape at parse (ValidRegion): it is interpolated into the
// host, so a region carrying URL authority characters would
// steer the endpoint away from AWS, and any other shape is
// refused before a request is built.
// A profile's base_url is ignored for Bedrock; the endpoint
// is built from the region, never from configuration the user
// pasted. Neither credential part is ever written to a log,
// and both are scrubbed from any error string this package
// returns, including error bodies echoed back by a server.
//
// The wire shape differs from the OpenAI-compatible shape
// mimo speaks, and the differences live entirely inside this
// package: the system prompt travels as a system array of
// text blocks, messages carry content block arrays, sampling
// settings ride an inferenceConfig, and usage arrives as
// inputTokens and outputTokens. Bedrock takes no
// response_format field on Converse; structured findings
// JSON is enforced workbench-side by the strict parser plus
// a fresh retry, exactly as for the other non-MiMo shapes.
//
// Error classification: this package adds none of its own.
// mimo.Retryable's status rules classify Bedrock failures
// the same way they classify MiMo ones (429 throttling and
// 5xx transient, other 4xx permanent).
package bedrock

import (
	"bytes"
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"io"
	"net"
	"net/http"
	"net/url"
	"regexp"
	"strings"
	"time"

	"criticworkbench/internal/mimo"
)

// DefaultMaxTokens is the maxTokens value NewClient
// installs: room for a full findings reply from a panel
// critic, small enough that a rambling reply ends quickly.
const DefaultMaxTokens = 8192

// signingService is the AWS service name in the credential
// scope. Bedrock Runtime signs under the "bedrock" service
// name even though its host is bedrock-runtime.
const signingService = "bedrock"

// Client is the real Bedrock HTTP client. It mirrors the
// shape of mimo.Client so provider choice stays a
// construction detail.
type Client struct {
	// BaseURL is an endpoint override seam, used by tests to
	// stand a local server in for AWS. Empty (the normal
	// case) builds the endpoint from the region packed in
	// the key: https://bedrock-runtime.{region}.amazonaws.com.
	BaseURL string
	// APIKey carries the packed credentials:
	// accessKeyID|secretAccessKey|region.
	APIKey     string
	Model      string
	HTTPClient *http.Client

	// Temperature, when non-nil, is sent in the request's
	// inferenceConfig exactly as pointed to. Nil omits the
	// field and leaves the provider default in force. The
	// panel runner sets it from configuration whenever the
	// locked temperature applies to the chosen provider, so
	// the value in force is the value in the config,
	// auditable and reproducible.
	Temperature *float64

	// MaxTokens is sent as maxTokens in the inferenceConfig.
	// NewClient installs DefaultMaxTokens; a value at or
	// below zero falls back to that default at call time.
	MaxTokens int

	// Now is the signing clock seam for tests; nil means
	// time.Now. Signature Version 4 signs the request time,
	// so a fixed clock makes a signature reproducible.
	Now func() time.Time
}

var _ mimo.API = (*Client)(nil)

// NewClient builds a Client with a default HTTP client and
// timeout. The timeout is a default only; callers may replace
// HTTPClient.
func NewClient(apiKey, model string) *Client {
	return &Client{
		APIKey: apiKey,
		Model:  model,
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

func (c *Client) maxTokens() int {
	if c.MaxTokens > 0 {
		return c.MaxTokens
	}
	return DefaultMaxTokens
}

func (c *Client) now() time.Time {
	if c.Now != nil {
		return c.Now()
	}
	return time.Now()
}

// credentials is one parsed packed key.
type credentials struct {
	accessKey string
	secret    string
	region    string
}

// regionPattern is the AWS region shape: a short lowercase
// area prefix, one or more dash-separated name parts, and a
// trailing dash and number (us-east-1, eu-central-1,
// ap-southeast-2, us-gov-west-1, cn-northwest-1). The prefix
// runs two to four letters because the AWS European Sovereign
// Cloud partition names its region eusc-de-east-1, whose
// prefix is four letters; a two-letter-only pattern refused
// that real region (security gate round 2, 2026-12-04). The
// region is interpolated into the endpoint host, so anything
// outside this shape (an "@", a "/", a ":", a port, a dot, an
// uppercase letter, a full URL) could steer the URL authority
// away from amazonaws.com; parseCredentials refuses it
// outright (security gate round, 2026-12-04).
var regionPattern = regexp.MustCompile(`^[a-z]{2,4}(-[a-z]+)+-[0-9]+$`)

// ValidRegion reports whether s is a well-formed AWS region
// name, safe to interpolate into the Bedrock endpoint host.
func ValidRegion(s string) bool {
	return regionPattern.MatchString(s)
}

// parseCredentials splits the packed key. The error names the
// expected shape only; it never carries any part of the key.
func parseCredentials(packed string) (credentials, error) {
	parts := strings.Split(packed, "|")
	if len(parts) != 3 {
		return credentials{}, errors.New("bedrock: the stored key must pack the AWS credentials as accessKeyID|secretAccessKey|region")
	}
	creds := credentials{
		accessKey: strings.TrimSpace(parts[0]),
		secret:    strings.TrimSpace(parts[1]),
		region:    strings.TrimSpace(parts[2]),
	}
	if creds.accessKey == "" || creds.secret == "" || creds.region == "" {
		return credentials{}, errors.New("bedrock: the stored key must pack the AWS credentials as accessKeyID|secretAccessKey|region, with no empty part")
	}
	if !ValidRegion(creds.region) {
		return credentials{}, errors.New("bedrock: the region in the stored key is not a valid AWS region")
	}
	return creds, nil
}

// scrub removes the access key ID and the secret access key
// from s. The region is not a secret and is left alone.
func (c *Client) scrub(s string) string {
	creds, err := parseCredentials(c.APIKey)
	if err != nil {
		return s
	}
	s = strings.ReplaceAll(s, creds.accessKey, "[redacted]")
	s = strings.ReplaceAll(s, creds.secret, "[redacted]")
	return s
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

// EndpointForKey returns the endpoint root a packed key
// addresses, "https://bedrock-runtime.{region}.amazonaws.com",
// or the parse refusal for a malformed key. It exists so the
// workbench's endpoint guard can see the real host a bedrock
// route dials: a bedrock profile's base_url is never used, so
// guarding the base_url alone would guard an address no call
// ever touches (security gate round, 2026-12-04).
func EndpointForKey(packed string) (string, error) {
	creds, err := parseCredentials(packed)
	if err != nil {
		return "", err
	}
	return "https://bedrock-runtime." + creds.region + ".amazonaws.com", nil
}

// endpoint returns the Converse URL for the model: the
// override root when one is set, else the region's runtime
// host.
func (c *Client) endpoint(creds credentials) string {
	root := strings.TrimRight(c.BaseURL, "/")
	if root == "" {
		root = "https://bedrock-runtime." + creds.region + ".amazonaws.com"
	}
	return root + "/model/" + url.PathEscape(c.Model) + "/converse"
}

func sha256Hex(data []byte) string {
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:])
}

func hmacSHA256(key, data []byte) []byte {
	h := hmac.New(sha256.New, key)
	h.Write(data)
	return h.Sum(nil)
}

// sign applies an AWS Signature Version 4 signature to req
// for the given body, following the documented algorithm:
// build the canonical request from the method, path, and the
// signed headers (content-type, host, x-amz-date), hash it
// into the string to sign under the day's credential scope,
// derive the signing key from the secret through the date,
// region, and service, and set the Authorization header.
func (c *Client) sign(req *http.Request, body []byte, creds credentials) {
	now := c.now().UTC()
	amzDate := now.Format("20060102T150405Z")
	dateStamp := now.Format("20060102")

	signedHeaders := "content-type;host;x-amz-date"
	canonicalHeaders := "content-type:application/json\n" +
		"host:" + req.URL.Host + "\n" +
		"x-amz-date:" + amzDate + "\n"
	canonicalRequest := strings.Join([]string{
		http.MethodPost,
		req.URL.EscapedPath(),
		"",
		canonicalHeaders,
		signedHeaders,
		sha256Hex(body),
	}, "\n")

	scope := dateStamp + "/" + creds.region + "/" + signingService + "/aws4_request"
	stringToSign := strings.Join([]string{
		"AWS4-HMAC-SHA256",
		amzDate,
		scope,
		sha256Hex([]byte(canonicalRequest)),
	}, "\n")

	kDate := hmacSHA256([]byte("AWS4"+creds.secret), []byte(dateStamp))
	kRegion := hmacSHA256(kDate, []byte(creds.region))
	kService := hmacSHA256(kRegion, []byte(signingService))
	kSigning := hmacSHA256(kService, []byte("aws4_request"))
	signature := hex.EncodeToString(hmacSHA256(kSigning, []byte(stringToSign)))

	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("X-Amz-Date", amzDate)
	req.Header.Set("Authorization", "AWS4-HMAC-SHA256 Credential="+creds.accessKey+"/"+scope+
		", SignedHeaders="+signedHeaders+", Signature="+signature)
}

type textBlock struct {
	Text string `json:"text"`
}

type messageParam struct {
	Role    string      `json:"role"`
	Content []textBlock `json:"content"`
}

type inferenceConfig struct {
	Temperature *float64 `json:"temperature,omitempty"`
	MaxTokens   int      `json:"maxTokens,omitempty"`
}

type converseRequest struct {
	System          []textBlock      `json:"system,omitempty"`
	Messages        []messageParam   `json:"messages"`
	InferenceConfig *inferenceConfig `json:"inferenceConfig,omitempty"`
}

type converseResponse struct {
	Output struct {
		Message struct {
			Role    string      `json:"role"`
			Content []textBlock `json:"content"`
		} `json:"message"`
	} `json:"output"`
	Usage struct {
		InputTokens  int `json:"inputTokens"`
		OutputTokens int `json:"outputTokens"`
		TotalTokens  int `json:"totalTokens"`
	} `json:"usage"`
	StopReason string `json:"stopReason"`
}

// splitMessages divides mimo-shaped messages into Bedrock's
// two channels: the system array and the messages. Every
// system-role message becomes one system text block, in
// order. The remaining messages keep their order; the
// assistant role survives as assistant and every other role
// maps to user, because the conversation channel knows only
// those two roles.
func splitMessages(messages []mimo.Message) ([]textBlock, []messageParam) {
	var system []textBlock
	var convo []messageParam
	for _, m := range messages {
		switch m.Role {
		case "system":
			system = append(system, textBlock{Text: m.Content})
		case "assistant":
			convo = append(convo, messageParam{Role: "assistant", Content: []textBlock{{Text: m.Content}}})
		default:
			convo = append(convo, messageParam{Role: "user", Content: []textBlock{{Text: m.Content}}})
		}
	}
	return system, convo
}

// finishReason maps Bedrock's stop reasons onto the values
// the panel records: max_tokens means the reply was cut off
// at the token ceiling, which mimo.Result calls "length";
// every other reason passes through (end_turn already
// matches the shape the panel tolerates).
func finishReason(raw string) string {
	if raw == "max_tokens" {
		return "length"
	}
	return raw
}

// Chat sends messages to the Converse endpoint for the
// client's model and returns the reply's text blocks plus
// the token usage.
func (c *Client) Chat(ctx context.Context, messages []mimo.Message) (*mimo.Result, error) {
	if c.Model == "" {
		return nil, &mimo.APIError{Message: "model is empty"}
	}
	if len(messages) == 0 {
		return nil, &mimo.APIError{Message: "no messages supplied"}
	}
	creds, err := parseCredentials(c.APIKey)
	if err != nil {
		return nil, &mimo.APIError{Message: err.Error()}
	}
	system, convo := splitMessages(messages)
	if len(convo) == 0 {
		return nil, &mimo.APIError{Message: "messages hold no user or assistant turn"}
	}
	wireReq := converseRequest{
		System:   system,
		Messages: convo,
		InferenceConfig: &inferenceConfig{
			Temperature: c.Temperature,
			MaxTokens:   c.maxTokens(),
		},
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
	// The signature covers the body hash, so a replayed body
	// still matches the signature it carries.
	req, err := http.NewRequestWithContext(ctx, http.MethodPost,
		c.endpoint(creds), bytes.NewReader(body))
	if err != nil {
		return nil, &mimo.APIError{Message: "build request", Err: err}
	}
	req.GetBody = func() (io.ReadCloser, error) {
		return io.NopCloser(bytes.NewReader(body)), nil
	}
	c.sign(req, body, creds)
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
	var decoded converseResponse
	if err := json.Unmarshal(raw, &decoded); err != nil {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "decode response", Err: err}
	}
	var text strings.Builder
	for _, block := range decoded.Output.Message.Content {
		text.WriteString(block.Text)
	}
	if text.Len() == 0 {
		return nil, &mimo.APIError{StatusCode: resp.StatusCode, Message: "response has no text content"}
	}
	total := decoded.Usage.TotalTokens
	if total == 0 {
		total = decoded.Usage.InputTokens + decoded.Usage.OutputTokens
	}
	return &mimo.Result{
		Content: text.String(),
		Model:   c.Model,
		Usage: mimo.Usage{
			PromptTokens:     decoded.Usage.InputTokens,
			CompletionTokens: decoded.Usage.OutputTokens,
			TotalTokens:      total,
		},
		FinishReason: finishReason(decoded.StopReason),
	}, nil
}

// Models is not offered: listing foundation models lives on
// the Bedrock control plane under a different host and
// signing scope, and the panel never lists models. The
// method exists to satisfy mimo.API and refuses plainly.
func (c *Client) Models(_ context.Context) ([]mimo.Model, error) {
	return nil, &mimo.APIError{Message: "bedrock: this client does not list models; name the model ID on the profile"}
}

// PanelTransport returns the HTTP transport panel clients
// use: a clone of the default transport with keep-alives
// disabled, mirroring mimo.PanelTransport. Every panel call
// gets a fresh connection, so one dead stream can hurt only
// its own call, which the caller's transport retry then
// covers. It exists here so cmd/workbench can build a Bedrock
// panel client without importing net/http transport
// internals at the call site.
func PanelTransport() *http.Transport {
	tr := http.DefaultTransport.(*http.Transport).Clone()
	tr.DisableKeepAlives = true
	return tr
}
