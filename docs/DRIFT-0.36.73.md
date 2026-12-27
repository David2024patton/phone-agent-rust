# DRIFT 0.36.73: Global proxy (KG13)

## What shipped

Parity item KG13, "Global proxy row opens a Not built
yet slot", is CLOSED in this branch. The ledger count
moves 55 to 54 on this branch's base (recounted from
the ledger rows: 54 OPEN rows remain).

The original AndroidHarness shape, read from the study
clone: `llm/ProviderControls.kt` carries ProviderProxy
(mode INHERIT, DIRECT, or CUSTOM; type HTTP or SOCKS5;
host, port defaulting to 8080, optional credentials)
with a validation rule, and `llm/ProviderNetwork.kt`
resolves it for provider traffic only: a per-provider
INHERIT falls through to the global proxy, and a failed
proxy never silently falls back to a direct connection.
The Global proxy row on the Providers screen opens the
controls sheet for the global scope (a null connection
edits the global proxy).

Ours:

- core/30-global-proxy (new crate pa-global-proxy):
  spec.rs is the ProviderProxy port (mode, type, host,
  port, credentials) with the original's validation
  wording and bounds; resolve.rs is the one resolution
  rule; lib.rs carries the telemetry event names. The
  crate's tests cover the defaults, the host and port
  validation, the SOCKS5 credential refusal, the
  precedence cases, the switch-off case, and the rule
  that diagnostics never carry a host, port, or secret.
- Precedence, stated once in resolve.rs and mirrored
  in the shell: a per-provider proxy set to DIRECT or
  CUSTOM wins over the global proxy; a per-provider
  INHERIT, or no per-provider proxy at all, falls
  through to the global proxy; a global INHERIT is the
  system default route; a global DIRECT is no proxy at
  all. KG9 (custom provider headers and per-provider
  proxy) is still OPEN and no per-provider proxy field
  exists in this build yet, so today every provider
  connection resolves through the global setting alone;
  resolve() already takes the per-provider setting as
  an argument, so KG9 plugs in without a rule change.
- Settings (core/01-config, all named, nothing hard
  coded): global_proxy_enabled (default on, the named
  opt-out), global_proxy_default_port (8080),
  global_proxy_host_max_chars (253),
  global_proxy_username_max_chars (1024),
  global_proxy_password_max_chars (4096). The shell
  reads them through nativeProviderConfigJson.
- Validation authority: app-core global_proxy_jni.rs
  adds Core.nativeGlobalProxyError, a thin wire over
  pa-global-proxy, so the Java editor and the core
  refuse the same drafts. A local Java mirror of the
  rule is used only when the core cannot be reached.
- Shell (GlobalProxy.java, GlobalProxyActivity.java):
  the editor behind the Providers list's Global proxy
  row replaces the SlotActivity page. Three modes with
  the original's labels (System default, Direct,
  Custom proxy), HTTP and SOCKS5 chips, host, port,
  and optional HTTP credential fields, a Save that
  refuses invalid drafts in plain words, and a Test
  connection button that asks the active provider's
  models door through the draft proxy and reports the
  HTTP status. The setting persists in its own
  preferences file; the password lives in KeyVault
  under a fixed record id, never in preferences.
- Traffic wiring: GlobalProxy.open is the single door.
  RemoteProvider (chat and wire requests, model lists,
  absolute pool and probe URLs), ProviderProbe (models
  and completion probes), and ModelCatalog (provider
  model lists) open through it. A saved CUSTOM setting
  that fails validation throws the validation message;
  the connection is refused, never sent direct.
- Diagnostics and telemetry: events global_proxy_saved,
  global_proxy_applied, global_proxy_refused,
  global_proxy_test_ok, and global_proxy_test_failed,
  carrying mode and type words only, never the host,
  port, or credentials, on the same Beacon channel
  (pulse.itak.live/pulse) as the rest of the app.

## Gates

- cargo test --workspace on the server tree
  (gates-0.36.73-tree, a tar of this worktree, 1,070
  files): exit 0, 1,701 passed, 0 failed (1,691 on the
  0.36.51 base plus the 10 new pa-global-proxy tests).
  This server run is the gate of record; the local
  workspace run did not finish under the parallel
  campaign load on this VM, while the new crate and
  pa-config tests were also run locally and passed.
- cargo clippy --workspace --all-targets on the server
  tree: exit 0. cargo fmt --check: exit 0 (the tree was
  formatted with cargo fmt --all locally before sync).
- Full-tree javac locally: exit 0, 394 classes, 0
  errors, 8 warnings, all pre-existing kinds. Log read
  directly at scratch/javac-0.36.73.log. The first run
  was killed by a tool timeout at 285 classes; the
  rerun completed clean, which is a load artifact, not
  a code failure.
- Server release build (build-0.36.73.sh, the
  build-0.36.51 pattern): APK 142,035,280 bytes,
  sha256 37d8687e96ccf883f7b3c931fbded6084d153fe8b
  526dd6d4df94c1e4087fea5, versionCode 116,
  versionName 0.36.73, signer SHA-256 175b1863...
  unchanged, all 8 native libraries present, readelf
  sweep clean (every NEEDED entry is in the APK or a
  system library). The first build attempt failed
  instantly on a path error in the copied build script
  (a sed rename), fixed in the script and rerun; no
  code was involved.

## Proof (emulator): PHONE-PROOF

The emulator proof could not be completed in this
lane and is recorded as PHONE-PROOF. What happened,
in order: the server reboot advertised for 02:00 EST
had not fired by 03:15 EST (kernel still 7.0.0-48,
uptime continuous), and the host sat at load averages
of 200 to 400 with around 90 sessions from the
parallel campaign. A harness73 AVD clone (of
harness51) was created on /mnt/alphaflux-data/lulu/
emu73 and booted on port 5994 (verified free first).
The cloned userdata came up without a package
service (adb reported "Can't find service: package"
with boot_completed set); after a guest reboot and
then a full -wipe-data relaunch, zygote ran but the
package service never registered within about 20
minutes under that load, so no APK could be installed
and no surface could be driven. The emulator was shut
down clean. The stub proxy and stub provider built
for the proof were verified working from the host
itself (curl through the stub proxy returned the stub
provider's models body, and the proxy log recorded
the absolute-URI request line), so the test rig is
sound; only the guest was not.

PHONE-PROOF end-test steps, for a phone or a healthy
emulator, in order:

1. Install the 0.36.73 APK (versionCode 116); confirm
   dumpsys package net.itak.phoneagent reads
   versionCode 116 before any capture.
2. On a host the device can reach, run a logging HTTP
   proxy (the lane's stub is preserved at
   /mnt/alphaflux-data/lulu/emu73/stubproxy73.py,
   port 8899, logging to proxy-log.jsonl in the same
   folder) in front of any provider door, real or
   stub (stubprovider73.py, port 8898, answers
   /v1/models with one model).
3. In the app: Providers, Global proxy. Pick Custom
   proxy, HTTP, host = the proxy host (10.0.2.2 on an
   emulator), port 8899, Save. The editor must save
   without a refusal.
4. Add or edit a provider whose base URL is the door
   behind the proxy (http://10.0.2.2:8898/v1 for the
   stub) and tap Test connection. The test must pass
   (the stub answers its model list), and the proxy
   log must gain a request line in absolute-URI form
   for that door's /models URL. That log line is the
   proof the traffic honored the global proxy.
5. Negative leg: stop the proxy, tap Test connection
   again. It must fail in plain words and the app must
   not silently reach the door direct (the stub
   provider's own log stays silent, since nothing
   arrived direct either).
6. Set Global proxy to Direct and repeat step 4: the
   test passes and the proxy log gains nothing.

What is proven without the emulator: the resolution
and validation rules by the pa-global-proxy tests
(10 tests, including per-provider precedence, the
switch-off case, and the no-fallback refusal), the
traffic wiring by code inspection of the three
callers through the single GlobalProxy.open door,
and the full gates and release build above.

## Honest gaps

- No per-provider proxy exists yet (KG9), so the
  precedence rule is proven at the crate level and in
  the resolution code path, not against a live
  per-provider setting. When KG9 lands it passes its
  setting into the same resolve() and the same
  GlobalProxy door gains a per-provider overload.
- The editor's Test connection rides the draft spec
  directly; for an HTTP proxy with credentials the
  draft test does not install the proxy authenticator
  (the saved setting's traffic does, in
  GlobalProxy.open). A credentialed proxy can therefore
  answer 407 to the test while saved traffic works.
- SOCKS5 traffic rides java.net.Proxy SOCKS support,
  matching the original's type choice; SOCKS5
  credentials are refused by validation on both sides,
  as in the original.
- Only provider traffic honors the proxy, matching the
  original's ProviderNetwork scope. Model downloads,
  the update feed, forge connectors, and telemetry keep
  their own direct routes, deliberately: the original
  scopes the proxy to provider connections, and the
  diagnostic pulse must stay able to report a broken
  proxy.
