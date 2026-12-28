# DRIFT 0.36.105: GitLab refresh token rotation (U23, GitLab half)

## What was ordered

Parity ledger U23: "Whether ours rotates GitHub and
GitLab refresh tokens on expiry the way the original
does." The GitHub half closed in 0.36.46 with NG30.
The GitLab half stayed open: ours captured and stored
the GitLab refresh token at sign-in but never redeemed
or rotated it, while the original does rotate. Build
exactly that half, mirroring the GitHub forge shape.

## What was built

### Refresh redemption with rotation (core/20-connector-gitlab, refresh.rs)

One new module, one job, mirroring the GitHub crate's
refresh module from 0.36.46. It builds the redemption
form (client_id, grant_type refresh_token,
refresh_token; no client secret exists for the GitLab
app and none is sent, the device flow app is a public
client), parses the reply into a grant (fresh access
token, fresh refresh token when sent, scope, both
lifetimes), and owns the two decisions: refresh_due
(an expiry at or inside the skew window) and the
failure throttle. Rotation is the storage rule the
caller follows: a done grant's refresh token replaces
the spent one in KeyVault, so a spent refresh token is
never presented twice; a grant with no new refresh
token leaves the stored one live.

The token endpoint is built from the instance base URL
(`{base}/oauth/token`, the crate's existing token_url
builder), so gitlab.com and a self-hosted GitLab
refresh the same way. The shipped GitLab OAuth
Application ID stays the named setting gitlab_client_id
(its public default was already in the tree); nothing
about it changed in this release.

Named settings in core/01-config, beside the GitHub
pair: gitlab_refresh_before_expiry_seconds (60) and
gitlab_refresh_failure_throttle_seconds (60).

### Lifetimes on the device flow poll

PollOutcome::Done now carries expires_in and
refresh_token_expires_in, the reply reader knows the
refresh_token_expires_in key, and the poll JNI passes
both through. The sign-in sheet saves the grant
deadlines (access expiry, refresh expiry, in ordinary
preferences, instants only) when a sign-in settles.

### The shell redemption (GitlabActivity)

On resume, an OAuth sign-in whose access token expires
inside the skew window, with a refresh token stored
and no failure inside the throttle window, is redeemed
through nativeGitlabRefresh; on done the vault pair is
replaced (rotation) and the fresh deadlines are saved,
and a gitlab_refresh_ok pulse fires; on failure the
failure instant is stamped for the throttle, a
gitlab_refresh_fail pulse fires, and the sign-in is
left standing (the health check remains the surface
that reports a dead sign-in). Diagnostics carry the
status word and the failure kind only, never a token
or a reply body. Disconnect clears the grant deadlines
with the rest of the session preferences, as before.

Tests: refresh_tests.rs in the GitLab crate (11 tests)
covers the request fields, rotation in both reply
shapes, the no-new-refresh-token case, the invalid_grant
failure, the transport kind, the no-leak diagnostic,
the seam round trip against the fixture transport, the
due rule, the expiry math, and the throttle. Every
token value in tests is a fixture string; no live
GitLab call was made with any real credential.

## Deliberate differences and honest gaps

- GitLab error wording: GitLab names a spent refresh
  token invalid_grant (GitHub also uses
  bad_refresh_token); both words map to the same plain
  sentence. No other GitLab refresh behavior was found
  in the original study tree to port: the original's
  GitLab refresh is the generic OAuth rotation the
  GitHub half already mirrors.
- No GitLab write tools were built. The GitLab
  connector stays read-only, as before; this release
  touches only token renewal.

## PHONE-PROOF: live GitLab refresh

A live sign-in and refresh stay David's end test on
his phone, because no real GitLab credential may be
used by a build lane. Exact steps:

1. Install the landed build, open the GitLab connector
   screen, and Connect. Finish the device flow on
   GitLab's page with a real account.
2. Confirm the screen shows Signed in as your login.
3. Wait for the access token to near expiry (GitLab
   access tokens live about two hours), or set the
   phone clock forward past the stored deadline, then
   reopen the GitLab screen.
4. Expected: the screen still shows Signed in, the
   health check passes on Check now, and the diag log
   carries "gitlab: refresh redeemed, tokens rotated"
   with a gitlab_refresh_ok pulse, with no new sign-in.
5. Negative check: disconnect, reconnect, and confirm
   sign-in still works from a fresh grant.

Emulator proof was not run for this lane; the fixture
integration tests are the proof of record for the
refresh logic, and the live road is the PHONE-PROOF
above.
