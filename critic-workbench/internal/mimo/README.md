# internal/mimo

Is the Xiaomi MiMo client seam for the Critic Workbench.

It talks to an OpenAI-compatible HTTP API using only the standard
library. The base URL and the model ID are configuration, never
compiled-in logic elsewhere in the program. The API key is sent only
in the Authorization header: it is never written to a log, and it is
scrubbed from any error string this package returns, including error
bodies echoed back by a server.

## Public surface

Types: `API`, `APIError`, `Client`, `ContentPart`, `Fake`, `ImageURLPart`, `Message`, `Model`, `PromptTokensDetails`, `Result`, `Timings`, `Usage`.

Functions and methods: `CachedInputTokens`, `CapacityClass`, `Chat`, `Error`, `GenerationTokPerSec`, `IsTimeout`, `IsTransport`, `MarshalJSON`, `Models`, `NewClient`, `PanelTransport`, `QuotaExhausted`, `Retryable`, `Unwrap`.

Constants and variables: `DefaultMaxTokens`, `ResponseFormatJSONObject`, `ThinkingDisabled`, `ThinkingEnabled`.
