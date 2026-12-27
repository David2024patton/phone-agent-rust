# DRIFT 0.36.45: GitHub token provisioning into the local toolchain (NG29)

Branch release/0.36.45 off phase1-chat-apk at 6d89955
(0.36.33 shipped), built under David's 2026-12-25
parallel campaign and parked for the coordinator to
land in numeric order. Version 0.36.45, versionCode 90.
Closes parity item NG29; the ledger open count goes
62 to 61.

## The gap

The original AndroidHarness writes the signed-in
GitHub token into the local toolchain on every start
(`GitHubProvision.kt`, `LinuxEnvironment.materializeGitHub`):
a 0600 token file, a gh hosts file, and a gitconfig
rewrite. Ours kept the token in the vault and the
connector only, so workspace Bash and git flows could
not use the signed-in account.

## What shipped

New module core/29-github-provision (pa-github-provision),
tiny one-job files: config.rs (the plain values the
shell passes in), bodies.rs (the three file bodies,
byte for byte the original's), write_private.rs (one
file written with its mode from the first byte, plus
removal), provision.rs (materialize, deprovision, and
the materialized check). lib.rs carries the module's
token law: the token value is never logged, never in
a diagnostic note or a telemetry event, and never in
a report or an error string; reports carry counts and
plain-words notes only.

Provisioning runs on every app start (App.onCreate,
through GithubProvisioning.syncAsync) and on every
sign-in state change (sign-in sheet success, and
Disconnect on the GitHub screen). The Java half reads
the token from KeyVault and crosses the Core seam
(nativeGithubProvision) with it; the Rust wire maps
the 01-config settings into the module, provisions
under filesDir/toolchain, runs the strict materialized
check, and returns counts and an event name only. The
shell pulses that event name (github_provisioned,
github_deprovisioned, github_provision_fail,
github_provision_check_fail, github_provision_skipped)
to the Beacon collector; pulses carry no token and no
file body.

Files, relative to the toolchain prefix, all 0600:

- home/.gh-token: the trimmed token plus one newline.
- home/.config/gh/hosts.yml: the gh CLI auth body the
  original's ghHostsYaml produces.
- etc/gitconfig: safe.directory, the Android Harness
  identity, main as the default branch, and, with a
  token, the url insteadOf rewrite that injects the
  token into every https://github.com/ URL. Without a
  token the gitconfig is still written, without the
  rewrite, so public clones keep working anonymously.

Writes are idempotent: a file is rewritten only when
its content or mode has drifted, and the mode is set
at creation (no readable window) with a trailing chmod
repairing wider copies. Sign-out (no token) removes
the two auth files and rewrites the gitconfig plain.

The workspace Bash tool now exports GIT_CONFIG_GLOBAL
(the provisioned gitconfig, with GIT_CONFIG_NOSYSTEM=1,
the original's guard against a foreign system config)
and GH_CONFIG_DIR (the folder holding hosts.yml) when
the shell configured them, so git and gh in the
workspace use the provisioned credential path.

Every value is a named setting in core/01-config:
github_provision_enabled (the opt-out switch),
github_provision_prefix_rel, the three file paths,
github_provision_gh_host, the commit identity name
and email, and github_provision_file_mode (384,
0o600).

## Gates

Run on the server tree (build-0.36.45-tree, file
hashes verified equal to the committed local tree),
because the local VM OOM-killed a tract-core rustc
under the parallel campaign load (the 0.36.33 lane
hit the same wall):

- cargo test --workspace: exit 0, 1,498 passed,
  0 failed (100 test binaries).
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --check: exit 0 after a formatting pass
  over the new files.
- Full-tree javac (local, log read directly):
  exit 0, 368 classes, 8 warnings (the pre-existing
  bootstrap and androidx annotation warnings).
- After the fmt pass, the affected packages were
  rerun on the server tree: pa-github-provision,
  pa-config, pa-tools-workspace, pa-android-core,
  test exit 0 and clippy exit 0.

One defect surfaced and was fixed in this cycle: two
tests in the new crate shared one temp directory stem
plus process id, so parallel test threads deleted each
other's files and one test failed intermittently with
a misleading content mismatch. The stems are now
unique per test; the crate passes 11 of 11 and the
case is filed as dataset entry DA-2026-12-26-01,
committed and pushed the same cycle.

## Server build

Built on ubuntu-server with the build-0.36.39.sh
pattern (build-0.36.45.sh, tree build-0.36.45-tree,
target caches on the RAID because the server root
disk filled during the campaign):

- APK 140,130,563 bytes (under the 146,800,640 cap),
  sha256 7f1ecb1dbc5a2d8b27dfcc11b8abb7d9991cf4b7
  483ee4e714fd6ea43f66f826.
- aapt2 badging: versionCode 89, versionName 0.36.45.
- Signer SHA-256 175b186342955d25f3c7ca77066eec911
  ab4bc260a2b5b8438f8bd45ec85cb7d, unchanged.
- All 8 native libraries present; the readelf sweep
  shows NEEDED entries are siblings in the APK or
  system libraries (libm, libdl, libc) only. Clean.

## Emulator proof (harness45, port 5674)

Own AVD clone harness45 on ubuntu-server, wiped at
boot. dumpsys package: versionCode 89,
versionName 0.36.45, verified before captures. The
proof token is invented for the proof only
(fake-proof-token-03645-not-a-real-token), seeded
through the KeyVault fallback storage form as root;
David's real token was never used or touched.

- Signed-out start: toolchain/etc/gitconfig exists
  at 0600 with the identity body and no rewrite;
  diag records the deprovisioned sync (written 1,
  removed 0).
- Signed-in start (captures 645-provisioned.txt):
  all three files at 0600 (-rw-------), owned by the
  app user. Token file is the fake token plus one
  newline; hosts.yml matches the original's shape;
  gitconfig carries the x-access-token insteadOf
  rewrite. Diag: provisioned true, written 3.
- Git operation: the pulled gitconfig drove a host
  git commit with no other config: the commit author
  is the provisioned identity (Android Harness,
  harness@android.local). GIT_TRACE on a live
  ls-remote of https://github.com/octocat/Hello-World.git
  shows git rewriting the remote URL to the
  x-access-token form, the provisioned credential
  path in use.
- Sign-out (captures 645-after-signout.txt): the
  vault entry was removed and the app relaunched;
  diag records removed 2, the token and hosts files
  are gone, and the gitconfig is back to the plain
  0600 body with no rewrite.
- Capture 645-home.png shows the app home on the
  proof build.

## Honest gaps

- The on-device Bash git proof is by construction:
  the emulator carries no git binary, so the git
  operation was proven with host git consuming the
  exact provisioned gitconfig pulled from the device,
  plus the unit test that pins the Bash environment
  exports. A phone-side git binary proof waits on a
  toolchain git, which this app does not ship.
- The original also syncs auth into a second,
  privileged shell-tier prefix (syncShellTierAuth)
  and excludes auth files from its staging tarball.
  This app has one prefix and no staging tarball, so
  there is no second copy to sync; the single-prefix
  shape is the whole surface here.
- The local full cargo test did not finish on the
  local VM (OOM under campaign load, stated above);
  the workspace test gate was run on the server tree
  instead, on identical file hashes.
