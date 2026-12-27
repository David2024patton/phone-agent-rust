# 30-key-pool

Multiple API keys per provider with rotation (parity KG8), built
to the original AndroidHarness shape: `llm/ProviderControls.kt`
ProviderKeyPool and `llm/RotatingKeyProvider.kt`.

- `pool`: one provider's pool of named keys (id, label, value,
  enabled) plus the rotate switch, with the original's
  validation rules and limits read from pa-config settings
  (`provider_key_pool_*`), never literals.
- `rotation`: the per-provider cursor and the rotation
  decision. Rotation is per request: the start key advances by
  one per request when rotate is on, attempts walk forward from
  the start, and a failure advances to the next key only when
  its HTTP status is 401, 402, 403, or 429, or its error code
  names a rate limit or quota exhaustion.

Key values are secrets: no type in this crate implements a
display or debug form that prints a value, and every verdict
this crate returns names counts and shapes only.
