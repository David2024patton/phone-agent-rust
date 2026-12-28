# Drift ledger: v0.16.0, GitHub sign-in (Phase 11 pulled forward)

Successor to docs/DRIFT-0.15.0.md. That file's record stands
as the Phase 5 record. This file records what 0.16.0 changed:
GitHub sign-in landed ahead of Phases 6 to 10, at David's
direct order on 2026-12-20 ("We need to make sure we can
login with GitHub. That's the whole point of this"). The
stage is HARNESS-PLAN Phase 11 steps 1, 2, 3, 5, and 6, and
the read half of its gate. Step 4 (write tools behind
approvals) stays in its place behind Phase 7. The reorder is
written into HARNESS-PLAN as a Settled entry, and the 1:1
mapping ledger (docs/MAPPING-LEDGER.md) was updated in the
same cycle; this file carries the shape notes, the proof,
and the honest remainder.

## What shipped

The connector contract (new crate core/19-connector-github,
pa-connector-github): what every connector must provide
(identity, tool family, auth state, health check), so GitHub
is the template later connectors copy. The crate is
transport-free: it owns the device flow logic and the API
shapes, and an Http trait is the seam the shell's transport
implements.

- Device flow: the code request is built from the named
  settings (github_client_id, github_device_code_url,
  github_token_url, github_scopes), the response parses into
  a grant (user code, verification URI, device code, expiry,
  interval), and the poll side is a state machine: a
  PollClock that never polls faster than the floor
  (github_poll_interval_floor_seconds, 5) and adds 5
  seconds on slow_down, and a response parser mapping
  authorization_pending, slow_down, expired_token,
  access_denied, and the incorrect-code family into plain
  words. A refresh token is stored whenever the flow returns
  one; the app was registered on 2026-12-20, before GitHub's
  2027 expiring-token cutoff, so tokens should be classic.
- Named settings in core/01-config for every value: the
  switch (github_enabled, default on), the client ID
  (github_client_id, shipped default
  Ov23li6UbplK4q3TxVWx, the public ID of the org-owned
  AlphaAide OAuth app, editable because anyone may register
  their own), both endpoints, the API base
  (https://api.github.com), the scopes, the poll floor, the
  code lifetime (900 seconds), the request timeout (20,000
  ms, the provider connect and probe precedent), and the
  family token estimate (github_family_token_estimate,
  1200: eight tools at roughly 150 tokens of schema each).
  The scopes setting carries the honesty note in its doc
  comment.
- Scopes: repo and read:user. The sign-in screen carries
  the honesty line verbatim: "GitHub grants one repo scope
  that covers reading and writing. This app builds no
  writing tools, and writing stays locked until the
  approvals stage." GitHub has no read-only repo scope for
  OAuth apps; the fence is our code plus the later approvals
  gate, never a claim that the token cannot write.
- Token storage through the existing KeyVault (Android
  Keystore wrapped, record ids github and github_refresh).
  Login and scopes live in ordinary preferences; they are
  not secrets. The token never appears in a log, pulse,
  file, or diagnostic: the poll JNI path logs only the
  status word, parser and transport error strings are
  discarded in favor of fixed plain-words sentences on the
  sign-in path, and the agent registry holds the token only
  in run memory.
- The connector screen (GithubActivity): signed out, what
  connecting does, the scopes in plain words, the honesty
  line, Connect. The sign-in sheet (GithubSignInSheet) is in
  the app's sheet family (SheetUi card, the UpdatePrompt
  pattern): the user code large with a Copy button, an Open
  github.com/login/device button, a waiting state that
  polls at the server-given interval, cancel that stops
  polling, and plain-words results for success, expiry
  (with a fresh-code Try again), and denial. Signed in: the
  account login, the scopes granted, the health check
  (GET /user) result with its time, Check now, and
  Disconnect. Disconnect deletes the local token and states
  plainly that the authorization itself is removed at
  github.com/settings/applications, because revoking it from
  the phone would need the client secret this app
  deliberately does not hold.
- The four Phase 11 slots (chat header, home header, quick
  menu, Settings Integrations row) now open the connector
  screen. Pulses: github_signin_ok, github_signin_denied,
  github_disconnected, github_health_ok, github_health_fail
  (names only, through the existing pulse path).
- Read tools registered into the agent loop's registry as
  the GitHub family: github_list_repos, github_list_files,
  github_read_file, github_list_issues, github_read_issue,
  github_list_pull_requests, github_read_pull_request,
  github_workflow_runs. All read-only; no write tools of
  any kind. The registry seam changed to carry it:
  ToolRegistry::lookup now receives the call arguments, and
  AgentSession accepts an installed registry
  (set_registry), defaulting to the honest empty one. The
  session trail wording is generic now (a real tool's error
  is a real answer, not the no-tools sentence); the fed-back
  text is unchanged in shape. The shell loads the family
  only when the run's message mentions GitHub: the begin
  JSON carries github_tools and, when a token exists,
  github_token; the assembly charges the family at
  github_family_token_estimate (the config JSON now carries
  that key); remote and routed steps offer the tool
  definitions through the request builder's tools field.
  Signed out, the GitHub tools answer with the plain
  not-connected text, fed back to the model like the
  empty-registry answer. Grouping, plan mode, and the
  router are untouched and ride over the family as before.

## Proof

- Rust tests: 310 workspace tests green, 0 failed. The new
  crate carries 31 (poll machine against fixtures for
  pending, slow_down with the interval growing by 5,
  success with and without a refresh token, expired,
  denied, and the incorrect-code family; device code parse;
  each read tool against recorded-shape GitHub API JSON
  fixtures through a fake transport; health ok and 401).
  The agent loop gained session tests proving an installed
  registry resolves calls with their arguments, feeds the
  outcome back, records the tool events, and still folds
  consecutive same-name calls; the default registry still
  answers the no-tools text.
- Gates: cargo clippy --workspace --all-targets with
  -D warnings exits clean, cargo fmt --check clean,
  app-android/build.sh green (versionCode 24, versionName
  0.16.0). The readelf sweep on the finished APK is clean:
  libphoneagent needs only libllama, libdl, libc; the ggml
  and llama libraries need only their siblings and libm,
  libdl, libc. No libomp, no libc++_shared.
- No-secret grep (the Phase 11 gate): a search for GitHub
  token shapes (gho_, ghp_, ghu_, ghs_, ghr_, github_pat_
  prefixes with real lengths) over the repo tree and the
  built APK found zero matches. The only credential-shaped
  string in the tree is the public client ID, in the config
  default and its pinning test, where it belongs.
- Live first half, from this VM: a real POST to
  https://github.com/login/device/code with the shipped
  client ID and scopes repo read:user returned a real grant
  (user code F1EF-4F41, verification URI
  https://github.com/login/device, expires_in 899,
  interval 5). The code expired unused; no authorization
  was attempted, because completing one needs David.
- Live through the shipped app, on the emulator (AVD
  harness, this build installed): the connector screen
  rendered signed-out with the honesty line (capture 67),
  and Connect opened the sign-in sheet, which made its own
  real device code request and showed a real code
  (1E32-9DCA) in the waiting state (captures 68 and 69,
  PNG and XML, in the app-captures set; all three viewed by
  the coordinator). Cancel stopped the polling and returned
  to the connector screen. That code also expired unused.

## Honest remainder

- The remaining proof is David's: the first full sign-in on
  his phone, finished with his own GitHub approval. Until
  then the signed-in half of the connector screen (account,
  scopes, health result, disconnect) is proven by code,
  tests, and the health path's fixtures, not by a live
  signed-in capture. The release notes say this plainly.
- The expired and denied sheet states are implemented and
  the poll outcomes behind them are fixture-tested, but
  they were not screen-captured: expiring a real code takes
  its full 15 minutes and a denial takes a human at
  GitHub's page. No simulation hook was built into the
  shipped app to fake them.
- The local provider path cannot carry tool definitions:
  the local seam takes one prompt and produces text only,
  so ChatEngine drops the tools there with a diagnostic
  line naming why. Remote steps carry them for real;
  compaction steps and the reroute path carry none (the
  routed path drops tool plumbing, as recorded in 0.15.0).
  A local model in a GitHub run can therefore not call the
  family in this build; the registry would answer if a call
  ever arrived.
- A handful of limits inside the crate (per-page counts of
  30 and 10, the 8,000 character file truncation, the 5
  second slow-down step) are named constants in
  core/19-connector-github rather than pa-config settings.
  They are named and documented, not buried literals; they
  are the candidates if David wants every such value in the
  settings surface.
- The crate's PollClock is unit-tested but the JNI poll is
  single-shot by design: the sheet owns the cadence and
  applies the interval and the slow_down growth from the
  status words the core returns. The health export reads
  the login with one extra GET /user in app-core, because
  the crate's HealthReport carries it inside its detail
  sentence; the reply is parsed in memory only.
- In the mapping ledger, their github_file row is counted
  PRESENT through our family under different names; their
  github_api (generic door) and github_search stay NOT-YET,
  and github_create_pull_request stays NOT-YET with the
  rest of Phase 11 step 4.
