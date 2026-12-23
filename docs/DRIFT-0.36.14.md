# Drift notes for 0.36.14 (skills cluster, NG19 to NG23)

This release closes the skills cluster of the parity ledger: NG19
(executable skill scripts and support files), NG20 (project-scope
skills and source precedence), NG21 (the third-party compatibility
layer), NG22 (invocation controls), and NG23 (skill_manage create
and patch, per-skill enable). It also converts every bundled skill
to the adopted Agent Skills standard shape and builds the
capability router David ordered on 2026-12-23. Where this build
diverges from the original AndroidHarness source, the divergence
is recorded here with its reason.

## Settled by David's rulings, diverging from the original

- Allowed-tools is data, never an authorizer. The original runs an
  inline shell line before the model sees it when the skill's
  allowed-tools field permits it (or at Full access). David's
  ruling (2026-12-22) is that a skill can never create an approval,
  so no line ever runs pre-model here: every shell slot in a slash
  expansion becomes the original's own deferral text, "(Run
  `<line>` and use its output.)", and the model runs it later under
  the normal approvals ladder. The matcher (shell_allowed) is
  ported and tested in 13-skills' template module but is not wired
  as an authorizer. Consequence: there is no
  skills_command_timeout_seconds setting, because nothing executes
  pre-model and there is nothing to time.
- Pins are keyed by name plus source (David's ruling). A project
  skill needs its own approval; it cannot inherit a same-named
  user skill's pin. The pin file is version 2; version 1 name-only
  keys migrate on load as user keys.
- Agent-authored and owner-authored skills land live. skill_manage
  create and patch, and the editor's save, approve the fresh user
  copy to its current text at write time (David's ruling:
  skill_manage skills land live with no install gate). The shell
  import road still waits for owner approval and never auto-pins.
- Skill names allow a leading digit (David's ruling); the name
  rule is the original's regex with that one change.

## Where the prep notes and the original's source disagreed

The source won, per the standing rule.

- demo-big: the prep notes expected a user-folder skill's large
  support file to hit the 256 KiB too-large refusal. In the
  original, user and project skills scanned from disk carry no
  directory, so their support reads take the in-memory branch with
  no size cap; the too-large branch fires only for
  configured/plugin skills with a real directory. Our loaders
  match the source (directory is never set for our sources), the
  in-memory branch serves the full contents, and the too-large
  branch is proven by a crate unit test with a directory-backed
  fixture.
- Folder scans are strict in the original (scanDirFiles parses
  with the strict parser); the lenient parser is used only on the
  intake roads. Our folder scans stay strict, with our refusal
  recording kept (ours ahead). The shell import road switched to
  lenient and writes the normalized raw text.

## Kept ours, deliberately

- The folder-leaf-equals-name refusal stays on strict parses for
  all three sources. The original tolerates a folder whose leaf
  differs from the declared name for user and project skills.
  Keeping the refusal makes within-source ambiguity unreachable
  through folder scans (two folders cannot share a leaf), so
  Catalog ambiguity is proven at crate level; the view layer's
  ambiguous-name message is implemented and unit-tested but
  cannot be produced by a scan today.
- The skills index keeps our header line and our token cap; the
  grouping, ordering, and description truncation went to the
  original's shape. The old ranked order and the [app:...] line
  suffix were dropped. Trigger loading still foreground-ranks
  through match_triggers, a separate surface.
- skill_view's "Available:" list is filtered to enabled,
  pin-usable skills. The original lists every enabled name; ours
  does not advertise skills the caller cannot load.
- The host note text is adapted to this app. The original names a
  task tool and a Settings toggle Alpha83 does not have; ours says
  the work is done in this run with the tools the run already has.
  The detection rule is ported exactly.
- The detail sheet's document seam returns the skill folder as
  folder_path, because directory is never set for our sources.
- The Playbooks screen groups the built-in source as "Built in",
  matching the shell's established wording; the original's group
  title is "Bundled".
- The slash wrap: the original wraps an invoked skill as a user
  message with an [IMPORTANT ...] header. Our seam has no
  user-message rewriting, so the expanded text replaces that
  skill's body in the run's loaded playbook block instead. The
  expansion itself (variables, arguments, deferred shell, file
  inlining) is the original's, step for step.
- The workspace fallback read in command file inlining carries no
  size cap in the original (only the workspace read is capped);
  copied as written and recorded here as a copied quirk.

## The capability router

- The router is a bundled skill (capability-router, in the
  standard shape) plus catalog support in 13-skills: route()
  matches a described situation over Capability records generated
  from the real registries at call time. Skills come from the
  FULL catalog (every winner, whatever its pin state, enabled
  state, or index presence), each step carrying the full
  definition text and its character count as the trace.
- Tool families are generated from each family's own schema
  function in its owning crate (skills, memory, chat tools,
  perception, actions, workspace, and the six forges). Forge
  families carry the state note that their tools answer
  not-connected until the owner signs in.
- There is no MCP server registry in the app yet, so that
  registry honestly contributes zero capabilities today. The
  router's MCP arm (CapabilityKind::McpServer) is built and will
  pick servers up when an MCP registry lands; nothing in the
  router pretends an MCP server exists.
- The router recommends and stops. It never invokes.

## Format conversion

Every bundled skill (11 of 11: the ten app playbooks plus the new
capability-router) is in the adopted standard shape: the
description carries capabilities and a "Use when..." trigger,
requirements ride in metadata (requires: bins, env) alongside the
kept fields (when, apps, tools, keywords), and the router skill's
body is a capability table with a selection guide. One judgment
call: app-youtube's old description claimed queue management its
body never taught; the converted description says what the body
teaches (reading the up next list).

## Proof gaps carried honestly

- The chat composer's slash-picker UI does not exist in the shell
  yet; nativeSkillsSlashNames exposes the set the picker will
  offer, and prepare expands a typed /name invocation. Building
  the picker surface itself is not part of this cluster.
- Within-source ambiguity cannot be produced through folder
  scans (see above); it is proven at crate level only.
- The directory-backed support read (with its too-large refusal)
  cannot fire for any source the app has today; it is proven by
  crate unit test only.

## Proof drive findings (emulator, proof build of this branch)

- The Pal tool-set gate: with the built-in Aide Pal active (tool set
  "none"), a run installs no tool families and every tool call answers
  with the not-connected line. That is the Pal system working as
  designed, recorded here because it cost the drive its first pass:
  proof runs for tool families need a Pal whose tool set includes
  those families.
- Fixture files pushed into the app's internal files folder carry the
  SELinux MLS category set of the install instance that was live at
  push time. After the app is reinstalled (a new instance, a new
  category set), those files become unreadable to the app despite
  world-readable Unix permissions: the project skill layer scanned
  empty and the workspace note would not inline, with no refusal
  recorded anywhere, because the reads failed below the app. The cure
  is to relabel the fixtures to the app's current category set (read
  it off a file the app wrote itself, such as settings.json) with
  chcon, or to create fixture files through the app. After the
  relabel, the Playbooks screen showed the project layer winning
  (Your skills 6, This workspace 4) and the diag held-back list named
  the four project copies (app-maps, app-youtube, demo-plain,
  project-only-demo), each waiting for its own source-keyed pin.
- Two skill_manage checks were answered by run-level guards before
  the tool could speak: a repeated identical action in one request is
  stopped by the once-per-request rule, and an action outside the
  schema enum is rejected by schema validation. The tool's own
  strings for those cases stand in manage.rs and its registry
  wording, covered by the crate tests for the sibling cases.
- The slash drive's workspace file inlining was proven in the crate
  tests (the expansion reads workspace files first, capped) and the
  fixture note is relabeled now, but the on-device inline after the
  relabel was not re-captured: the stub provider record had vanished
  from the app again (it does not survive every reinstall cycle) and
  the drive was not re-run. Recorded as an open proof remainder, not
  a defect found.
