# DRIFT 0.36.69: Multiple API keys per provider with rotation (KG8)

## What shipped

Parity item KG8, "Multiple API keys per provider with
rotation", is CLOSED in this branch. The ledger count
moves 55 to 54, recomputed from the ledger rows (the base
holds 55 OPEN rows and this tree holds 54, the KG8 row
alone differing).

The original AndroidHarness shape, read this cycle from
`llm/ProviderControls.kt` and `llm/RotatingKeyProvider.kt`
in the study clone, plus FEATURES.md "Connection controls":

- `ProviderApiKey(id, label, value, enabled)`: up to 20
  named keys per provider (`ProviderKeyPool.MAX_KEYS`),
  each with its own enabled switch.
- `ProviderKeyPool(keys, rotate = true)` validation: at
  most 20 keys; ids nonblank and at most 100 chars; labels
  at most 80 chars; distinct ids; values nonblank, at most
  8192 chars, printable ASCII (0x21 to 0x7E) only; distinct
  values. `replaceDefault(value)` lets the older single-key
  editor change the first enabled key without deleting the
  rest. `toString` prints the count only.
- `RotatingKeyProvider`: rotation is per request. A
  per-provider cursor (AtomicLong) picks the start key,
  advancing by one per request when rotate is on; attempts
  walk `(start + attempt) mod count`. A failure advances to
  the next key only when no response output has been
  emitted yet and the failure is HTTP 401, 402, 403, or
  429, or the door error code is one of
  `rate_limit_exceeded`, `rate_limit_error`,
  `insufficient_quota`, `quota_exceeded`,
  `resource_exhausted`, `credit_balance_too_low`. The
  failure that ends the walk is surfaced with every pool
  key value redacted from its message. A pool with keys
  but none enabled fails plainly; an empty pool falls back
  to the record's own key. Pools stay in encrypted storage.

Ours before this release held exactly one key per provider
in KeyVault (DRIFT-0.11.0 "Still open": "Key pools,
rotation, and per provider proxy: not built. One key per
provider is real."). Per-provider proxy is KG9 and stays
open; this release is keys and rotation only.

## Ours, in this release

Core, new module `core/30-key-pool` (crate pa-key-pool),
two tiny files:

- `pool.rs`: `KeyPool` and `PoolKey` mirroring the
  original's types and validation word for word, with
  every limit read from the new named settings in
  core/01-config (`provider_key_pool_max_keys` 20,
  `provider_key_pool_max_id_chars` 100,
  `provider_key_pool_max_label_chars` 80,
  `provider_key_pool_max_value_chars` 8192), exported to
  the shell through `nativeProviderConfigJson` as
  `keyPoolMax*`. `replace_default` mirrors the original.
  The pool summary names counts only; no type in the
  crate can format a key value into a string.
- `rotation.rs`: `RotationCursors` (one counter per
  provider record id), the start index and attempt order,
  and `can_rotate(status, error_code)` carrying the
  original's status set and error code set, plus our own
  classifier's `quota` code word for the same fact (our
  classifier raises quota from door body markers under
  any status). Beacon event name constants live here:
  `key_pool_rotate_advance`, `key_pool_exhausted`,
  `key_pool_none_enabled` (names only, never content).

JNI in app-core (`key_pool_jni.rs`):
`nativeKeyPoolValidateJson`, `nativeKeyPoolStartIndex`,
`nativeKeyPoolCanRotate`. Values cross this seam only
inside the pool JSON the shell already holds from its
KeyVault; no export logs or echoes a value.

Shell:

- `KeyPoolStore.java`: pool metadata (key id, label,
  enabled, and the pool's rotate switch) in app-private
  SharedPreferences under the provider record id; every
  key VALUE lives only in KeyVault, under the bare record
  id for the legacy default key and under
  `recordId#keyId` for pooled keys, wrapped by the Android
  Keystore exactly as the single key was. A provider saved
  before pools existed has no metadata: its single key
  reads as a one-entry pool whose entry id is `default`,
  so an upgraded install behaves identically until a
  second key is added. Add, remove, enable, rotate, and
  the single-key editor's `replaceDefaultValue` (the
  original's replaceDefault shape) all live here;
  validation verdicts come from the core.
- `RemoteProvider.generate`: the attempt walk. Enabled
  values are ordered by the core cursor for this request;
  each attempt posts with its own key; an HTTP failure
  (which by construction arrives before any reply text
  exists) advances to the next key when the core's
  rotation decision allows it and another key remains,
  pulsing `key_pool_rotate_advance`. The failure that ends
  the walk has every pool key redacted from its message
  before it is shown or logged, and pulses
  `key_pool_exhausted` when the pool held more than one
  key. A pool with keys but none enabled fails with the
  original's plain sentence ("Enable an API key in
  provider controls before using this connection.") and
  pulses `key_pool_none_enabled`. An empty pool falls
  back to the legacy single key, which may be absent on a
  keyless door, exactly as before. `load()` rides the
  pool's first enabled value (the original rotates only
  the chat stream, not the models load).
- `ProviderForm`: the edit form gains an API keys section
  under the key field: one row per key with its label, the
  KeyVault mask (the only display form), its enabled
  switch, and a remove action; an add row (name plus key);
  and the pool's "Rotate keys per request" switch. Saving
  the form's key field writes through
  `replaceDefaultValue`, so editing the default key never
  deletes the rest of the pool; deleting the provider
  removes the whole pool. Step 3's confirmation is
  unchanged.

## Deliberate differences and honest gaps

- Mid-stream rotation: the original's rotating provider
  also recovers when a stream that has produced no output
  yet fails mid-flight with a rotatable failure event.
  Ours rotates on the HTTP failure, which covers the
  refused, rate-limited, and out-of-quota answers doors
  give before a stream opens; a failure raised inside an
  already-open 200 stream is not rotated. Recorded here
  as a known narrowing, not a silent one.
- The Harness preset's Zen road (`generateHarness`) keeps
  its own key handling (its own stored key, else a
  borrowed key, else anonymous) and does not walk a pool;
  pools apply to configured provider records on the plain
  and typed-wire roads. The Harness record is a built-in
  preset whose key is optional by design.
- The connection probe (ProviderForm Test connection and
  ProviderProbe) rides the pool's first enabled value; it
  does not rotate. The original's key check is likewise a
  single-key test.
- Settings backup travel: the original carries key pools
  in settings backups. Ours has no settings backup surface
  yet (KG41), so pools travel nowhere; when backups land,
  pool metadata and KeyVault values must travel together
  or not at all.

## Gates

Local run is the gate of record (this VM):

- cargo test --workspace: exit 0, 1704 passed, 0 failed,
  112 suites (13 of the tests are the new pa-key-pool
  suite). A first attempt died with exit 137 (the VM's
  OOM killer) while a parallel javac shared the 6 GB VM;
  the solo rerun passed in full.
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --all -- --check: exit 0.
- Full-tree javac (UTF-8 locale): exit 0, 392 classes.
  Under a US-ASCII locale javac fails on a pre-existing
  unmappable character in AgentDriver.java comments; that
  is a locale fact about the gate command, not this
  change, and the UTF-8 run is the one recorded.

Server release build on ubuntu-server, tree at
/mnt/alphaflux-data/lulu/build-0.36.69-tree,
hash-verified identical to this branch's build commit
(1069 files, sha256 manifest all OK):

- APK: 142,039,376 bytes (feed cap 146,800,640),
  sha256 5efe54e7badf885495dfc328c047ac1536f09bf872850b31bd9f7542a422882d
  (release build run 2026-12-27 on the hash-verified
  tree; an earlier build of the same tree recorded a
  different hash, the zip timestamps differ, the size
  and signer are identical)
- Badging: versionCode 112 (branch placeholder, final
  code assigned at landing), versionName 0.36.69
- Signer SHA-256:
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  (unchanged)
- 8 native libraries, readelf clean on all; strings
  sweep over every library and classes.dex: zero hits
  for the old names (AndroidHarness, Sanuu7)

## Proof

PHONE-PROOF. The emulator leg could not run in this
cycle: harness69 (adb port 5954) sat at adb "offline"
through the original lane's run, and on pickup the
guest was killed and relaunched clean, then still had
not finished booting after roughly twelve minutes with
the server at load average above 400 and memory nearly
exhausted by parallel campaign lanes (2026-12-27 gate
discipline conditions). Rather than block the landing,
the rotation walk is proven at the crate level (the
pa-key-pool suite pins the cursor order, the attempt
walk order, and every can_rotate verdict) and the live
leg is left as an exact end test:

1. Install this build on a phone or a booted emulator;
   confirm Settings shows version 0.36.69 (build 112
   placeholder, final code assigned at landing).
2. On the server or any reachable host, run the stub
   door: `python3 scratch/stub_03669.py <logfile>`
   (listens on port 18269; logs only the key SLOT that
   arrived, never a value). Make it reachable from the
   phone (same network, or `adb reverse tcp:18269
   tcp:18269` on an emulator).
3. In the app, add a provider: base URL
   `http://localhost:18269/v1` (or the host address),
   model `stub/pool-model`. In the API keys section add
   two keys: label "first", value
   `fixture-key-one-03669`; label "second", value
   `fixture-key-two-03669`. Both enabled; "Rotate keys
   per request" on. Save.
4. Pick that provider and model in chat and send any
   message.
5. Expected: the reply reads "The second key answered."
   The stub log shows two requests in order: slot "one"
   (answered 401 by the stub) then slot "two" (answered
   with the streamed reply). That pair is the rotation:
   the first key was refused before any reply text
   existed and the request recovered on the second key.
6. Also expected on a second send: the stub log's first
   hit of the new request is slot "two" (the cursor
   advanced by one), and it answers without a refusal.
