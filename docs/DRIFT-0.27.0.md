# DRIFT 0.27.0: the task menu shows who you are signed in as

One change, ordered by David from his phone on 2026-12-21:
the QuickMenu's static GitHub row read "GitHub" no matter
what. It should show exactly which account he is signed in
with, and the icon should be whatever program he signed in
with.

## What the row is now

The static GitHub row is gone. In its spot, same look and
same menu order, QuickMenu now builds live connection rows
at open time from ForgeConnections, a display-only reader
with one job:

- One row per forge with a stored sign-in, in the sign-in
  list's order (GitHub, GitLab, Forgejo, Bitbucket, Azure
  DevOps, SourceHut). The row carries that forge's real
  logo (the 0.26.0 vector marks), the signed-in account as
  the main line, and the forge name as the second line.
  Tapping the row opens that forge's own screen.
- When no account label is stored for a signed-in forge,
  the forge name alone is the main line. An account is
  never guessed.
- When nothing is signed in, a single "Sign in" row takes
  the spot and opens the sign-in list.

A forge counts as signed in exactly the way its own
screen decides it: a token stored in KeyVault under the
forge's record. The menu reads stored state only. It
makes no network call and never blocks on one.

## Where the account label comes from

No new capture plumbing was needed; the label was
already being captured and only lacked a reader. Each
connector's health check resolves the account (GitHub
GET /user field login, GitLab GET /api/v4/user field
username, Forgejo GET /api/v1/user field login,
Bitbucket GET /2.0/user field display_name, Azure
DevOps connectionData field authenticatedUser.
providerDisplayName, SourceHut meta GraphQL field
me.canonicalName). The JNI health calls return it as
"login", and the Java sign-in flows already store it at
sign-in time and again on every manual health check, as
plain data in the forge's own preferences file beside
its connection state (github_connector key login,
gitlab_connector key gitlab_login, forgejo_connector
key forgejo_login, bitbucket_connector key
bitbucket_login, azure_connector key azure_login,
sourcehut_connector key sourcehut_login). Tokens live
only in KeyVault, in a different store; labels never
touch diagnostics. ForgeConnections reads those same
stores, using the forge screens' own public accessors
where they exist.

## The repo line: not shown, because no repo attachment exists

David's order asked for the repo the current chat is
working in as the second line. A full sweep of the Java
shell and the Rust core found that the app has no
per-chat repo, project, or workspace attachment to read:
the thread record carries id, title, model, provider,
system prompt, and messages, and nothing else; the
GitHub write tools take owner and repo as per-call
arguments from the model and keep prepared changes in
an in-memory store keyed by prepare id, not by chat;
the one workspace is a single global name string. So
the second line shows the forge name instead, and no
repo concept was invented for this release. When a
chat gains a real repo attachment, the row has a place
for it.

## Proof, and the seeded capture disclosed

Emulator (AVD harness on ubuntu-server), captures in
app-captures/captures/, viewed by the builder:

- 166: the menu in the signed-out state. The "Sign in"
  row sits exactly where the GitHub row was; the rest
  of the menu is unchanged.
- 167: the menu with a connection present. The row
  shows the GitHub logo, the account line, and the
  GitHub name under it. Tapping the row opened the
  GitHub screen, which read the same stored state.

The emulator holds no real sign-in, so capture 167's
state was seeded by hand into the emulator's app data
only: a fake token record in the vault's fallback form
and the plainly fake login "seeded-capture-account" in
the GitHub preferences file. No real account, token, or
credential was used, and the seed was deleted from the
emulator after the capture, leaving it signed out as
found. David's first menu open on his own phone, with
his real sign-ins, is the closing proof.

## Gates

980 workspace tests passed, 0 failed; clippy and fmt
clean (no Rust changed; the change is two Java files,
one new). Readelf sweep of the finished APK: six
libraries, NEEDED entries only sibling or Android
system libraries. Signer is the AlphaAide key, cert
SHA-256 begins 175b1863. No-secret grep clean; the
seed values exist nowhere in the repo or the APK. APK
104,568,726 bytes against the 104,857,600 feed limit.
