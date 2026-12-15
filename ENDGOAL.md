# ENDGOAL

An Android app, built in Rust, that gives David a working agent in
his pocket. The end goal, in David's terms (confirmed 2026-12-15):
take everything learned from the studied apps (PocketPal,
ClosePaw, AnythingLLM Mobile, Operit, AndroidHarness) and build a
proper phone harness, the desktop harness idea moved to the phone.

- The brain runs on the phone itself (a local GGUF model by
  default), so it works with no signal and no cloud bill.
- The brain is not only local. The provider system is
  multi-provider by design: local GGUF, the Anthropic API,
  OpenAI-style APIs, and the free shelf (the Kilo free catalog and
  Pollinations). Where a live catalog is needed, models.dev is the
  catalog source. Nothing about providers or models is hard coded;
  they are named settings, per the standing law.
- The router (David's design, its own module in the provider
  layer): when the harness runs on free models and one hits its
  limit or fails, the router hands the conversation to the next
  model and continues where it left off. The switch is seamless;
  the user does not notice it in the chat. Guardrails:
  - Quota or limit exhaustion switches immediately. Ordinary rate
    limits and temporary failures retry first, with bounded
    retries.
  - A partial reply is never retried or resent. Switching happens
    at turn boundaries, or on failures before the first reply
    token.
  - The next model must be able to hold the conversation: context
    windows are respected when picking (the free shelf ranges from
    100K to 1M; kilo-auto/free is 256K). If no free model fits,
    fall back in this order: another provider's free model, then
    the local model, and only then surface anything to the user.
  - The switch is silent in the chat but always written to the
    diagnostics log with the reason (limit, failure, window fit).
    The debugging law outranks invisibility in the log layer.
- The hands work the phone's own apps through accessibility and a
  virtual display, one verified action at a time.
- The approvals system fences everything: banking, authenticator,
  and crypto apps are hard blocked with no override, and anything
  that sends, buys, or deletes asks first.
- It taps into David's GitHub and connects to everything through
  connectors, the way the studied apps connect. GitHub is the
  first connector; the rest of the connector shelf phases in
  after. Connectors come after the parity rebuild, not during it.
- Models are downloaded and swapped inside the app, sized to the
  device by a fit estimator fed from checked hardware data.
- Voice in and out, because David dictates.

Order of work: the Rust parity rebuild (everything 0.6.0 does)
lands first. The harness phases in afterward through the existing
crates: agent loop (07), chat tools (08), actions (10), approvals
(12), skills (13), memory (14), the provider system (16), the
router (18), and the local API (17).

Done means: the app on David's phone passes his real daily use, the
gates are green, and every claim in the docs has a check behind it.
