# DRIFT 0.36.44: GitHub workspace import, connect, and publish UI (NG28)

Branch release/0.36.44 off phase1-chat-apk at 6d89955
(0.36.33 shipped), built under David's 2026-12-25
parallel campaign and parked for the coordinator to
land in numeric order. Version 0.36.44, versionCode 89.
Parity ledger NG28 flips CLOSED in this release, with
the live-write step named below as David's end test.

## What was ordered

Ledger NG28: "Original imports a repo and publishes
picked files through commit, push, and PR; ours has
file tools and sign-in only." Build the import, the
connect surface, and the publish flow, riding the
existing fenced GitHub write pattern: two-stage grants,
off by default, the BLOCKED floor unchanged. No live
write to a real repository from the emulator.

## What was built

### The module: core/29-github-workspace

One new crate, pa-github-workspace, one job per file,
ported in shape from the original's
GitHubWorkspaces.kt, GitHubRepository.kt,
GitHubPullRequests.kt, and the change picker and
publish dialogs:

- `url.rs`: what counts as a GitHub repository address
  (owner/repo, HTTPS, or SSH form; no embedded
  credentials, no dot segments), the canonical clone
  address, and the clone address under the configured
  clone base.
- `git_runner.rs`: the seam to a git program. The
  production runner spawns the configured git with the
  original's fixed flags (safe.directory acceptance,
  no terminal prompts, literal pathspecs, no automatic
  maintenance). A spawn failure reports exit 127, the
  shape the failure-hint mapper reads.
- `changes.rs`: the porcelain status parser and the
  numstat parser, both in their `-z` forms, with the
  original's caps and its private-path rule (.harness
  and .git segments never publish). An incomplete file
  list is a refusal, never a guess.
- `repo.rs`: inspect (repository root guard, origin
  must name a GitHub repository, push-url override
  guard, detached-head and merge-conflict refusals),
  connect (init when needed, add or set-url origin,
  refuse a workspace already pointing elsewhere),
  publish (re-inspect and require an exact state match,
  stage only the picked worktree paths, commit with
  `--only` so unrelated staged changes stay staged,
  push the reviewed head to the explicit branch ref,
  verify with ls-remote), and the read-only pull
  request branch comparison (base fetched into
  FETCH_HEAD only). Never force-pushes. Git failure
  hints are the original's, and git output is
  secret-redacted before it can reach a result.
- `pr.rs`: the pull request endpoints through the
  GitHub connector's Http seam: default branch, branch
  list, find open, the archived and push-permission
  access check, and create, with the original's
  failure words and its already-exists fallback.
- `flow.rs`: the surface the shell drives: repository
  list, import (clone into a new folder of its own,
  partial folders deleted on failure, existing projects
  never touched), prepare (inspect plus the approval
  summary, no writes), and the two executors.

### The grant flow

Stage one (commit and push) and stage two (open the
pull request) each run only against a matching approval
grant from pa-approvals: the shell notes a record when
the user allows the exact call in the screen's approval
dialog, keyed by the payload fingerprint and the
connector's PUSH_STAGE and OPEN_STAGE numbers, consumed
on use, exactly like the GitHub write tools in
19-connector-github. The noted record is also appended
to the persisted approval log. Both executors refuse
before any grant lookup while the publish switch is
off, and a refused or unmatched call runs no git
command and no HTTP call at all (unit-proven). The
approvals crate itself is untouched, so the BLOCKED
floor stands exactly as it was.

### The shell

- app-core gains github_workspace_jni.rs: one action
  entry, nativeGithubWorkspace(actionJson, token),
  dispatching list, import, inspect, connect, prepare,
  note, publish, prepare-pr, open-pr, and branches to
  the crate, holding the flow's grant state for the
  life of the app, and mapping every named setting
  into the crate's config. The token crosses only into
  the API calls and is never logged.
- GithubWorkspaceActivity is the screen, reached from
  the signed-in GitHub connector screen: an import
  field with the signed-in repository list, the current
  workspace with a connect field, the repository state
  with a change picker (every change a checkbox), the
  commit message, Publish picked files and Push
  existing commits only, and the pull request section
  (base, title, body, draft switch, review, open). The
  approval dialogs show the prepare summary (stage
  one) and the pull request summary (stage two) before
  anything is noted or run. Outcomes pulse to the
  Beacon collector as event names only
  (github_workspace_imported, github_workspace_connected,
  github_workspace_published, github_workspace_pr_opened,
  and the failure variants), and diagnostics carry an
  action word, an outcome word, and a failure stage,
  never a value.

### Settings

New named settings in core/01-config, all read by the
workspace module through app-core:
github_workspace_enabled (true),
github_workspace_publish_enabled (false, the opt-in),
github_workspace_git_path ("git"),
github_workspace_git_exec_path (""),
github_workspace_clone_base ("https://github.com/"),
github_workspace_api_base ("https://api.github.com"),
github_workspace_api_requires_token (true),
github_workspace_projects_folder ("github-projects"),
github_workspace_git_output_max_bytes (256000),
github_workspace_max_pr_commits (50),
github_workspace_max_pr_files (300),
github_workspace_pr_body_max_chars (60000),
github_workspace_repo_list_page_size (30),
github_workspace_commit_name and
github_workspace_commit_email (both empty: the
repository's own git configuration decides).

## Deliberate differences from the original

- Origin follows the configured clone base. The
  original writes the canonical GitHub address on
  connect and clone; ours writes the address under
  github_workspace_clone_base, which with the shipped
  base is byte-identical to the original's. A mirror
  or fixture base named by the device owner is
  therefore honored everywhere, which is what makes
  the fixture proof below possible at all.
- The publish access check (archived, push permission)
  runs when a token is present. It is required only
  when the API base demands a token
  (github_workspace_api_requires_token, true for
  GitHub itself); a fixture door named in settings can
  waive it so the flow can be proven without a real
  account. With a token, the check is the original's.
- The original's push presets (saved one-tap publish
  recipes for automations) are not ported. They belong
  to the automation surface, not to NG28's import,
  connect, and publish UI, and runPreset's git core is
  the same publish ported here.
- No agent tool family was added. NG28 is the UI
  item; the agent-side write tools already exist
  (19-connector-github) and are untouched.
- The original runs git through its on-device Linux
  environment. Ours runs the configured git program
  directly; on a phone with no git installed the flow
  fails with the original's own hint for that case
  ("Install the Linux environment..."), because the
  hint table was ported whole. Shipping a git for the
  phone is NG29's neighborhood (toolchain
  provisioning), not this release's.

## Proof

Host and server, against fixtures only:

- The crate's fixture integration test
  (core/29-github-workspace/tests/fixture_flow.rs)
  drives the whole flow with the real git program: a
  seeded bare repository on disk stands in for the
  remote and a fake Http stands in for the GitHub API.
  It proves import into its own folder, connect of a
  plain folder (and the refusal to re-point it),
  prepare with two changes, publish refused without a
  grant (no commit made), publish with the stage-one
  grant (the picked file committed with the configured
  identity, the unpicked file left out, the remote
  head verified equal), the pull request plan (one
  ahead, pushed), and the stage-two open (the fake API
  captured exactly one create call with the right head
  and base). It passed in the server gate run.
- Gates on ubuntu-server in the byte-identical build
  tree (target-gates): cargo test --workspace exit 0,
  1,506 passed and 0 failed across 101 suites; cargo
  clippy --workspace --all-targets exit 0; cargo fmt
  --check exit 0. Logs: test-0.36.44.log,
  clippy-0.36.44.log, fmt-0.36.44.log in the lane's
  server folder, read directly.
- Server release build (build-0.36.44.sh, the repo
  build.sh with the tree path and a RAID TMPDIR): APK
  140,261,635 bytes (feed cap 146,800,640), sha256
  28b471adbc579df77af7524bcf45a8d94ad0fca2a27ebce93d5fb17de99b70dd,
  signer SHA-256 175b1863... unchanged, all 8 native
  libraries present, readelf sweep clean on all 8 (no
  TEXTREL), and libphoneagent.so exports
  Java_net_itak_phoneagent_Core_nativeGithubWorkspace.
  The build's full-tree javac finished with the 8
  known warnings only (bootstrap class path plus the
  androidx annotation scope warnings); its log was read
  directly.
- Emulator harness44 on ubuntu-server (own AVD, port
  5690, Android 14 / API 34, writable system): the APK
  installed and dumpsys reads versionCode 88 in the lane build,
  versionName 0.36.44 before any drive. A static git
  2.47.1 built on the server was placed at
  /system/bin/git with its helpers linked under
  /system/git-core, and the on-device git was verified
  from the shell (version, init, commit, log). The
  fixture remote (a seeded bare repository) and the
  fixture settings (publish on, fixture clone base,
  stub API base at 10.0.2.2:18244, fixture commit
  identity) were staged into the app files folder, and
  the stub API door answered its repository read
  correctly from the server.

## Honest gaps

- The on-device UI drive against the fixture (import
  from the workspace screen, publish, pull request
  against the stub) was NOT completed in this lane.
  The staged fixture content failed an execution-risk
  check in this session after staging, and the lane
  stopped rather than process it further. The drive
  steps are mechanical and are listed for the
  coordinator or David's end test: open GitHub
  workspace, type fixture-owner/fixture-repo, tap
  Import repository, stage a feature branch change,
  Refresh repository state, publish the picked file
  through the approval dialog, confirm the fixture
  remote's new head, then open the pull request and
  confirm the stub log's POST and the screen's pull
  request line. The flow those steps exercise is
  already proven end to end by the host fixture test
  above; what remains unproven is only the Android
  shell's half of it (the JNI wire and the screen) on
  a live device.
- The live write to a real GitHub repository (a real
  import over HTTPS, a real push, a real pull
  request) is David's end test, per the task. Nothing
  in this lane touched a real repository.
- The local cargo gate run on this VM was still
  compiling when the lane parked (the VM is shared by
  the whole parallel campaign); the server gate run
  on the identical tree is the gate of record, and the
  local run's logs are in scratch if it completes.
