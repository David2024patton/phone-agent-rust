# internal/anthropic

Is the Anthropic Messages API client seam for
the Critic Workbench.

It implements mimo.API, so a Client can stand in for *mimo.Client
anywhere the panel takes the interface. It talks to the Anthropic
HTTP API using only the standard library. The base URL and the
model ID are configuration, never compiled-in logic elsewhere in
the program. The API key is sent only in the x-api-key header: it
is never written to a log, and it is scrubbed from any error string
this package returns, including error bodies echoed back by a
server.

The wire shape differs from the OpenAI-compatible shape mimo
speaks, and the differences live entirely inside this package:
Anthropic takes the system prompt as a top-level system field
rather than a system-role message, requires max_tokens on every
request, and answers with an array of content blocks plus usage
counted as input_tokens and output_tokens. Anthropic takes no
response_format and no thinking field; structured findings JSON
is enforced workbench-side by the strict parser plus a fresh
retry, exactly as it is for mimo.

Error classification: this package adds none of its own.
Anthropic's Messages API documents typed errors
(authentication_error, rate_limit_error, overloaded_error,
api_error) and no 402 and no distinct quota or billing status, so
quota-shaped failures arrive as ordinary statuses and
mimo.Retryable's status rules classify Anthropic failures the
same way they classify MiMo ones (429 and 5xx transient, other
4xx permanent).

## Public surface

Types: `Client`.

Functions and methods: `Chat`, `Models`, `NewClient`, `PanelTransport`.

Constants and variables: `DefaultBaseURL`, `DefaultMaxTokens`.

## Neighbors

Imports: `internal/mimo`.
