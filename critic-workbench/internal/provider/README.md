# internal/provider

Holds one account's model provider profile:
which provider the account's panel runs through, the endpoint
and model it names, and whether its critics run one at a time.

The profile itself carries no secret. The API key lives in the
encrypted secrets store under the user's own scope; this package
only names the settings (provider, base URL, model, sequential)
and validates them, so a profile is safe to store, log, and show
its owner. Resolution to a live client happens in cmd/workbench,
which owns the secrets store and the client packages.

## Public surface

Types: `Entry`, `Profile`, `ReasoningDialect`, `ReasoningRequest`, `Shape`.

Functions and methods: `BaseRequired`, `Dialect`, `Endpoint`, `Entries`, `Entry`, `Lookup`, `Normalize`, `OpenAIShaped`, `ResolveReasoning`, `Shape`, `Valid`, `Validate`.

Constants and variables: `AI302`, `Anthropic`, `Azure`, `Bedrock`, `Catalog`, `Cerebras`, `CloudflareAIGateway`, `CloudflareWorkersAI`, `Cohere`, `DeepInfra`, `DeepSeek`, `DefaultAnthropicBaseURL`, `DefaultMiMoBaseURL`, `DefaultOpenAIBaseURL`, `Featherless`, `Fireworks`, `GitHubCopilot`, `GitLab`, `Google`, `Groq`, `Hyperbolic`, `Jina`, `Kilo`, `Local`, `MiMo`, `Mistral`, `MoonshotAI`, `Nebius`, `Novita`, `Nscale`, `Ollama`, `OpenAI`, `OpenCode`, `OpenCodeGo`, `OpenRouter`, `Perplexity`, `ReasoningBudget`, `ReasoningEffort`, `ReasoningFormatVersion`, `ReasoningNone`, `ReasoningTemplate`, `ReasoningToggle`, `SambaNova`, `Server`, `ShapeAnthropic`, `ShapeAzure`, `ShapeBedrock`, `ShapeGoogle`, `ShapeNone`, `ShapeOpenAI`, `SiliconFlow`, `Together`, `Venice`, `Vercel`, `Voyage`, `XAI`, `ZAI`.
