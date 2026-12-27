# DRIFT 0.36.82: local git family and shell family remainder (KG22)

What shipped, per tool, and where ours deliberately
differs from the original. Build 125 placeholder;
the final version code is assigned at landing in
landing order.

## The git family (core/30-tools-git, pa-tools-git)

One module per tool, ported from the original's
GitTools.kt command shapes:

- git_status: `git -C <root> status --short
  --branch` under the shared base arguments
  (`-c safe.directory=* -c gc.auto=0
  -c maintenance.auto=false`). Read-only.
- git_diff: establishes the repo first
  (`rev-parse --git-dir`), then the working tree,
  staged, or single-file diff at the named caps.
  Read-only.
- git_log: oneline log at the named default (20)
  and cap (100). Read-only.
- git_show: show at HEAD or a named ref, with the
  no_patch argument shape. Read-only.
- git_branch: branch listing with the current
  branch marked. Read-only.
- git_commit: stages everything with the .harness
  any-depth exclusion pathspecs (add and cached
  diff, both glob forms), sweeps tracked .harness
  artifacts out of the index before and after,
  auto-configures the commit identity when git
  reports none (repo local first, then the global
  fallback file), and commits. World-acting.
- git_branch_manage: create, delete (with the
  unmerged refusal kept), and rename. World-acting.
- git_checkout: branch switch, branch create and
  switch, and path restore. World-acting.
- git_push: resolves HEAD, checks
  branch.<branch>.merge, re-pushes with -u when the
  upstream does not cover HEAD. World-acting.
- git_pull: ff-only (default), merge, and rebase
  modes. World-acting.

Shared roads: every run goes through the crate's
runner seam onto the workspace road (the shell the
workspace family already uses, with the same
provisioned gitconfig and GH config exports), the
index-lock retry with doubling delays, and the
dubious ownership self-heal (adds the directory to
the provisioned gitconfig and runs once more). Exit
127 answers with the original's sentence: "git is
not available here. Install the Linux environment
(Settings -> Terminal -> Install) first."

Proof: the crate's unit tests pin every command
string; tests/real_git.rs runs the whole family
against the host's real git binary through the
production runner (init, status, commit with the
.harness file proven excluded, log, show, branch
create, checkout, diff, restore). On the emulator
the Tools screen renders the family and its
settings save round trip is proven (below).

REMAINDER (the row's honest part): no working git
binary runs under the app on device today. NG28
and NG29 established that a static glibc git is
killed by the app seccomp policy and a bionic NDK
git segfaults at the end of clone. Nothing in this
release changes that: on a phone, every git tool
will reach the exit-127 sentence until a git build
that survives the app sandbox is provisioned. That
provisioning is a binary problem, not a tool
problem, and it is not faked here: no on-device
clone or commit proof is claimed.

## The shell family (core/31-tools-shell, pa-tools-shell)

One module per tool, the MAPPING-LEDGER Part 3
remainder beyond foreground Bash:

- shell_background: starts a job through the
  workspace shell road; jobs live in a file store
  at <workspace>/.harness/bg (jobs.json index, one
  log and one exit file per job), so a job's state
  survives the app process. A start asked to ride
  the shizuku or root access word refuses plainly
  instead of silently falling back to the app road.
  World-acting.
- bg_list: chat, workspace, and all scopes, the
  800 char log tail and 100 char command preview
  caps. Read-only. Deliberate difference: the
  original partitions pre-boot jobs under a stale
  heading computed from the device boot time; ours
  lists the same jobs with their recorded state
  and no stale partition.
- bg_kill: kill by id with the named wait for the
  exit record. World-acting.
- pkg_install, pkg_search, pkg_list: the original's
  package name validation and its exact
  environment-not-ready sentence. They ride a
  package backend seam (command templates as named
  settings, empty by default). Deliberate
  difference: no package backend is provisioned in
  this build (the original's Linux environment is
  not part of this app), so until a backend is
  configured the three tools answer
  environment-not-ready and log the
  shell_tools.pkg_backend_missing diagnostic.
  pkg_install is world-acting; search and list are
  read-only.
- read_logcat: the logcat program as a named
  setting, 200 lines default, 5,000 cap, the named
  timeout. Read-only.
- device_owner_shell: class sensitive. The device
  owner route is a named setting whose value in
  this build is "none": the tool refuses plainly
  and runs nothing, because no device owner
  enrollment exists in this build. A named "shell"
  test route exists for host tests and labels its
  output as the ordinary shell road.
- android_sdk_install: builds the original's plan
  (base packages openjdk-21, d8, apksigner, aapt2,
  gradle on request, API level clamped to the
  named 26 to 35 band, 34 default) and rides the
  package seam. Deliberate difference: the
  android.jar download the original performs rides
  its Linux environment setup; here the run states
  plainly that the jar step is not part of it.
- env_status: workspace, shell, git, and toolchain
  probes with the named caps. Read-only.
- doctor: line-by-line health report; workspace
  writable, shell runs, git present, and the
  background store are hard checks; git identity
  and logcat are notes. Read-only.

## Wiring and settings

Both families follow the standing family shape:
contract tables in the crates, settings in
core/01-config (masters, per-tool toggles with
read tools on and acting tools off by default,
caps, the git identity name and email, the package
backend templates, the SDK plan values, the device
owner route word), registries in app-core
(git_jni.rs, shell_jni.rs) inside the agent
MultiRegistry with begin shapes, resume family
mapping, and family token estimates, Pal known
families git_tools and shell_tools, AgentRunner
keyword and Pal selection, and Git tools and Shell
tools sections in the Chat tools screen. Every new
module carries the family diagnostics (Beacon
event names only, never content) and its lint
tests from birth.

## Gates and proof

- cargo test --workspace: exit 0, 1,786 passed, 0
  failed (local run on this VM; the identical tree
  was sha256 verified on ubuntu-server, whose own
  run did not finish under the night's shared load,
  so the local run is the gate of record).
- cargo clippy --workspace --all-targets: exit 0;
  warnings only, all pre-existing, none in the new
  code. cargo fmt --check: exit 0. Full-tree javac:
  exit 0, 389 classes, 0 errors, log read directly.
- Server release build on ubuntu-server: APK
  142,494,032 bytes (under the 140 MiB feed cap),
  versionCode 125, versionName 0.36.82, signer
  SHA-256 175b1863... unchanged, 8 native
  libraries, readelf NEEDED list exactly the
  expected set, and a strings sweep finding zero
  hits for the old AndroidHarness name.
- Emulator proof on the lane's own AVD clone
  harness82 (ubuntu-server, port 6084, cold boot):
  install Success; dumpsys showed versionCode 125
  and versionName 0.36.82 before any capture. The
  home screen renders; Settings, Chat tools renders
  every family; the Git tools section shows its
  master on, the family text, and the read tools
  on with git_commit off (the designed defaults);
  the Shell tools rows all render with their
  designed defaults. Toggling Git commit on and
  re-entering Chat tools read it back on: the
  native settings save round trip works on device.
  Captures 07, 12, 15 to 20 in the lane scratch.
- Environment note, not a finding against this
  build: cold starts on the shared server threw
  "isn't responding" dialogs while the host sat at
  load 300 to 450 with about 100 emulator
  processes; the ANR traces show the app main
  thread waiting on page faults and binder calls
  (ARM translation under IO contention), and a
  warm relaunch ran clean. The same first-launch
  behaviour is worth a phone check at landing.

## PHONE-PROOF still owed

- A git tool answering on a real phone once a
  sandbox-surviving git binary is provisioned
  (the remainder above).
- shell_background, pkg, logcat, env_status, and
  doctor answers inside a live agent run on a real
  phone; the emulator proved the surfaces and the
  settings road, and the crate tests prove the
  tool outputs against fakes and the host shell.
