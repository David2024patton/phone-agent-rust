# DRIFT 0.36.109: KG37 Forgejo OAuth, built to the decision point

## What shipped

- The baked-in third party instance is gone.
  `forgejo_instance_url` now defaults to empty in
  core/01-config, and ForgejoActivity no longer carries a
  `DEFAULT_INSTANCE` fallback. Forgejo is self-hosted, so
  the instance is the user's own; no instance address
  ships in the app. Fixture instance addresses appear
  only in tests.
- New pure module `oauth_setup` in
  core/21-connector-forgejo: `assess` returns
  MissingInstance, InvalidInstance (with a plain reason),
  MissingClientId, or Ready for a given instance and
  client id; `check_instance` validates and trims the
  address (scheme required, host required, no spaces,
  length capped by the new named setting
  `forgejo_instance_url_max_chars`, default 256);
  `registration_steps` carries the steps for registering
  an OAuth application on the user's own instance,
  including the configured redirect address. Twelve new
  tests in tests/oauth_setup_tests.rs, all fixture values.
- New JNI wire `nativeForgejoSetup` in app-core
  forgejo_jni.rs returns the setup state, the plain
  sentence, and the registration steps as JSON. It makes
  no network call. Diagnostics log only the state word,
  never the instance address or the client id. The
  exchange, refresh, and health wires now run the same
  check first and refuse plainly when the instance is
  missing or unusable, before any HTTP call.
- ForgejoActivity: the signed-out screen now says no
  instance ships and nothing can connect until one is
  set, shows the registration steps (including the
  confidential client guidance below), enables the
  browser door only when an instance and a client ID are
  both present, and refuses the token door with a plain
  line when no instance is set. Tokens still live only
  in KeyVault; no client secret field exists anywhere.
- docs/connectors/forgejo.md updated to match.

## The decision point (David's call, stated exactly)

Question: what kind of OAuth application should a user
register on their own Forgejo or Gitea instance for this
app's browser sign-in?

Option A: Public client (recommended). The user leaves
the instance's confidential client option OFF when
registering the application. The app signs in with the
authorization code flow plus PKCE and holds no client
secret, exactly the shape already built here and the
shape settled for GitHub in NG30 and 0.36.46. Nothing
secret ships or is stored besides the user's own tokens
in KeyVault. This is also the registration the screen
now describes. If David picks A, no code change is
needed; the row then waits only on the phone proof
below.

Option B: Confidential client. The user registers the
application WITH the confidential option on. Forgejo
and Gitea then require a client secret at the token
exchange and at refresh. That changes real things: a
client secret setting and a secret field on the connect
screen, the secret stored only in KeyVault, the
exchange and refresh request builders gaining a
client_secret field, and new refusal wording when it is
missing. A secret entered per user on their own phone
for their own instance is workable, but it is a second
posture to build, test, and keep, and a shared shipped
secret would not be acceptable at all (none would ship).

Recommendation: Option A. A phone app cannot keep a
shipped secret secret, PKCE exists for exactly this
case, and the public posture matches every other forge
door in the app. The only cost is one line of guidance
at registration time, which this release already shows.

KG37 therefore stays OPEN in the ledger, with this
release recorded as the part that is built. It closes
when David picks the posture; on A it then needs only
the phone proof, on B it needs the secret build first.

## Honest gaps and deliberate differences

- No live call was made to any real Forgejo instance in
  this lane, by design. All OAuth behavior is proven
  against fixtures and the existing fake HTTP tests.
- The original study clone carries no Forgejo OAuth
  implementation to copy (only plugin download notes
  about Forgejo and Gitea servers), so there is no
  original behavior to diverge from here; the door shape
  follows the app's own GitHub forge shape.
- With no instance set, an agent run that asks for the
  Forgejo tools now gets read tool errors naming the
  instance instead of answers from a default third
  party server it never chose. That is deliberate.

## Phone proof (PHONE-PROOF, David's end test)

A live Forgejo sign-in can only be proven on David's
phone against his own instance:

1. Install the release APK and open Settings,
   Integrations, Forgejo.
2. Confirm the screen says no instance is set and both
   doors are off.
3. Enter the address of your own Forgejo or Gitea
   instance.
4. On that instance, register an OAuth application with
   the redirect address alphaaide://oauth, following the
   posture David picks at the decision point above, and
   paste its client ID into the app.
5. Tap Sign in with browser, approve on the instance,
   and confirm the app returns signed in with your login
   shown and the health line OK.
6. Ask the agent to list your repositories on that
   instance and confirm the real list comes back.
7. Disconnect and confirm the app shows signed out.

## Gates

Local run on this VM is the gate of record (the server
was in memory exhaustion under the campaign load).
cargo test --workspace: 1,732 passed, 0 failed, 113
suites, exit 0. cargo clippy --workspace --all-targets:
exit 0. cargo fmt --all -- --check: exit 0. Full-tree
javac: exit 0, 396 classes, log read directly. Two
earlier gate attempts failed on the environment, not
the code: the VM disk quota (error 122) stopped rustc
and javac writes mid-run, and the first test rerun saw
26 file-writing tests in untouched modules (saved,
threads, skill_command) fail with StorageFull because
the test temp dir sat on the small shared /tmp tmpfs.
The passing run sets TMPDIR to a disk-backed folder in
the lane scratch; with that, every suite passes. Logs
in scratch/gates-0.36.109-local (test3.log, clippy.log,
fmt.log, javac2.log). No APK was built and no emulator
proof was attempted under the load; the live sign-in
proof is the PHONE-PROOF above.
