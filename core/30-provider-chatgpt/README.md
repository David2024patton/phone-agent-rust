# 30-provider-chatgpt

The ChatGPT subscription provider (parity KG7), copied
from the original's chatgpt package shape:

- `protocol`: endpoint constants built from the named
  settings, the authorize URL, loopback callback
  validation, trusted authentication URL checks, and
  the request error text and status mapping.
- `idtoken`: OIDC ID token validation, RS256 signature
  verification against the discovery JWKS, and every
  claim check the original runs.
- `store`: the account store and one registration per
  OpenAI client id. Debug prints client id and
  connected state only; no token value ever appears in
  any output, log, or diagnostic from this crate.
- `credentials`: merging a token response into a
  registration under a verified identity.
- `refresh`: the access token decision (use current,
  wait for the earliest refresh time, or refresh) and
  the invalid grant wipe.
- `models`: the plan model catalog parser.
- `thinking`: the documented reasoning effort table
  and the level selection rule.
- `body`: the Responses request body shaping for a
  plan account (namespace wrapped tools, encrypted
  reasoning replay).
- `terminal`: strict validation of a completed
  response's tool calls before any of them is released.
- `discover`: the newer model candidates a check
  verifies by inference.

All network work and all storage live outside this
crate: app-core owns the transport, the Java shell
owns the loopback receiver and the browser door, and
the store JSON lives only in the KeyVault. Every
value that can change is a named setting in
core/01-config (the chatgpt_ family).
