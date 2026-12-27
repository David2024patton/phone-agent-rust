# DRIFT 0.36.68: ChatGPT subscription provider (KG7)

## What shipped

Parity item KG7, "ChatGPT subscription provider", is
CLOSED in this branch. The ledger count moves 55 to 54
on this branch's base (recomputed from the ledger
rows: 55 OPEN rows before, 54 after, the KG7 row alone
differing).

The original shape, read from the study clone's
repowiki 26-chatgpt-accounts.md and the four Kotlin
files (ChatGptProtocol.kt, ChatGptAccounts.kt,
ChatGptProvider.kt, ChatGptThinking.kt):

- Sign-in: authorize at
  https://auth.openai.com/api/accounts/authorize with
  dynamic client registration (client_id
  dynamic_agent_client and an agent name hint on a
  first sign-in; the issued client id plus id_token_hint
  and login_hint on a reconnect), PKCE S256, nonce,
  state, the resource parameter, and a loopback
  127.0.0.1 redirect the app itself receives. The
  callback requires exactly one state (constant-time
  compare), refuses an error parameter with its own
  wording, exactly one code, and at most one client id
  matching the reconnect registration. The issued
  registration is saved before the code exchange, so a
  later attempt can reconnect to the same account.
- Identity: the token reply's ID token is verified
  against the discovery document's JWKS: header alg
  RS256, one matching key (kty RSA, use sig or absent,
  alg RS256 or absent), the RS256 signature, then iss,
  aud/azp, exp, nbf within 30 seconds, nonce, and a
  non-blank sub. Discovery and every URL taken from it
  pass the trusted URL rule (HTTPS, auth.openai.com,
  port 443, no userinfo).
- Credentials: one store record (hostId, accounts,
  welcomeSeen) holding access, refresh, and ID tokens,
  expiry, earliest refresh time, scopes, catalog
  models, and verified models, written atomically.
  Connected means an access token plus the
  chatgpt.tokens.use.direct scope. Token merge
  requires Bearer, a non-blank access token, and an
  expires_in inside 1 to 86400 seconds; refresh and
  scope inherit on refresh replies only. Access token
  use refreshes inside 60 seconds of expiry unless the
  earliest_refresh_at gate holds a still-valid token;
  invalid_grant and invalid_client wipe the tokens.
  Sign-out wipes locally first, then revokes the
  refresh token twice with a one second delay through
  the discovery revocation endpoint.
- Models: the catalog is RESOURCE + /models, keeping
  visibility "list" entries with a non-blank slug,
  reasoning efforts from supported_reasoning_levels or
  supported_reasoning_efforts, the plan note stamped
  on. The newer-model check verifies gpt-6.1-sol,
  gpt-6-sol, and gpt-6-luna (absent from the catalog)
  with a 45 second "Reply exactly OK." inference at
  thinking low, remembering only the ones that answer
  with a completed stream and a non-blank text delta.
- Provider: id chatgpt:<clientId>, name
  "ChatGPT \u00b7 <email or Account> \u00b7 <index + 1>",
  type OPENAI_RESPONSES, base https://api.openai.com/v1.
  The request body strips max_output_tokens, user, and
  reasoning; re-adds reasoning as the resolved effort
  with summary "auto" (not for "none"); always includes
  reasoning.encrypted_content; replays stored response
  reasoning onto matching function_call items for
  legacy messages with no native state; and wraps the
  tools in one namespace item named "harness". The
  terminal output of a completed response is
  authoritative (output_item.done items when it is
  empty), and every tool call is validated strictly
  (namespace, non-blank call id, known tool name, JSON
  object arguments) before any is released. Error
  codes map through the original's requestError text
  and errorStatus table; the usage limit code is not
  retryable.
- UI: the Connected accounts panel lists accounts,
  starts or cancels sign-in, selects an account
  (refreshing its models and keeping the current model
  when offered), refreshes models, checks newer
  models, reconnects, signs out behind a confirmation,
  shows the first-connect welcome, and opens the usage
  page from the footer.

Ours, in the same shape:

- core/30-provider-chatgpt (new crate): protocol.rs
  (constants built from settings, authorize URL,
  callback, trusted URL, error mapping), idtoken.rs
  (the full validation, with RSASSA-PKCS1-v1_5
  verification hand-rolled on num-bigint and sha2),
  store.rs (the store and registration; Debug prints
  client id and connected only), credentials.rs,
  refresh.rs, models.rs, thinking.rs (the documented
  effort table, word for word), body.rs, terminal.rs,
  discover.rs. Every function is pure; the crate does
  no network and no storage.
- app-core chatgpt_jni.rs: the ureq transport and the
  eleven Core.nativeChatgpt* exports (begin sign-in,
  validate callback, finish sign-in, accounts view,
  dismiss welcome, refresh models, select account,
  access token, sign out with revocation, shape body,
  check newer models by inference). Diagnostics carry
  chatgpt.event names and counts only, never content
  and never a token value.
- Shell: ChatGptActivity (the panel) and
  ChatGptAccounts (the loopback receiver in the
  original's shape: ephemeral 127.0.0.1 port, 1 second
  accept timeout, 3 second socket timeout, invalid
  callbacks get a 400 page and do not consume the
  attempt). The store JSON lives only in the KeyVault
  under chatgpt_accounts. A connected account becomes
  a ProviderStore record with the managed id, and
  RemoteProvider refreshes the vault token through
  nativeChatgptAccessToken before a chatgpt: request,
  so a chat always runs on a current token. The
  Settings Connected accounts row opens the panel
  instead of the Phase 12 slot page.
- Backup: backup_rules.xml and
  data_extraction_rules.xml now exclude the KeyVault
  preferences file (provider_keys.xml) from backup
  and device transfer, the original's exclusion shape
  for its credential file. This also covers every
  other wrapped provider key, which rode backups
  before this release.

Settings (core/01-config, all named, nothing hard
coded): chatgpt_enabled (on), chatgpt_issuer,
chatgpt_resource, chatgpt_scopes, chatgpt_plan_scope,
chatgpt_usage_url, chatgpt_agent_name_hint
("Alpha83"), chatgpt_tool_namespace ("harness"),
chatgpt_tool_namespace_description,
chatgpt_model_note, chatgpt_verified_model_note,
chatgpt_sign_in_timeout_ms (300000),
chatgpt_refresh_skew_secs (60),
chatgpt_token_lifetime_max_secs (86400),
chatgpt_id_token_nbf_leeway_secs (30),
chatgpt_model_check_timeout_ms (45000),
chatgpt_request_timeout_ms (45000),
chatgpt_revoke_attempts (2),
chatgpt_revoke_retry_delay_ms (1000).

## Deliberate differences

- The agent name hint and the namespace description
  say Alpha83, not the original's name (the name
  scrub law). The tool namespace word itself stays
  "harness": it is part of the wire shape the plan
  endpoint expects, not a display name.
- Randomness for state, nonce, and the verifier is
  minted at the app-core seam from /dev/urandom; the
  crate's random_token only encodes 32 supplied
  bytes. The original generates them inside the
  protocol object.
- The managed provider record lives in ProviderStore
  like other providers (the original filters ChatGPT
  ids out of its saved provider list and emits account
  configs from account state instead). The record is
  managed by the Connected accounts screen: editing
  its key in the provider form is overwritten by the
  next token refresh, and signing out deletes it.
- A 401 mid-run does not force a token refresh retry
  inside RemoteProvider; the refresh happens before
  each chatgpt: request instead. The original retries
  once inside the provider when a 401 arrives before
  any stream data. Recorded as a remainder below.
- There is no settings backup export surface in this
  app that carries providers, so the original's
  export-side stripping of chatgpt: configs has no
  counterpart to apply to; the Android backup
  exclusion above covers the credential half.

## Gates

- cargo test --workspace on the server tree (identical
  code): 1,712 passed, 0 failed.
- cargo clippy --workspace --all-targets on the server
  tree: exit 0. cargo fmt --check on the server tree:
  exit 0.
- Full-tree javac locally: exit 0, 393 classes, 8
  warnings, all pre-existing kinds (bootstrap class
  path and androidx annotation scope). Log read
  directly at scratch/javac-0.36.68.log.
- The local cargo test --workspace run was killed by
  the shared host limit under the parallel campaign
  load before finishing; the server run on the
  identical tree is the gate of record. The crate
  level local run (pa-provider-chatgpt and pa-config)
  passed in full before that, including the ID token
  validation and tamper tests against a locally
  generated RSA test key.
- One defect the gates caught and this release fixes:
  the first server run failed to compile
  pa-android-core with 18 E0618 errors because the
  JNI parameter name store_json shadowed the
  store_json helper in chatgpt_jni.rs. The helper is
  renamed store_to_json; the rerun is green.
- Server release build (build-0.36.68.sh, the
  build-0.36.51.sh pattern): APK 142,444,880 bytes,
  sha256
  b8585e150728305495e3aa163b7f5605089ef4e5035728e60364ad92fa9fe366,
  versionCode 111, versionName 0.36.68, signer SHA-256
  175b1863... unchanged, all 8 native libraries
  present, readelf sweep clean (every NEEDED entry is
  in the APK or a system library).

## Proof (emulator harness68, port 5944, ubuntu-server)

- The server release APK installed on a fresh
  harness68 AVD (created for this lane because the
  clone copy was stalled by the parallel campaign
  load); dumpsys reads versionCode 111 and
  versionName 0.36.68 before any capture.
- The app launches through onboarding to the home
  screen (capture 68-1).
- The Connected accounts panel opens and renders the
  subtitle, the Add account button, the empty state
  "No ChatGPT account connected yet.", and the Limits
  & usage footer (capture 68-2).
- Tapping Add account starts the sign-in: the button
  flips to Cancel sign-in and the browser door fires
  (Chrome received the intent; its first-run screen
  and then an ANR dialog under the host load kept the
  authorize page itself from rendering, so the page
  load is not claimed) (capture 68-3).
- Returning to the panel and tapping Cancel sign-in
  stops the attempt: the status reads "ChatGPT
  sign-in stopped." and the button returns to Add
  account (capture 68-4).
- Captures live in app-captures/captures/68-*.

## Honest gaps

- Live sign-in is PHONE-PROOF. The emulator has no
  ChatGPT account and no browser sign-in can complete
  there, so the OAuth round trip against
  auth.openai.com was not driven end to end. The wire
  shapes are proven by the crate tests (authorize URL
  parameters, callback acceptance and refusal, ID
  token validation with a real RSA signature and
  tamper refusal, credential merge rules, refresh
  decisions, catalog parsing, body shaping, terminal
  validation) and the panel is proven on the emulator.
  End-test steps for David's phone:
  1. Install the release APK and open Settings,
     Connected accounts. The panel shows "No ChatGPT
     account connected yet." with an Add account
     button.
  2. Tap Add account. The browser opens on
     auth.openai.com; sign in with a ChatGPT account
     that has plan access and allow the plan usage
     scope.
  3. The browser returns to the app through the
     loopback page ("Return to Alpha83"), the welcome
     dialog shows, and the account row lists the
     account email with its plan models.
  4. Tap Use this account, then start a chat: the
     reply streams from the plan, and the provider
     pill names the ChatGPT account.
  5. In the account row, Refresh models updates the
     model count; Check newer models reports its
     result line.
  6. Sign out from the row and confirm: the account
     reads Not connected, the managed provider record
     is gone, and a chat can no longer pick it.
- The 401 forced-refresh retry inside a run (above)
  is not built; a token that expires mid-run fails
  that run with the reconnect wording, and the next
  run refreshes first.
- The original refreshes connected accounts once at
  app start; ours refreshes on panel open (the
  accounts view does not refresh, but Refresh models
  and any chatgpt: request do). No background refresh
  exists in either.
- Usage limits are the original's shape too: the
  panel links to the ChatGPT usage page; neither app
  reads live plan limits from an API.
