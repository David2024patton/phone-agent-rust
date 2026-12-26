# DRIFT 0.36.46: GitHub PAT fallback and workflow scope (NG30)

## What was ordered

Parity ledger NG30: "Original has a PAT form and
requests repo, workflow, and offline access with
refresh rotation; ours is device flow with repo and
read:user only." Build the PAT form as a fallback
sign-in road, widen the device flow scope to the
original's set where the OAuth app allows it, and
wire refresh token redemption with rotation so
stored refresh tokens are actually used (the GitHub
half of UNREAD item U23). The original's source is
GitHubAuth.kt in the AndroidHarness tree.

## What was built

### The PAT road (core/19-connector-github, pat.rs)

One module, one job: the pasted token's shape and its
validation. The shape check is the original's rule:
after trimming, the token must be non-empty and hold
no whitespace, or the form refuses with the
original's sentence, "Paste the complete personal
access token." Validation asks the API who the token
belongs to (GET /user, the health check's own call)
through the Http seam. Only an answer that names a
login validates; anything else refuses in plain
words and nothing is stored.

The shell form sits under the device flow Connect
button on the GitHub connector screen: intro line, a
masked single line field, and Connect with token.
The core validates first (nativeGithubConnectPat);
only on an ok answer does the shell store the token,
in KeyVault only, under the same "github" record the
device flow uses, clearing any stored refresh token
(a PAT has no refresh road) and marking the grant
prefs as a non-OAuth sign-in. The token is never
logged, never pulsed, and never shown; the field is
password masked. The road sits behind the named
setting github_pat_enabled (default on).

### The widened scope (core/01-config)

github_scopes now defaults to the original's set:
repo, workflow, offline_access. The original asks
for exactly these three in its device code request
("repo workflow offline_access" when its workflow
toggle is on, "repo offline_access" when off; ours
ships the workflow-included set as the default,
matching the ledger's description of the original).
read:user is dropped: the original never requests
it, and GET /user answers under the repo scope.

The platform limit, named plainly: offline_access
is not a documented GitHub OAuth scope. GitHub
issues an expiring user token and a refresh token
only when the OAuth app has expiring user tokens
turned on in its registration; the scope word
neither grants nor blocks that. The request is
built in the original's shape, the word included,
and the refresh road below engages only when a
refresh token actually arrives in a grant. Whether
the registered AlphaAide app (client id
Ov23li6UbplK4q3TxVWx) has expiring tokens turned on
cannot be settled from this lane; it settles the
first time a real device flow sign-in returns a
grant, by whether refresh_token is in it. No client
secret exists for this app and none was created:
both the device flow and the refresh grant are
public client flows that send only the client id,
exactly as the original does.

### Refresh redemption with rotation (refresh.rs)

The module follows the Forgejo crate's refresh
pattern (build_refresh_request there) shaped for
GitHub's reply reader, which accepts the JSON and
form encoded shapes alike. It builds the redemption
form (client_id, grant_type refresh_token,
refresh_token), parses the reply into a grant
(fresh access token, fresh refresh token when sent,
scope, both lifetimes), and owns the two decisions:
refresh_due (an expiry at or inside the skew
window, the original's 60 seconds, named setting
github_refresh_before_expiry_seconds) and the
failure throttle (the original's 60 seconds, named
setting github_refresh_failure_throttle_seconds).
Rotation is the storage rule the caller follows:
a done grant's refresh token replaces the spent
one in KeyVault, so a spent refresh token is never
presented twice; a grant with no new refresh token
leaves the stored one live.

Device flow replies now carry their lifetimes:
PollOutcome::Done gained expires_in and
refresh_token_expires_in, the reply reader knows
the refresh_token_expires_in key, and the poll JNI
passes both through. The sign-in sheet saves the
grant deadlines (oauth flag, access expiry,
refresh expiry, in ordinary preferences, instants
only) when a sign-in settles.

The shell redemption runs in GithubActivity on
resume: an OAuth sign-in whose access token expires
inside the skew window, with a refresh token stored
and no failure inside the throttle window, is
redeemed through nativeGithubRefresh; on done the
vault pair is replaced (rotation), the granted
scope and fresh deadlines are saved, and a
github_refresh_ok pulse fires; on failure the
failure instant is stamped for the throttle, a
github_refresh_fail pulse fires, and the sign-in is
left standing (the health check remains the surface
that reports a dead sign-in). PAT sign-ins never
refresh. Diagnostics carry the status word and the
failure kind only, never a token or a reply body,
and the new pulses (github_pat_ok, github_pat_fail,
github_refresh_ok, github_refresh_fail) carry event
names only.

### Settings

New named settings in core/01-config:
github_pat_enabled (true),
github_refresh_before_expiry_seconds (60),
github_refresh_failure_throttle_seconds (60). The
shell's refresh checks mirror the two 60 second
defaults as fallback constants, the sign-in sheet's
existing pattern for settings it cannot read
directly.

## Tests

pat_and_refresh_tests.rs adds 16 tests: the PAT
shape rules and refusal sentence, validation naming
the owner, refusal on an unnamed token and on a
401 with no token value in the error text, the
refresh request fields, rotation parsing in both
reply shapes, the no-new-refresh-token case, the
bad_refresh_token plain failure, the transport
kind, a no-leak diagnostic check, the seam round
trip, the skew rule at its edges, the expiry
arithmetic, and the throttle window. The device
flow tests were extended for the two new Done
fields (a form encoded grant carries neither).

## Proof

Emulator harness46 on ubuntu-server (own AVD clone
in emu46, port 5770), server built APK installed:
dumpsys reads versionCode 90, versionName 0.36.46
before any capture. APK sha256
2576641b7d985152b72813631f02a25218fe7d5fa98f478d2687a8e61f937e57,
140,114,179 bytes, signer 175b1863 unchanged,
readelf sweep clean on all 8 native libraries.

All three GitHub doors were pointed at a stub on
the server (stub_03646.py, log
stub-03646-log.jsonl in the lane scratch) through
the device settings file, and every token in the
proof is a fixture. No real token was used.

- PAT form: the signed out screen shows the form
  under Connect (capture cap46-1). A wrong fixture
  token drew the stub's 401 and the status line
  "GitHub's reply did not say who this token
  belongs to." with nothing stored (cap46-2). The
  fixture PAT validated, and the screen read
  "Signed in as octo-fixture." with a healthy first
  check (cap46-3); the stub log marks that GET /user
  as carrying the fixture bearer.
- Scope shape at the wire: the device code request
  in the stub log carries client_id
  Ov23li6UbplK4q3TxVWx and scope "repo workflow
  offline_access" verbatim. The sheet showed the
  stub's user code (cap46-4), the poll answered
  pending then done, and the signed in screen read
  "Scopes granted: repo, workflow, offline_access"
  (cap46-5), with the grant prefs holding oauth
  true and both deadlines stamped from the grant's
  lifetimes.
- Refresh with rotation: the stored access expiry
  was set into the past in the connector prefs and
  the screen reopened; the stub log shows a
  refresh_token grant presenting the stub's current
  refresh token, and the prefs carried fresh
  deadlines. The trick was repeated: the second
  redemption also presented the stub's current
  token, which by then was the rotated one, and the
  stub recorded zero bad_refresh_token refusals.
  A spent token cannot be replayed against the
  stub, so the second success is only possible if
  the app stored and presented the rotated token.

Captures cap46-1 to cap46-6 and the stub log sit in
the lane scratch (captures-0.36.46).

## Honest gaps

- The offline_access limit above: the scope set is
  the original's shape, but whether GitHub returns
  a refresh token for the registered app depends on
  the app's expiring tokens registration, which this
  lane could not check and did not change. The
  refresh road is proven against the stub and unit
  tests, not against live GitHub.
- GitLab's refresh half of U23 is untouched: ours
  stores GitLab refresh tokens and still never
  redeems them. U23 stays OPEN on that half.
- The original also refreshes ahead of publishing
  work and checks the account login is unchanged
  after a refresh; ours refreshes on the connector
  screen's resume only, and a refresh that lands a
  different account is not separately fenced. The
  health check after any later Check now would show
  the new login.
- The original carries a workflow toggle that drops
  the workflow scope from the request; ours ships
  the one widened set as the named setting value,
  editable in the settings file, with no in-app
  toggle.
