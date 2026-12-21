# Drift ledger: v0.17.0, connect to all the other forges (Phase 12, forge family)

Successor to docs/DRIFT-0.16.0.md. That file's record stands
as the Phase 11 record. This file records what 0.17.0
changed: the forge family from the GitHub alternatives list
David shared landed together, at his direct order on
2026-12-20 ("Ok add a way to connect to all of them"). The
stage executes HARNESS-PLAN Phase 12 for that family, one
connector per crate, each copying the 0.16.0 GitHub
template: its own crate carrying the connector contract
(identity, tool family, auth state, health check), a
one-page case written first at docs/connectors/<forge>.md,
a connector screen in the GitHub screen's shape, tokens
only in the KeyVault, a read-tool family that loads only
when a run mentions that forge, and no write tools
anywhere. Radicle is the named exception and was not
built. The 1:1 mapping ledger (docs/MAPPING-LEDGER.md) was
updated and recounted in the same cycle; this file carries
the shape notes, the proof, and the honest remainder.

## What shipped

Five connector crates, each transport-free over an Http
trait exactly like core/19-connector-github, each with its
own named settings block in core/01-config (switch, doors,
timeout, family token estimate), each pinned by a
defaults test in the config crate:

- GitLab (core/20-connector-gitlab, 37 crate tests). The
  device authorization grant, supported since GitLab 17.1,
  with the same poll machinery shape as GitHub's (floor
  from the server interval, +5 seconds on slow_down) and
  GitLab's own error set mapped to plain words (including
  invalid_grant for an expired grant and invalid_client /
  unauthorized_client for a bad app registration). The base
  address is the gitlab_base_url setting (default
  https://gitlab.com); the API base and both OAuth
  endpoints derive from it, so a self-hosted GitLab works
  by changing one value. Scopes read_api and read_user.
  Health is GET /user (the login field is username).
  Eight read tools: projects (membership list), repository
  tree, raw file read (GitLab's raw endpoint answers plain
  text, so no base64 lives in this family), issues, merge
  requests, and pipelines.
- Forgejo (core/21-connector-forgejo, 37 crate tests). ONE
  connector for Forgejo, Gitea, and Codeberg: the instance
  address is the forgejo_instance_url setting (default
  https://codeberg.org) and the API base derives from it.
  Two doors. The browser door is the authorization code
  grant with PKCE (S256; the RFC 7636 test vector passes in
  the crate's tests), redirect URI the forgejo_redirect_uri
  setting (alphaaide://oauth), no client secret anywhere;
  it needs an OAuth application ID for the instance, which
  the shell accepts on the screen. The token door takes a
  pasted personal token and works on every running instance
  today. Device flow is NOT built: it exists in recent
  Gitea code but running instances do not reliably expose
  it (a live 1.27.3 discovery document lists only
  authorization_code and refresh_token, and its device
  endpoint answers 404). The honesty line is a crate
  constant carried onto the screen word for word: "Forgejo,
  Gitea, and Codeberg have no OAuth scopes. A token from
  them carries everything the account can do. This app
  builds no writing tools, and writing stays locked until
  the approvals stage." Eight read tools over /api/v1;
  the issues list filters pull requests out (that API mixes
  them in), file reads decode the base64 contents shape,
  and the workflow-runs tool answers plainly when an
  instance without Actions answers 404.
- Bitbucket (core/22-connector-bitbucket, 27 crate tests).
  A token door only. Bitbucket's OAuth flow needs the
  consumer secret inside the app to finish; this app
  refuses to ship a service secret, and the case page and
  the screen both say so in plain words. The door takes an
  Atlassian API token plus the account email (HTTP Basic
  over the pair; app passwords stop working at Atlassian
  in June 2026, API tokens are the live door). The email
  is a plain preference; the token lives only in the
  KeyVault; the connector implements Debug by hand so
  neither value can print. Health is GET /user on
  https://api.bitbucket.org/2.0. Eight read tools; the
  issues tool answers plainly when a repository has its
  tracker off instead of erroring.
- Azure DevOps (core/23-connector-azuredevops, 32 crate
  tests). A personal access token door only (Basic with an
  empty user and the PAT as the password). Microsoft's
  device flow exists through its identity side but tenant
  conditional-access policies routinely block it; the case
  page names it as policy-dependent and it is not built.
  The organization is the azuredevops_org setting and the
  api-version (7.1) rides every call as a named setting.
  Health is GET /_apis/connectionData. Eight read tools;
  issues are work items, reached through the two-step WIQL
  query then batch fetch, and work item descriptions pass
  through a small HTML stripper. Project is a required
  argument where the API scopes by project, stated in the
  tool descriptions rather than defaulted silently.
- SourceHut (core/24-connector-sourcehut, 17 crate tests).
  A personal token door and a deliberately minimal family:
  two read tools (sourcehut_profile, sourcehut_list_repos)
  over the GraphQL APIs at meta.sr.ht and git.sr.ht. Its
  family token estimate is 300, not 1200, because the
  family is two tools. GraphQL error arrays surface in
  plain words; nothing is faked. The screen claims exactly
  what the family reads and nothing more.

Radicle (docs/connectors/radicle.md, a case page and no
code): NOT built, the named exception. Radicle has no
accounts, no sign-in, and no OAuth of any flavor; identity
there is a cryptographic key on a peer-to-peer network, so
there is nothing for a connect button to connect to. If
David ever runs a Radicle seed node on his own server, the
case gets written against that real surface then.

## The shell

Nine Java files, all in the GithubActivity shape over two
shared pieces of chrome (ForgeBaseActivity for the page,
ForgeTokenActivity for the token doors, which validate by
health check before storing anything as connected):
GitlabActivity with GitlabSignInSheet (the device sheet;
while no client ID is registered it shows the plain
still-being-set-up sentence and no code, and that state is
the honest current state of this build), ForgejoActivity
(instance and client ID fields seeded from the settings
and editable; the browser door stays dimmed with its
reason printed until a client ID is present; the token
door sits on the same screen), OauthCallbackActivity (the
exported alphaaide://oauth landing that hands the returned
code to ForgejoActivity, which consumes and deletes it),
BitbucketActivity, AzureActivity, SourcehutActivity.
KeyVault record ids: gitlab, gitlab_refresh, forgejo,
forgejo_refresh, bitbucket, azuredevops, sourcehut.
Settings Integrations carries a row per forge under
GitHub, reusing the existing icon set. The manifest gains
the five activities (not exported) and the callback
activity with its VIEW/BROWSABLE filter.

The agent loop's registry became a composite: app-core's
agent_jni.rs routes each begin and each tool call by the
owning family's name test, GitHub included, behavior
preserved. AgentRunner builds one family state per forge
from the same prefs and vault records the screens write,
installs a family when the run's message names that forge
("gitlab"; "forgejo", "gitea", or "codeberg"; "bitbucket";
"azure devops" or "azure"; "sourcehut" or "sr.ht"), and
still installs it with no token when signed out, so the
tools answer their not-connected text. Family estimates
reach the context assembler through the begin JSON, so a
forge family's schema cost counts only when it loads.

Integration fixes the coordinator made directly, where the
lanes' edges met: the GitLab device natives and the
Forgejo exchange/refresh natives now take the shell's
saved base address and client ID as arguments (falling
back to the named settings when empty), so the screen the
user edits is the single source the flows use; and
AgentDriver's model steps now offer the merged
activeToolsJson across families instead of only the
GitHub family's list.

## Proof

- Workspace: cargo fmt clean, clippy --workspace
  --all-targets -D warnings clean, cargo test --workspace
  465 passed and 0 failed (150 of them new in the five
  connector crates, all fixture tests from recorded-shape
  JSON: no live account was used, and no account or token
  was created for David on any service).
- Build: bash app-android/build.sh green end to end. The
  APK is versionCode 25, versionName 0.17.0, 73,773,567
  bytes, signed with the AlphaAide key (SHA-256 digest
  begins 175b1863). The readelf sweep over every .so in
  the finished APK is clean: exactly the five known
  libraries, NEEDED entries only siblings and Android
  system libraries (libm, libdl, libc).
- No-secret grep: the repo tree and the built APK were
  scanned for the token shapes of every family in the app
  (GitHub's gho_/ghp_/ghu_/ghs_/ghr_/github_pat_ prefixes,
  GitLab's glpat-, Atlassian's ATCTT shape) plus generic
  secret words in the connector crates and case pages.
  Zero matches anywhere; the fixtures use obviously fake
  values.
- Emulator captures (the 0.17.0 set in app-captures,
  PNG + uiautomator XML pairs, every PNG viewed):
  70-settings-integrations and 70b-settings-integrations-
  lower (the Integrations group with all six forge rows
  and their subtitles), 71-gitlab-signed-out,
  72-gitlab-signin-sheet (the still-being-set-up sentence,
  exactly as designed for this build), 73-forgejo-signed-
  out, 74-forgejo-token-door, 75-bitbucket-signed-out,
  76-azure-signed-out, 77-sourcehut-signed-out. Every
  screen renders fully; no truncation, overlap, or blank
  list anywhere in the set.

## The honest remainder

- The GitLab client ID has not landed. The registration
  under David's GitLab account was still in flight when
  this stage integrated, so gitlab_client_id ships EMPTY
  and the GitLab screen and sheet say the registration is
  still being set up, in plain words, instead of showing a
  code. Nothing was invented. When the ID arrives it fills
  the one named setting, and the live device-code
  first-half proof (a real code request against
  gitlab.com, grant quoted, code left to expire) runs
  then; that proof is still owed, and so is David's first
  full GitLab sign-in on his phone.
- The token forges (Forgejo's token door, Bitbucket,
  Azure DevOps, SourceHut) and Forgejo's browser door are
  fixture-proven from here only. Their first signed-in
  proof is David pasting a token on his phone; Forgejo's
  browser door additionally needs an OAuth app registered
  on the instance he uses, which only the account holder
  can do.
- Small copy defect, named rather than hidden: the GitLab
  signed-out screen explains the two scopes twice, in two
  similar paragraphs (the screen copy and the crate's
  plain-words scope text both landed). It reads as a
  repeat. A one-paragraph cleanup is owed in a later
  polish pass; it changes no behavior.
- Token field placeholders on the four token screens
  render in a spaced monospace style (an EditText hint
  rendering quirk shared with the existing shell). Text
  entered is unaffected. Noted from the captures.
- Disconnect follows the GitHub pattern for every family:
  it deletes the phone's copy, and the authorization
  itself is revoked at the provider (for the token doors,
  that means deleting the token in the provider's own
  account settings; the app holds no secret it could
  revoke with). Separately, Forgejo's signed-in health
  check retries once through its refresh grant on a 401
  when the browser door issued the token, the only
  refresh-on-check behavior in the shell.
- One process note, recorded plainly: the first Forgejo
  lane worker stopped on a one-off execution-risk flag
  against reading this repository's own files and created
  nothing. The lane was re-dispatched to a fresh worker
  with the same brief and completed cleanly; the other
  lanes built in the same tree without issue. No files
  were harmed and no work was lost.
- Nothing in 0.17.0 is device-verified. The emulator ran
  the x86_64 image with its translated bridge, as with
  every build since 0.10.0; David's install and his first
  token pastes are the real-surface proof.
