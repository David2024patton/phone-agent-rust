# Drift ledger: v0.36.70, KG9 custom provider headers and per-provider proxy

Successor to docs/DRIFT-0.36.51.md. This file records what
0.36.70 changed against the original AndroidHarness and
the plan: parity item KG9, custom provider headers and a
per-provider proxy, open since DRIFT-0.11.0 recorded both
as not built. The parity ledger (docs/PARITY-LEDGER.md)
flips KG9 to CLOSED in the same cycle.

## What shipped

The Rust core (core/16-cloud-brain, crate pa-cloud-brain):

- `provider_headers.rs`: the original's ProviderHeaders
  policy, ported one for one. A header is a name, a
  value, and an enabled flag. Validation, in the
  original's check order and exact error strings: at
  most 20 headers ("Use at most 20 custom headers."),
  the RFC token name rule ("Enter a valid header
  name."), the managed-name blocklist (authorization,
  proxy-authorization, x-api-key, x-goog-api-key, host,
  content-type, content-length, connection,
  transfer-encoding, upgrade, trailer: "Authentication
  and connection headers are managed by the app."),
  case-insensitive uniqueness ("Each header name must
  be unique."), and the value rule (a single line of
  printable HTTP text, tab allowed, up to 8192
  characters). The editable rule matches the original:
  not the built-in pooled provider, not a local
  provider. (The original's ChatGPT exclusion has no
  counterpart; there is no ChatGPT provider here.)
- `provider_proxy.rs`: the original's ProviderProxy and
  the ProviderNetwork selection rule. Modes INHERIT,
  DIRECT, CUSTOM; types HTTP and SOCKS5; the exact
  validation strings for host, port, and credentials;
  SOCKS5 takes no credentials. Selection: a provider
  set to INHERIT uses the global proxy, and a global
  INHERIT means no proxy. A saved proxy that fails
  validation is a hard failure at request time
  ("Saved provider proxy is invalid. Review provider
  controls."), never a silent direct connection.
- Secrets: a header value and the proxy password never
  render. Both types carry hand-written or derived
  Debug and display shapes that show name, mode, and
  type only, like the original's toString overrides;
  unit tests pin that the value and the password appear
  in no rendered form. Nothing in either module logs,
  and the telemetry pulses the shell emits carry event
  names only (provider_headers_saved,
  provider_headers_cleared, provider_proxy_saved,
  provider_proxy_used, provider_proxy_invalid,
  provider_controls_opened), never a name, value, host,
  or credential.
- Named settings in core/01-config: provider_headers_max
  (20), provider_header_name_max_chars (256),
  provider_header_value_max_chars (8192),
  provider_proxy_host_max_chars (253),
  provider_proxy_default_port (8080),
  provider_proxy_username_max_chars (1024),
  provider_proxy_password_max_chars (4096). All seven
  ride the provider config JSON to the shell.

The JNI seam (app-core provider_jni, Core.java):

- nativeProviderHeadersValidate,
  nativeProviderHeadersNormalizedJson (names trimmed in
  the core; the result goes only to the KeyVault),
  nativeProviderHeadersEditable,
  nativeProviderProxyValidate, and
  nativeProviderProxyResolveJson (the inherit fallback
  and the validity check in one call; the ok branch is
  secret-bearing and goes only to the network layer).

The Java shell:

- ProviderHeaders: the header list for one provider
  lives in the KeyVault under "headers:" plus the
  record id. KeyVault gained generic secret entries
  (putSecret, getSecret, removeSecret) with the same
  Android Keystore AES-GCM wrap the API keys get; the
  API key methods now delegate to them. Headers are
  never part of the ProviderStore record.
- ProviderProxy: one provider's proxy record lives in
  the KeyVault under "proxy:" plus the record id; the
  global proxy under "proxy:global". An INHERIT save
  removes the stored record, the original's storage
  rule. HTTP proxy credentials convert to a
  Proxy-Authorization Basic header value that goes on
  the wire only.
- ProviderNetwork: the one place a provider connection
  is opened. It resolves the proxy in the core, opens
  the HttpURLConnection through it, sets the proxy
  authorization, and applies the provider's enabled
  headers, turning redirects off when any header was
  applied so a custom header never rides a redirect.
  Every provider road now opens through it:
  RemoteProvider (chat on all four wires, the /models
  load fetch, the pooled Harness doors and wire probe
  through the proxy-only variant), ProviderProbe (the
  Test connection check, now record-aware from the
  provider form), ModelCatalog (the /models fetch),
  and the Harness catalog refresh (global proxy).
- ProviderControlsActivity: the controls screen. For a
  saved provider it edits the custom headers (add, edit
  with the value shown only inside its own edit field,
  remove, enable and disable; the list shows each value
  as the KeyVault bullet mask) and the proxy (mode
  segments, HTTP or SOCKS5 chips, host, port, username,
  password). Opened with no record it is the global
  proxy screen. Saves validate in the core first; a
  refusal shows in a plain popup and nothing is saved.
- ProvidersActivity: the Global proxy link opens the
  real global proxy screen (it was a "Not built yet"
  slot; that slot was ledger item KG13, see the
  remainder), and each saved provider card gains a
  Connection controls link. ProviderForm's delete now
  removes the header list and proxy record with the
  key, and its confirmation says so.

## Proof

- Gates: local cargo test --workspace, 1,711 passed,
  0 failed (the two new modules carry 20 unit tests);
  local cargo clippy --workspace --all-targets exit 0
  with no warnings in the new code (pre-existing
  warnings elsewhere stand as they were); cargo fmt
  --check clean. The server workspace test on the
  identical tree was still compiling under campaign
  load at records time; the local full run is the gate
  of record for this lane, and a later server failure
  reopens it. Full-tree javac exit 0, 395 classes,
  8 warnings (the pre-existing count), log
  scratch/javac-0.36.70.log read directly.
- Server release build on ubuntu-server, tree
  /mnt/alphaflux-data/lulu/build-0.36.70-tree extracted
  from git archive of the build commit (path set equal
  to the local tree, 1,067 files, and the changed
  files hash-identical; the server sha256sum wrapper
  emits short hashes, so a whole-tree sha256 manifest
  was not usable there). APK 142,068,048 bytes, sha256
  3333db251f60da53c454b1dc2baeff68cbda80b5498fefc7f5e83459a267c313,
  versionCode 113, versionName 0.36.70, signer SHA-256
  175b1863... unchanged, all 8 native libraries present
  and readelf-checked, zero old-name strings in
  libphoneagent.so. The build finished before the
  02:00 EST maintenance window; the server did not in
  fact reboot during this lane.
- Emulator proof on the harness70 AVD clone (a copy of
  harness63) on ubuntu-server, port 5964, install
  verified by dumpsys (versionCode 113, versionName
  0.36.70) before any capture. A stub echo door and a
  stub HTTP proxy ran on the server host
  (scratch/kg9-stub.py), reached from the emulator
  through adb reverse as localhost doors. A provider
  "KG9 stub" was added in the UI pointing at the echo
  door (http://localhost:18370/v1, model stub-model);
  on its Connection controls screen a custom header
  X-Proof with the non-secret value kg9-wire-proof was
  added (the list shows it masked) and the proxy was
  set to Custom, HTTP, localhost, port 18071. The
  form's Test connection then answered "Connected.
  1 models found.", and the two stub logs show the
  request on the wire: the proxy log holds the
  absolute-form request line
  "GET http://localhost:18370/v1/models" carrying
  "X-Proof: kg9-wire-proof", and the echo log holds
  the forwarded request at the door carrying the same
  header. Captures 70-1 to 70-6 plus 70-echo.log and
  70-proxy.log are committed under app-captures.

## Honest gaps and deliberate differences

- The controls editor is a full screen, not the
  original's bottom sheet: same fields, same
  validation words, this app's screen shape.
- Proxy-Authorization is set as a request header for
  HTTP proxies, because HttpURLConnection has no
  per-connection proxy authenticator; the original
  sets it through OkHttp's proxyAuthenticator. The
  wire bytes are the same.
- The built-in Harness provider is not header-editable
  (the original's rule), but its traffic follows its
  proxy: RemoteProvider's pooled doors open through
  the proxy-only path with the harness record id, and
  the Kilo catalog refresh follows the global proxy.
- The key pool half of the original's controls sheet
  is KG8 (multiple API keys per provider), still open
  and untouched here. The controls screen carries
  headers and proxy only.
- The global proxy built here is the INHERIT fallback
  KG9's selection rule needs; it also answers the
  Providers screen's old Global proxy slot, which is
  ledger item KG13's row. KG13 stays OPEN in the
  ledger for the coordinator to settle; this release
  flips KG9 only.
- ProviderProxy's serde Default port is 8080, mirroring
  the named setting's default, so a stored record with
  a missing port still parses; the editor and the JNI
  resolve seed from the setting itself.
- SOCKS5 proxying rides java.net.Proxy's SOCKS route,
  as the original rides OkHttp's; neither was proven
  against a live SOCKS5 server in this lane. The
  emulator proof covers the HTTP proxy and the header
  on both the proxied and the direct legs of the same
  request path. PHONE-PROOF remainder, David's end
  test: on the phone, set a provider's proxy to a real
  SOCKS5 server and confirm a chat completes through
  it; and set an HTTP proxy with credentials and
  confirm the proxy log shows the Proxy-Authorization
  header accepted.
