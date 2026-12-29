# internal/google

Is the Google Gemini client seam for the
Critic Workbench.

It implements mimo.API, so a Client can stand in for
*mimo.Client anywhere the panel takes the interface. It
talks to the Gemini generateContent API using only the
standard library. The base URL and the model ID are
configuration, never compiled-in logic elsewhere in the
program. The API key is sent only in the x-goog-api-key
header: it is never written to a log, and it is scrubbed
from any error string this package returns, including
error bodies echoed back by a server.

The wire shape differs from the OpenAI-compatible shape
mimo speaks, and the differences live entirely inside this
package: the model rides in the URL path
({base}/v1beta/models/{model}:generateContent), the system
prompt travels as a systemInstruction, conversation roles
are user and model (never assistant), sampling settings
ride a generationConfig, and usage arrives as
usageMetadata with prompt and candidate token counts.
Gemini takes no response_format field on this API;
structured findings JSON is enforced workbench-side by the
strict parser plus a fresh retry, exactly as for the other
non-MiMo shapes.

Error classification: this package adds none of its own.
mimo.Retryable's status rules classify Gemini failures the
same way they classify MiMo ones (429 and 5xx transient,
other 4xx permanent).

## Public surface

Types: `Client`.

Functions and methods: `Chat`, `Models`, `NewClient`, `PanelTransport`.

Constants and variables: `DefaultBaseURL`, `DefaultMaxTokens`.

## Neighbors

Imports: `internal/mimo`.
