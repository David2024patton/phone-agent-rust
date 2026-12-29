package provider

// catalog.go is the provider catalog: every provider the
// workbench can route a panel run to, with the endpoint it
// lives at and the wire shape its API speaks. The list follows
// the OpenCode / models.dev provider set; every default
// endpoint below was verified against models.dev or the
// provider's own documentation on 2026-11-09.
//
// Shape names the client family a provider needs:
//
//	openai     the OpenAI-compatible chat completions shape
//	           (mimo.Client): POST {base}/chat/completions
//	           with a Bearer key. Most providers speak it.
//	anthropic  the Anthropic Messages shape (anthropic.Client).
//	google     the Gemini generateContent shape (google.Client).
//	bedrock    the AWS Bedrock Converse shape (bedrock.Client),
//	           signed with AWS Signature Version 4; the stored
//	           key packs the AWS credentials (see the entry).
//	azure      OpenAI-shaped, but the key rides an api-key
//	           header and the request carries an api-version
//	           query; the endpoint is the user's own resource.
//	none       no client at all: the server route.
//
// KeyRequired and ModelRequired are catalog facts, not save
// gates for the key: a key is stored separately from the
// profile and a profile may be saved before its key exists, so
// Validate never refuses a save for a missing key. A provider
// chosen with no stored key still resolves to that provider and
// fails plainly at dispatch, exactly as provider choice has
// behaved since it landed.

// Shape is the wire shape family a provider speaks.
type Shape string

const (
	ShapeOpenAI    Shape = "openai"
	ShapeAnthropic Shape = "anthropic"
	ShapeGoogle    Shape = "google"
	ShapeBedrock   Shape = "bedrock"
	ShapeAzure     Shape = "azure"
	ShapeNone      Shape = "none"
)

// Entry is one catalog provider.
type Entry struct {
	// ID is the provider name stored on profiles and stamped
	// on run records.
	ID string
	// Name is the display name for settings surfaces.
	Name string
	// DefaultBaseURL is the provider's public endpoint root,
	// used when a profile carries no base URL of its own.
	// Empty means the provider has no single public endpoint:
	// the profile's base_url supplies it (a local server, an
	// account-scoped gateway), or the client builds the
	// endpoint itself (Bedrock, from the region in the key).
	DefaultBaseURL string
	// Shape is the client family that speaks to the provider.
	Shape Shape
	// KeyRequired reports whether the provider needs an API
	// key at all. It is metadata for settings surfaces; see
	// the package note above on why it never gates a save.
	KeyRequired bool
	// ModelRequired reports whether a profile must name a
	// model. MiMo is the exception: an empty model there
	// keeps the per-run model choice.
	ModelRequired bool
	// Note is a short plain-language fact a settings surface
	// can show beside the provider: a key format, an endpoint
	// template, or a limit the user should know before use.
	Note string
	// Reasoning declares how this provider expresses a
	// thinking choice on the wire (TODO T-H.26 pattern 5).
	// Empty means derive it from the Shape (see Dialect);
	// entries whose dialect differs from their shape's
	// usual one (MiMo's toggle, a local server's chat
	// template switch) set it explicitly.
	Reasoning ReasoningDialect
}

// Dialect returns the reasoning dialect in force for this
// entry: the explicit Reasoning when set, otherwise the
// dialect its wire shape speaks. OpenAI-shaped endpoints
// take an effort tier, Anthropic-shaped and Gemini and
// Bedrock take a thinking budget, and the server route has
// no wire of its own (the server's own provider decides).
func (e Entry) Dialect() ReasoningDialect {
	if e.Reasoning != "" {
		return e.Reasoning
	}
	switch e.Shape {
	case ShapeAnthropic, ShapeGoogle, ShapeBedrock:
		return ReasoningBudget
	case ShapeOpenAI, ShapeAzure:
		return ReasoningEffort
	default:
		return ReasoningNone
	}
}

// BaseRequired reports whether a profile must carry its own
// base_url: the provider has no default endpoint and the
// client cannot build one. Bedrock builds its endpoint from
// the region packed in the key and ignores base_url; Azure
// treats base_url as optional in the catalog contract (a
// deployment can be named before its resource endpoint is
// pasted), so neither is base-required here.
func (e Entry) BaseRequired() bool {
	if e.DefaultBaseURL != "" {
		return false
	}
	switch e.Shape {
	case ShapeNone, ShapeBedrock, ShapeAzure:
		return false
	}
	return true
}

// Catalog is the full provider list, in the order settings
// surfaces should show it: the server route first, then the
// providers the workbench has always offered, then the rest
// of the models.dev breadth.
var Catalog = []Entry{
	{ID: Server, Name: "Server default", Shape: ShapeNone,
		Note: "Runs ride the server's configured provider route."},
	{ID: MiMo, Name: "MiMo (Xiaomi)", DefaultBaseURL: DefaultMiMoBaseURL, Shape: ShapeOpenAI,
		KeyRequired: true, Reasoning: ReasoningToggle,
		Note: "The pay-as-you-go endpoint. A Token Plan key uses https://token-plan-sgp.xiaomimimo.com/v1 as the base_url instead."},
	{ID: OpenAI, Name: "OpenAI", DefaultBaseURL: DefaultOpenAIBaseURL, Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Anthropic, Name: "Anthropic", DefaultBaseURL: DefaultAnthropicBaseURL, Shape: ShapeAnthropic,
		KeyRequired: true, ModelRequired: true},
	{ID: Local, Name: "Local model server", Shape: ShapeOpenAI,
		ModelRequired: true, Reasoning: ReasoningTemplate,
		Note: "Any OpenAI-compatible server on your own machines: llama.cpp, Ollama (http://localhost:11434/v1), LM Studio, vLLM. Paste its full base_url."},
	{ID: OpenRouter, Name: "OpenRouter", DefaultBaseURL: "https://openrouter.ai/api/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Google, Name: "Google Gemini", DefaultBaseURL: "https://generativelanguage.googleapis.com/v1beta", Shape: ShapeGoogle,
		KeyRequired: true, ModelRequired: true,
		Note: "Calls the Gemini generateContent API with the key in an x-goog-api-key header."},
	{ID: XAI, Name: "xAI", DefaultBaseURL: "https://api.x.ai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: DeepSeek, Name: "DeepSeek", DefaultBaseURL: "https://api.deepseek.com/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Mistral, Name: "Mistral AI", DefaultBaseURL: "https://api.mistral.ai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Groq, Name: "Groq", DefaultBaseURL: "https://api.groq.com/openai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Together, Name: "Together AI", DefaultBaseURL: "https://api.together.xyz/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Fireworks, Name: "Fireworks AI", DefaultBaseURL: "https://api.fireworks.ai/inference/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Perplexity, Name: "Perplexity", DefaultBaseURL: "https://api.perplexity.ai", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Cerebras, Name: "Cerebras", DefaultBaseURL: "https://api.cerebras.ai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: SambaNova, Name: "SambaNova", DefaultBaseURL: "https://api.sambanova.ai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Cohere, Name: "Cohere", DefaultBaseURL: "https://api.cohere.ai/compatibility/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "Cohere's OpenAI compatibility endpoint; its native API is a different shape and is not used here."},
	{ID: Ollama, Name: "Ollama Cloud", DefaultBaseURL: "https://ollama.com/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "Hosted Ollama. A local Ollama server is the Local model server provider instead."},
	{ID: Vercel, Name: "Vercel AI Gateway", DefaultBaseURL: "https://ai-gateway.vercel.sh/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Azure, Name: "Microsoft Azure OpenAI", Shape: ShapeAzure,
		KeyRequired: true, ModelRequired: true,
		Note: "Paste your resource endpoint as base_url, like https://<resource>.openai.azure.com. The model is your deployment name. Requests carry api-version 2024-10-21 and the key in an api-key header."},
	{ID: Bedrock, Name: "Amazon Bedrock", Shape: ShapeBedrock,
		KeyRequired: true, ModelRequired: true,
		Note: "No base_url: the endpoint is built from the region. The stored key packs AWS credentials as accessKeyID|secretAccessKey|region, and requests are signed with AWS Signature Version 4."},
	{ID: GitHubCopilot, Name: "GitHub Copilot", DefaultBaseURL: "https://api.githubcopilot.com", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "The stored key is a GitHub token with Copilot access. The client sends the Copilot-Integration-Id header the API requires. Newer GPT-5 family models are served only on Copilot's responses endpoint and refuse chat completions."},
	{ID: OpenCode, Name: "OpenCode Zen", DefaultBaseURL: "https://opencode.ai/zen/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: OpenCodeGo, Name: "OpenCode Go", DefaultBaseURL: "https://opencode.ai/zen/go/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "The OpenCode Go subscription gateway; the same OpenCode key works."},
	{ID: Venice, Name: "Venice", DefaultBaseURL: "https://api.venice.ai/api/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: AI302, Name: "302.AI", DefaultBaseURL: "https://api.302.ai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Kilo, Name: "Kilo Gateway", DefaultBaseURL: "https://ai-gateway.kilo.ai/api/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "Free models answer without a key; paid models take a Kilo API key."},
	{ID: CloudflareWorkersAI, Name: "Cloudflare Workers AI", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "The endpoint carries your account id, so paste the full base_url: https://api.cloudflare.com/client/v4/accounts/<account_id>/ai/v1"},
	{ID: CloudflareAIGateway, Name: "Cloudflare AI Gateway", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "Paste your gateway's compatibility base_url: https://gateway.ai.cloudflare.com/v1/<account_id>/<gateway_id>/compat"},
	{ID: Voyage, Name: "Voyage AI", DefaultBaseURL: "https://api.voyageai.com/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "Embeddings and rerank only: Voyage serves no chat models, so panel runs cannot use it. Listed so the catalog matches the provider's real shape."},
	{ID: Jina, Name: "Jina AI", DefaultBaseURL: "https://api.jina.ai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "Mainly embeddings and rerank; chat completions exist only for the jina-ai/jina-vlm model."},
	{ID: GitLab, Name: "GitLab Duo", DefaultBaseURL: "https://cloud.gitlab.com/ai/v1/proxy/openai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "GitLab Duo normally exchanges a GitLab token for a short-lived direct-access token before calling this endpoint; a self-hosted instance overrides base_url with its own gateway address."},
	{ID: DeepInfra, Name: "DeepInfra", DefaultBaseURL: "https://api.deepinfra.com/v1/openai", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Nebius, Name: "Nebius Token Factory", DefaultBaseURL: "https://api.studio.nebius.ai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Hyperbolic, Name: "Hyperbolic", DefaultBaseURL: "https://api.hyperbolic.xyz/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: MoonshotAI, Name: "Moonshot AI (Kimi)", DefaultBaseURL: "https://api.moonshot.ai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true,
		Note: "The international endpoint. A key from the China platform uses https://api.moonshot.cn/v1 as the base_url instead."},
	{ID: Novita, Name: "Novita AI", DefaultBaseURL: "https://api.novita.ai/v3/openai", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: SiliconFlow, Name: "SiliconFlow", DefaultBaseURL: "https://api.siliconflow.cn/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: ZAI, Name: "Z.AI (GLM)", DefaultBaseURL: "https://api.z.ai/api/paas/v4", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Featherless, Name: "Featherless AI", DefaultBaseURL: "https://api.featherless.ai/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
	{ID: Nscale, Name: "Nscale", DefaultBaseURL: "https://inference.api.nscale.com/v1", Shape: ShapeOpenAI,
		KeyRequired: true, ModelRequired: true},
}

// catalogByID indexes Catalog once for Lookup.
var catalogByID = func() map[string]Entry {
	m := make(map[string]Entry, len(Catalog))
	for _, e := range Catalog {
		m[e.ID] = e
	}
	return m
}()

// Lookup returns the catalog entry for a provider ID.
func Lookup(id string) (Entry, bool) {
	e, ok := catalogByID[id]
	return e, ok
}

// Entries returns the catalog in display order.
func Entries() []Entry {
	return append([]Entry(nil), Catalog...)
}
