# DRIFT 0.36.85: the CodeGraph, LSP, app-settings, plugins, doctor, and env_status cluster (KG25, with U12)

## What shipped, per piece

- CodeGraph (5 tools: codegraph_explore, codegraph_node,
  codegraph_impact, codegraph_affected, codegraph_sync):
  a built-in workspace code index in
  core/30-tools-envdiag (pa-tools-envdiag). A scan of
  the workspace's text files extracts declarations
  (functions, classes, structs, enums, interfaces,
  traits, impls, types, objects) and call edges (a
  mention of another symbol inside a symbol's span).
  sync saves the index as JSON under the named index
  folder (.alpha83-codegraph by default); reads use the
  saved index when it exists and scan in memory when it
  does not. explore returns matching symbols with their
  source line plus caller and callee paths; node reads
  one symbol or one file with dependents; impact walks
  reverse edges to a depth (default 2); affected finds
  test symbols reached from changed files (default
  depth 5).
- The language-server tool (lsp): diagnostics,
  definition, references, hover, and symbols for one
  file, 1-based line and column, served by the same
  index. Diagnostics report unbalanced braces and
  parentheses, duplicate symbol definitions, and very
  long lines.
- App-settings tools (app_settings_find,
  app_settings_change): already shipped in 0.36.48 as
  NG32 (core/29-tools-settings, the catalog generated
  from the real settings registry, changes riding the
  approvals ladder with before and after values in the
  run record). Verified present and wired on this
  branch's base; not duplicated here. KG25's
  app-settings piece is settled by NG32.
- Plugins (app_plugins): list, search, inspect,
  install, enable, disable, auto_update, uninstall over
  a JSON plugin store. A plugin is a plugin.json
  manifest (name, version, description, and contents:
  skills, instructions, agents, servers, hooks,
  command hooks, language servers, runtimes, settings,
  warnings). search reads the local catalog folder;
  inspect reads a manifest folder or file (or a search
  result number), describes what the plugin adds, and
  returns a token held as a prepared file (cap 4, the
  original's shape); install takes the token, global
  or project scope. Changes refuse when the agent
  settings access setting is OFF. The tool is
  world_acting, so it rides the existing approvals
  ladder; install, enable, auto-update-on, and
  uninstall are the sensitive actions in the crate's
  approval preview rule. No second gate was built.
- Doctor (doctor): the original's GitHub check list.
  API ping reads login, account type, and plan; the
  granted scopes are read from the response header and
  each missing scope among delete_repo, gist, read:org,
  and workflow earns a warning naming what breaks
  without it; fine-grained tokens that report no scopes
  get the plain not-reported warning. The materialized
  token file's real mode must be 0600. Git transport
  checks that GIT_SHELL_PATH is executable and that a
  url insteadOf rewrite exists. The free-plan probe
  lists the first recently pushed private repo (and one
  org's) and probes its rulesets: a 403 is reported as
  the FREE-PLAN TRAP, paywalled and unprotected, in
  plain words. GET-only throughout. This settles U12:
  the doctor's GitHub half does real work our connector
  health checks do not cover (plan, scopes with
  consequences, and the rulesets paywall probe), and it
  now has a counterpart.
- env_status: the live environment report from the
  app's own records: code index state with counts,
  workspace presence, installed and enabled plugin
  counts, headline tools (bash, git, gh, python3, node,
  npm, pip) resolved on the process PATH, GitHub token
  state (configured or not, with the token file mode
  when one is configured; never the token value), the
  agent settings access mode, the shell tier line, and
  the plain notes (no /bin/bash on Android, HTTPS-only
  git transport). The same report is on screen in the
  new Environment screen (Settings, Integrations,
  Environment), with the doctor under it.

## Wiring

- 01-config gains the envdiag_* named settings: master
  switch, the family token estimate (1350), one toggle
  per tool (read-only tools on, app_plugins off), the
  scan caps, the depths, the index, plugins, and
  catalog folder names, the GitHub API base, and the
  headline tool list.
- app-core gains envdiag_jni (config mapping, the
  per-run registry, nativeEnvDiagToolsJson,
  nativeEnvDiagStatus, nativeEnvDiagDoctor) and the
  agent_jni family rows (begin flag envdiag_tools,
  charge name envdiag, family id envdiag, the resume
  row). The family's GitHub token, when a begin carries
  one, rides the begin's github_token key and is removed
  with the family under a Pal restriction. core/15-pals
  learns the envdiag family id.
- Java gains the AgentRunner envdiag family (keyword
  selection, Pal selection, resume reinstatement, merge)
  and the EnvDiagActivity screen with a Settings row.

## Deliberate differences and honest gaps

- CodeGraph here is a built-in indexer, not the
  original's external CodeGraph CLI (a Node bundle the
  original installs and runs over MCP, with its own
  daemon and telemetry-off launcher). Ours extracts
  declarations and mention edges with a line scanner,
  not a parser: no type resolution, no cross-language
  semantics, and symbols are matched by name. The tool
  names, arguments, and report shapes follow the
  original.
- The lsp tool is served by the built-in index, not by
  external language server processes shipped by
  plugins. The operations and position shape match;
  answers are only as deep as the index.
- Plugins: no remote catalogs, no marketplace adds, no
  installer runs, and no runtime that loads plugin code
  (hooks, servers, and language servers are described
  in the manifest and listed, not executed). Search
  covers the local catalog folder only. This is the
  cluster's part note on the KG25 row.
- Doctor on the Environment screen runs with no token
  (the screen holds no credential), so its token check
  reports the plain no-token line there; in an agent
  run the doctor uses the run's token. env_status's
  Shizuku and Linux toolchain lines from the original
  are reported in our shape: our privileged runner and
  toolchain state are the workspace, index, plugins,
  and headline tool lines above; there is no separate
  Shizuku state in this build to report.
- The original's env_status GitHub stale-credential
  warning (a token file surviving a cleared token) has
  no counterpart: our build materializes no token file
  (github_token_file is a named config value, unset in
  the wiring), so the state cannot occur here.

## Proof

- Gates and build receipts are in the PR receipts
  comment and the landing note.
- PROOF: emulator harness85 on ubuntu-server, adb port
  6114 (verified free before boot). The final APK
  installed clean; dumpsys package read versionCode
  128, versionName 0.36.85, matching the build. The
  app opened to the chat home; Settings, Integrations
  showed the Environment row ("Code index, plugins,
  doctor, and environment status"). The Environment
  screen reported this emulator's real state: code
  index not built yet, workspace path under the app
  files dir missing on disk on a fresh install, 0
  plugins installed and 0 on, headline tools bash,
  git, gh, python3, node, npm, pip all missing, no
  GitHub token, agent settings changes allowed with
  sensitive changes always approved, the shell tier
  line, and the Android notes. Run doctor reported
  "GitHub doctor: 1 check(s) failed, 1 warning(s)"
  with the [fail] no-token line and the [warn] git
  transport line, exactly the honest no-token state
  of this device. Captures and UI dumps are in
  /mnt/alphaflux-data/lulu/emu85/proof/ on
  ubuntu-server (02-opening.png, 04-settings.png,
  06-env.png and 06-env.xml, 09-doctor.png and
  09-doctor.xml).
- The agent-run tools (codegraph, lsp, app_plugins)
  were not driven through a live model run on the
  emulator; their seams are covered by the crate and
  app-core tests in the green gate run. The end-test
  steps below remain the phone check for that leg.

## End-test steps for the agent-run leg

1. Install the 0.36.85 APK (versionCode 128) and open
   Settings, Integrations, Environment.
2. The status text must show a Code index line, a
   Workspace line, a Plugins line, a Headline tools
   line, a GitHub line, and the Agent settings changes
   line, all with this device's real values.
3. Tap Run doctor: the report must show the GitHub
   doctor summary with the no-token fail line on a
   device with no run token configured.
4. In a Code run, ask for env_status and codegraph_sync,
   then codegraph_explore for a symbol in the workspace:
   the answers must carry the index counts from step 2's
   workspace.
