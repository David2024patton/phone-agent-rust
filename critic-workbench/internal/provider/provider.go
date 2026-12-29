// Package provider holds one account's model provider profile:
// which provider the account's panel runs through, the endpoint
// and model it names, and whether its critics run one at a time.
//
// The profile itself carries no secret. The API key lives in the
// encrypted secrets store under the user's own scope; this package
// only names the settings (provider, base URL, model, sequential)
// and validates them, so a profile is safe to store, log, and show
// its owner. Resolution to a live client happens in cmd/workbench,
// which owns the secrets store and the client packages.
package provider

import (
	"errors"
	"fmt"
	"net/url"
	"strings"
)

// Provider names. Profile.Server is the absence of a choice: the
// account rides the server's configured route exactly as every
// account did before provider choice existed. The full list
// lives in the catalog (catalog.go); these constants name the
// IDs the Go code switches on.
const (
	Server    = "server"
	MiMo      = "mimo"
	OpenAI    = "openai"
	Anthropic = "anthropic"
	Local     = "local"

	OpenRouter          = "openrouter"
	Google              = "google"
	XAI                 = "xai"
	DeepSeek            = "deepseek"
	Mistral             = "mistral"
	Groq                = "groq"
	Together            = "together"
	Fireworks           = "fireworks"
	Perplexity          = "perplexity"
	Cerebras            = "cerebras"
	SambaNova           = "sambanova"
	Cohere              = "cohere"
	Ollama              = "ollama"
	Vercel              = "vercel"
	Azure               = "azure"
	Bedrock             = "amazon-bedrock"
	GitHubCopilot       = "github-copilot"
	OpenCode            = "opencode"
	OpenCodeGo          = "opencode-go"
	Venice              = "venice"
	AI302               = "302ai"
	Kilo                = "kilo"
	CloudflareWorkersAI = "cloudflare-workers-ai"
	CloudflareAIGateway = "cloudflare-ai-gateway"
	Voyage              = "voyage"
	Jina                = "jina"
	GitLab              = "gitlab"
	DeepInfra           = "deepinfra"
	Nebius              = "nebius"
	Hyperbolic          = "hyperbolic"
	MoonshotAI          = "moonshotai"
	Novita              = "novita"
	SiliconFlow         = "siliconflow"
	ZAI                 = "zai"
	Featherless         = "featherless"
	Nscale              = "nscale"
)

// Default base URLs for the named providers. A profile may carry
// its own base URL to override these (a regional endpoint, a
// proxy, or another OpenAI-compatible host). Local has no default:
// a local model lives at an address only its owner knows.
const (
	DefaultMiMoBaseURL      = "https://api.xiaomimimo.com/v1"
	DefaultOpenAIBaseURL    = "https://api.openai.com/v1"
	DefaultAnthropicBaseURL = "https://api.anthropic.com"
)

// Profile is one account's provider settings, stored as one small
// record and safe to show its owner: it never holds the API key.
type Profile struct {
	// Provider is one of the provider names above.
	Provider string `json:"provider"`
	// BaseURL is the provider endpoint root. For the
	// OpenAI-shaped providers it is the root the chat client
	// appends /chat/completions to; for anthropic it is the
	// root the client appends /v1/messages to. Empty means
	// the catalog default, except for providers that have
	// none (local, the Cloudflare gateways), where it is
	// required. Bedrock ignores it and builds its endpoint
	// from the region packed in its key.
	BaseURL string `json:"base_url"`
	// Model is the provider's model id for this account's
	// panel runs. The catalog says per provider whether it
	// is required; mimo is the standing exception, where an
	// empty model keeps the per-run model choice (the
	// server's panel model or grunt model).
	Model string `json:"model"`
	// Sequential runs the account's critics one at a time
	// instead of all at once: slower, but a single local
	// model is not swamped by five panels at once and calls
	// do not stack up against a rate limit.
	Sequential bool `json:"sequential"`
	// FallbackToLocal is the account's opt-in to the
	// fallback chain (TODO T-H.26 pattern 4): when the
	// chosen route dies on a capacity-class refusal (429,
	// 503, 529, or a quota refusal), the run's remaining
	// critic calls fall back to the server's local route
	// instead of failing, and the run record stamps that
	// the fallback judged. Off by default: an account that
	// never opted in gets the plain failure, exactly as
	// before the chain existed.
	FallbackToLocal bool `json:"fallback_to_local,omitempty"`
}

// Valid reports whether name is a provider this build knows:
// any ID in the catalog.
func Valid(name string) bool {
	_, ok := Lookup(name)
	return ok
}

// Entry returns the profile's catalog entry. The boolean is
// false for a provider name the catalog does not carry.
func (p Profile) Entry() (Entry, bool) {
	return Lookup(p.Provider)
}

// Shape returns the wire shape family the profile's provider
// speaks, or ShapeNone for an unknown provider.
func (p Profile) Shape() Shape {
	if e, ok := Lookup(p.Provider); ok {
		return e.Shape
	}
	return ShapeNone
}

// Normalize trims and lowercases the profile's text fields in
// place. Provider names are matched case-insensitively by the
// settings surface; the stored form is always lowercase.
func (p *Profile) Normalize() {
	p.Provider = strings.ToLower(strings.TrimSpace(p.Provider))
	p.BaseURL = strings.TrimRight(strings.TrimSpace(p.BaseURL), "/")
	p.Model = strings.TrimSpace(p.Model)
	if p.Provider == "" {
		p.Provider = Server
	}
}

// Validate checks the profile's shape. It deliberately checks
// form only (a known provider, a parseable endpoint, the fields
// each provider needs); whether the endpoint answers is the test
// call's business, not the save's.
func (p Profile) Validate() error {
	entry, ok := Lookup(p.Provider)
	if !ok {
		return fmt.Errorf("provider %q is not one of the providers this server offers", p.Provider)
	}
	if entry.Shape == ShapeNone {
		return nil
	}
	if p.BaseURL != "" {
		u, err := url.Parse(p.BaseURL)
		if err != nil || u.Host == "" || (u.Scheme != "http" && u.Scheme != "https") {
			return errors.New("base_url must be a full http or https address, like http://100.69.46.95:8092/v1")
		}
	}
	// A provider with no default endpoint needs the profile's
	// own base_url (a local server, an account-scoped
	// gateway). Bedrock builds its endpoint from the region
	// in its key and ignores base_url; Azure's base_url is
	// optional at save time, so neither is refused here.
	if entry.BaseRequired() && p.BaseURL == "" {
		if p.Provider == Local {
			return errors.New("a local model needs its base_url: the address of your model server, like http://100.69.46.95:8092/v1")
		}
		return fmt.Errorf("provider %s needs its base_url: %s", p.Provider, entry.Note)
	}
	// Whether a provider needs a key is catalog metadata for
	// settings surfaces, never a save gate: the key is stored
	// separately and may not exist yet when the profile is
	// saved. Whether it needs a model name is a form rule,
	// and the catalog carries it per provider.
	if entry.ModelRequired && p.Model == "" {
		if p.Provider == Local {
			return errors.New("a local model needs its model name: the id your model server reports")
		}
		return fmt.Errorf("provider %s needs a model name", p.Provider)
	}
	return nil
}

// Endpoint returns the base URL a client should use for this
// profile: the profile's own when set, else the catalog
// default. Providers with no default (local, the Cloudflare
// gateways) return the profile's URL as-is, empty on an
// invalid profile (Validate refuses that shape at save);
// Bedrock ignores the endpoint entirely and builds its own
// from the region packed in its key.
func (p Profile) Endpoint() string {
	if p.BaseURL != "" {
		return p.BaseURL
	}
	if entry, ok := Lookup(p.Provider); ok {
		return entry.DefaultBaseURL
	}
	return ""
}

// OpenAIShaped reports whether the provider speaks the
// OpenAI-compatible chat completions shape the mimo client
// already implements: MiMo itself, OpenAI, any local model
// server such as llama.cpp, and most of the catalog. The
// Anthropic, Google, Bedrock, and Azure shapes each have
// their own client path.
func (p Profile) OpenAIShaped() bool {
	return p.Shape() == ShapeOpenAI
}
