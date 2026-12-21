# DRIFT 0.24.0: Phase 10 (skills), as shipped

Version 0.24.0, versionCode 32, built from the tree after
0.23.0 (a312b63). This file records what the phase actually
landed, where it differs from the plan's letter, and every
gap known at ship time.

## What shipped

- core/13-skills is a real crate now. One file per job:
  frontmatter.rs (the format reader), types.rs, builtins.rs
  (the embedded table), pins.rs (the pin store), catalog.rs
  (scan, validate, load), index.rs (the budget-capped
  standing index), trigger.rs (deterministic triggers),
  manifest.rs (the deterministic install manifest), lib.rs
  (the public surface), plus the ten playbooks as data
  folders under playbooks/, each holding one SKILL.md.
- The format: a file that opens with a frontmatter block
  (name, description, when, apps, tools, keywords; lists
  comma separated; unknown keys ignored), then the body.
  The declared name must be a slug and must equal the
  folder's final path component. The crate README carries
  the full format and the trust rule.
- Ten per-app playbooks ship as data: app-settings
  (com.android.settings), app-files
  (com.google.android.documentsui), app-calendar
  (com.google.android.calendar), app-photos
  (com.google.android.apps.photos), app-chrome
  (com.android.chrome), app-gmail (com.google.android.gm),
  app-messages (com.google.android.apps.messaging),
  app-youtube (com.google.android.youtube), app-maps
  (com.google.android.apps.maps), app-whatsapp
  (com.whatsapp). Each names only Phase 8 tools and
  carries the never-send and never-delete-without-the-
  owner's-ask lines where they apply. Editing or deleting
  one is a data change, not a code change.
- The standing index: a header ("Skills on this phone
  (listed L of T; the rest load when their job comes
  up):") and one line per listed skill, ranked
  foreground-app matches first, then query trigger
  matches, then the rest by name. The whole text is
  estimated with the house estimate (chars / 4, rounding
  up) and never exceeds the brain class's skills index
  cap (local 150, the plan's budget figure; free 600;
  cloud 1000). The counts are always shown; nothing is
  silently dropped. A new playbook cap rides beside it in
  the context budget (local 1000, free 4000, cloud 6000)
  for the loaded playbook text itself, shed after
  perception and memory recall and before tool families.
- Triggers are deterministic and run over every approved
  skill, listed or not: the foreground package (from
  09-perception's service) naming the skill's app, a
  "/{name}" mention in the ask, or a declared keyword of
  at least three letters appearing as a whole word. Every
  load is named in diagnostics with its trigger kind.
- Trust: built-ins are trusted by construction. A user
  playbook (a folder under the app's external files
  "skills" folder, with an app-private fallback) loads
  only while a pin store entry matches the SHA-256 hash
  of its current text. States: built in, approved,
  waiting for approval, changed since approval. Waiting
  and changed playbooks are excluded from the index and
  from triggers entirely. The install ask is built
  through pa-approvals' decide with the non-waivable
  PlaybookInstall class, an empty tier book and an empty
  standing-answer store, so no standing answer can ever
  cover it; the ask text carries the deterministic
  manifest (source, tools named, apps named, body bytes).
  The answer path re-reads the file and re-checks its
  hash against the pending ask before pinning. A body
  over skill_body_max_bytes (32768) is refused whole at
  parse time, never truncated. Nothing in a playbook can
  widen approvals, grant a standing answer, or lower a
  tier: the loaded text rides as guidance under a heading
  in 01-config that says exactly that.
- Surfaces: a Playbooks screen in Settings (master
  switch, the folder address, import by file picker, the
  catalog with source and state per row, the manifest
  sheet, the install approval, remove with confirmation,
  a refused list with reasons, and a test card that runs
  the real prepare path for a typed job and a chosen
  foreground app and prints the index and the loaded
  names). Plain chat and agent runs both load the index
  and any triggered playbooks at begin; the agent loop
  also carries the skills tool family (skills_list,
  skill_view, skill_manage) behind the Phase 7 fence,
  loaded when the ask mentions skills or playbooks, with
  skill_manage's install action parked at the same
  non-waivable PlaybookInstall class in the session
  policy.
- Settings added in 01-config, nothing hard coded:
  skills_enabled (true), skill_body_max_bytes (32768),
  skills_index_cap per brain class, the playbook context
  cap, skills_loaded_heading, skills_family_token_estimate
  (180). One config repair rode along: ContextCaps rows
  saved by an older build carry no playbook field, so the
  field gained a serde default (1000) with a regression
  test; without it, an existing settings override would
  have failed to parse.

## The Gate, as run

- 925 workspace tests green (883 at 0.23.0), clippy clean,
  fmt clean, readelf sweep over every .so in the finished
  APK clean (six libraries; every NEEDED entry is a
  sibling library or an Android system library), no-secret
  grep clean over the tree and the built APK.
- The plan's Gate ran in pa-skills' tests: 50 skills
  installed against the local index cap of 150, the index
  estimate stays at or under the cap, fewer than 50 are
  listed, the header counts are exact, the foreground-app
  skill lists first, and the 50th skill still loads by
  its app and by its keyword. A malformed skill (missing
  frontmatter, bad name, folder mismatch, oversize body,
  missing file) is refused with its reason while the rest
  of the catalog loads.

## Emulator proof (captures 142 to 150)

- 142: the Playbooks screen with the master switch on,
  the user folder address, and the built-in rows.
- 143: a user playbook (coffee-order, dropped into the
  folder by adb) listed as "Added by you, Waiting for
  your approval", under the ten built-ins, all Ready.
- 144: its manifest sheet: source, "It names these
  tools: memory_list", "It names these apps: none",
  "Its text is 220 bytes."
- 145: the install approval prompt, live: the manifest
  text, the non-waivable line ("adding a new playbook
  always needs a real answer from you"), the never-widen
  line, Allow once and Not now, no Always buttons. This
  is also the first live capture of any Phase 7 approval
  prompt; the gap named in DRIFT-0.19.0 is closed for
  this class.
- 146: after Allow once, the row reads "Added by you,
  Ready": the pin was written.
- 147: the test card with Settings in front and the job
  "open wifi settings": the index shows "listed 5 of
  11" (the local cap pages even at eleven skills),
  app-settings listed first, "Loaded: app-settings".
- 148: the test card with the job "note my coffee
  order": coffee-order listed first and "Loaded:
  coffee-order".
- 149: the real chat with the message typed. The
  telemetry pulse trail for that send reads, in order:
  memory recall loaded, "skills: loaded playbook
  coffee-order (trigger: words)", generate start,
  generate result ok. The playbook loaded inside a real
  chat turn through the shipped path and is named in
  diagnostics, which is the diagnostics half of the
  plan's step 5.
- 150: the folder deleted by adb and the screen
  reopened: coffee-order is gone from the list. No
  rebuild, no reinstall. The revert half of step 5.

## Carried item closed: real release notes

0.23.0's feed shipped version.json notes reading
"New build.", the release script's default, which is
what the update pop-up showed. Two halves fixed:

- release.sh now refuses to publish when the notes are
  empty or exactly the placeholder: it prints the refusal
  and the usage line to stderr and exits before anything
  is built or pushed.
- This release ships real notes (see version.json): they
  name playbooks, the ten built-ins, the approval rule
  for user playbooks, and the test box.

## Feed size watch

The 0.24.0 APK is 104,441,276 bytes, 99.60 MiB, against
GitHub's 100 MiB per-file limit: 200,704 bytes (about
0.19 MiB) over 0.23.0, leaving about 0.40 MiB of
headroom. This phase's growth is the skills reader and
wiring in our own library plus ten small data files; the
native inference libraries did not grow. The feed was
not moved and LFS was not adopted; that decision is
David's and is being put to him separately. One more
growth phase of any size needs his answer first.

## Honest gaps

- No live agent run has called a skills tool end to end.
  The free model on the emulator answered from its own
  knowledge in prior phases and was not retried for this
  family; the family is proven by the crate and fence
  tests and by the screen's test card, which runs the
  same prepare path the loop uses. Same standing gap as
  0.21.0 and 0.22.0, closing in David's supervised
  session.
- The plan-change half of step 5 is not separately
  scored: the load is named in diagnostics and the
  playbook text rode the real chat turn, but whether the
  free model's visible answer changed because of the
  playbook was not measured. The supervised on-phone
  proof remains David's.
- The changed-content re-ask is proven by crate tests
  (a hash mismatch reads as Changed and the skill drops
  out of the index and triggers); it was not re-driven
  on the emulator screen in this window.
- The import-by-picker flow shares the same core
  validation as the folder drop and is covered by the
  import tests, but the picker itself was not driven on
  the emulator; the folder-drop path was, end to end.
- The approval prompt's rung and expiry lines sit below
  the visible fold of the sheet in capture 145; the ask
  object carries them (the Phase 7 prompt shape is
  unchanged), but the capture does not show them.
- David's on-phone proofs remain his: drop a real
  playbook of his own, approve it, and watch it load in
  a real job, plus the still-open items from earlier
  releases.
