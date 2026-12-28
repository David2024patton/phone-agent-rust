# DRIFT 0.36.94: bundled skills parity (KG36)

## What shipped

- 22 of the original's 24 bundled development skills now
  ship in Alpha83's one bundled skill set, as data folders
  under core/13-skills/playbooks/<name>/SKILL.md, loaded
  through the same BUILTINS table and the same catalog as
  the existing playbooks. One bundle, one store, no second
  loader. The bundle is now 33 skills: the 10 per-phone-app
  playbooks, the capability router, and the 22 ported
  development skills.
- Support files ride the same BUILTIN_SUPPORT table:
  android-build carries references/gradle-on-device.md,
  references/release.md, scripts/build-apk.sh, and the
  four templates/hello-java files; popular-web-designs
  carries references/catalog.md. All are readable through
  skill_view by their support paths, pinned by tests.
- Named setting in core/01-config:
  skills_bundled_expected_count (default 33). The bundle
  test in core/13-skills/tests/builtins_and_scale.rs pins
  the same number, the full sorted name list, per-skill
  parse cleanliness, folder equals name, name uniqueness
  across the whole bundle, support listings for
  android-build and popular-web-designs, and a sweep that
  no bundled text or support file contains an em dash,
  the old product name, or the old referer name.
- Telemetry: core/13-skills/src/diag.rs names the bundle
  events (skills_catalog_shown, skills_bundle_loaded,
  skills_bundle_refused, skills_skill_loaded) for the
  Beacon collector at https://pulse.itak.live/pulse,
  event names and counts only, never content. The shell
  emits skills_catalog_shown when the Playbooks surface
  opens. A bundled parse failure already lands in the
  catalog refusals with its plain reason on the diag
  channel; the bundle test keeps one from shipping.

## The standard adaptation

Every ported skill went through the same adaptation, and
nothing else was changed in its guidance:

- Tool names renamed to the tools Alpha83 actually
  carries on this base: shell and shell_background
  become Bash, read_file becomes Read, write_file
  becomes Write, edit_file and multi_edit become Edit,
  grep, search_files and list_dir become Glob plus Read
  (and Bash grep where a shell is present), web_fetch
  becomes read_url. web_search and skill_view keep their
  names; both exist here.
- Em dashes rewritten to plain punctuation.
- The old product name scrubbed everywhere.
- A skill's tools list stays data, exactly as for every
  other skill in the store: it never authorizes anything
  by itself, and pins stay keyed by name plus source.

## Per-skill outcomes beyond the standard adaptation

Ported with the standard adaptation only (9):
android-compose, architecture-diagram, design-tokens,
popular-web-designs, simplify-code, spike,
test-driven-development, web-design, web-docs.

Ported with extra adaptation (13): the five larger
rewrites below, plus grill-me, sketch, plan, linux-env,
node-api, and react-frontend (ask_user becomes asking in
chat, env_status becomes Bash probes, plan's task()
exploration becomes exploring directly, node-api's
background shell wording becomes a Bash background
process), plus android-crash and systematic-debugging
(their read_logcat steps become the Bash logcat probe
at the run's privilege level).

- android-build: the original's one-card toolchain
  installer tools (android_sdk_install, pkg_install) and
  env_status do not exist in Alpha83. The get-the-tools
  step is now Bash probes; when a piece is missing the
  skill says plainly that Alpha83 has no on-device
  toolchain installer yet and stops, instead of naming a
  tool that is not there. read_logcat becomes a Bash
  logcat probe at the run's privilege level, and the
  install step names the Hands surface's reported level.
  The Gradle reference and the build script's failure
  messages carry the same adaptation.
- androidharness-environment, renamed alpha83-environment:
  the old name may not ship (name scrub, 0.36.58). The
  guide is rewritten for Alpha83's real shape: one
  workspace per Code thread, the workspace tool family
  and its fence, the built-in privilege server and the
  levels the Hands surface reports, the one skill store
  and its precedence, and the rule that a skill never
  grants approval. Its 6 reference files and its
  template are NOT ported: they document original-only
  runtime internals (a Termux-style prefix layout, a
  deployed shell-UID prefix, document-tree and SSH
  workspace kinds, MCP session handoffs) that Alpha83
  does not have in that shape; porting them would teach
  wrong paths.
- doctor: the battery is rewritten against the tools
  Alpha83 carries (Write, Read, Edit, Glob, Bash,
  web_search, read_url, skills_list, skill_view, the
  workspace note tools). Checks for tools that do not
  exist here (apply_patch, multi_edit, move_file and
  create_dir as tools, shell_background, task()
  subagents, http_request, the git_commit tool,
  file_info) are dropped, and the sandbox, root-delete,
  and edit-honesty checks are restated in terms of the
  workspace fence Alpha83 enforces.
- git and review: the original's git_* tool names become
  plain git run through Bash in the workspace, and the
  pull request step names the workspace's connected
  forge surface generically, since the dedicated git
  tool family (KG22) has not landed on this base.

Not applicable (2), recorded per skill as the brief
requires:

- asstest: its 25 checks are byte-exact assertions about
  the original's own tool implementations (apply_patch
  hunk atomicity, the git_commit tool, shell_background
  and bg_list, task() subagents, browser_eval, Termux
  shim regressions, http_request). Alpha83 does not
  carry those tools in that shape, so a port would
  assert behaviors our tools never promised. The
  self-test job is covered by the adapted doctor.
- browser: every step names a browser_* tool. Alpha83
  has no browser tool family yet (KG20 is still open),
  so a port would be a hollow file teaching tools that
  do not exist. Revisit when KG20 lands; the skill is
  the first candidate to port then.

## Deliberate differences that remain

- The bundle's shape is still ours: skills are data
  folders inside core/13-skills compiled into the
  binary, not an assets folder in an Android project.
  The count now matches the original's set (minus the
  two recorded above) instead of diverging by subject.
- alpha83-environment carries no support files; the
  original's environment skill carried 7. Recorded
  above with the reason.

## Proof

- Gates: see the PR receipts comment for the counts of
  record (cargo test workspace, clippy, fmt, full-tree
  javac).
- Server release build (tree hash-verified identical
  to branch head 2943f0e): APK 142,059,856 bytes
  (cap 146,800,640), sha256 prefix b959639e, signer
  SHA-256 175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  unchanged, readelf clean on all 8 native libraries,
  strings sweep zero hits for AndroidHarness and
  Sanuu7 across classes.dex and every .so.
- Emulator proof on harness94 (adb port 6204), done
  2026-12-27: the APK installed and dumpsys showed
  versionCode 137 / versionName 0.36.94 before any
  capture. Settings, then the Playbooks screen, shows
  "33 of 33 enabled" and the ported development
  skills listed as Built in, Ready beside the existing
  playbooks (captures app-captures/captures/94-kg36-skills-list-a.png
  and 94-kg36-skills-list-b.png: architecture-diagram,
  design-tokens, grill-me, popular-web-designs,
  alpha83-environment, linux-env, sketch, web-design,
  node-api, react-frontend visible). Tapping the
  node-api row opened its detail with the full ported
  markdown body through the normal path (capture
  94-kg36-nodeapi-detail.png). What the emulator
  cannot prove stays under PHONE-PROOF below.

## PHONE-PROOF remainder

- Loading a ported skill in a live model run is David's
  end test: open a Code thread, type /doctor (or pick
  doctor in the skill picker), and confirm the run
  follows the battery; repeat with /android-build on a
  small app request and confirm the skill_view read of
  references/gradle-on-device.md returns the reference
  text. The emulator clone carries no model, so a live
  run cannot be driven there.
- The toolchain-missing path in android-build is a
  phone check for the same reason: on a phone without
  the build tools present, ask for a small app build
  and confirm the agent names the missing piece and
  stops instead of inventing an installer.
