# internal/bedrock

Is the Amazon Bedrock client seam for the
Critic Workbench.

It implements mimo.API, so a Client can stand in for
*mimo.Client anywhere the panel takes the interface. It
talks to the Bedrock Runtime Converse API using only the
standard library, including the AWS Signature Version 4
request signing (crypto/hmac, crypto/sha256), which AWS
requires on every call.

The stored key packs the AWS credentials in one string,
because the workbench stores exactly one provider key per
account:

accessKeyID|secretAccessKey|region

for example "AKIA...|wJalr...|us-east-1". The region picks
the endpoint: POST
https://bedrock-runtime.{region}.amazonaws.com/model/{model}/converse.
The region is validated strictly against the AWS region
shape at parse (ValidRegion): it is interpolated into the
host, so a region carrying URL authority characters would
steer the endpoint away from AWS, and any other shape is
refused before a request is built.
A profile's base_url is ignored for Bedrock; the endpoint
is built from the region, never from configuration the user
pasted. Neither credential part is ever written to a log,
and both are scrubbed from any error string this package
returns, including error bodies echoed back by a server.

The wire shape differs from the OpenAI-compatible shape
mimo speaks, and the differences live entirely inside this
package: the system prompt travels as a system array of
text blocks, messages carry content block arrays, sampling
settings ride an inferenceConfig, and usage arrives as
inputTokens and outputTokens. Bedrock takes no
response_format field on Converse; structured findings
JSON is enforced workbench-side by the strict parser plus
a fresh retry, exactly as for the other non-MiMo shapes.

Error classification: this package adds none of its own.
mimo.Retryable's status rules classify Bedrock failures
the same way they classify MiMo ones (429 throttling and
5xx transient, other 4xx permanent).

## Public surface

Types: `Client`.

Functions and methods: `Chat`, `EndpointForKey`, `Models`, `NewClient`, `PanelTransport`, `ValidRegion`.

Constants and variables: `DefaultMaxTokens`.

## Neighbors

Imports: `internal/mimo`.
