# DRIFT 0.36.90: attach a skill from chat (KG32)

## What shipped

- New module core/35-skill-attach (pa-skill-attach),
  one job per file: config (the attach limits),
  diag (the Beacon event names), model (one
  attachable skill as the surfaces show it), picker
  (the picker sheet's filter, grouping, ordering,
  cap, and empty texts), slash (the menu query over
  the composer text, the match ranking, the ranked
  and capped list, the pick decision, textAround,
  and composeSend). Fourteen unit tests in the crate.
- Named settings in core/01-config:
  skill_attach_picker_cap (100),
  skill_attach_slash_cap (12),
  skill_attach_token_max_chars (48),
  skill_attach_description_max_chars (120).
- app-core skill_attach_jni: four thin wires
  (nativeSkillAttachPickerJson,
  nativeSkillAttachSlashJson,
  nativeSkillAttachPickJson,
  nativeSkillAttachCompose). The entries come from
  the one catalog through skills_jni's SkillsCore
  (made pub(crate) for this), filtered to the skills
  the existing loader may load: enabled,
  user-invocable, and usable (built in or pinned by
  the owner to its current text). Descriptions are
  cut to the named cap. Character offsets cross the
  seam as Java UTF-16 offsets and convert at the
  wire.
- core/13-skills gained Source::badge_word, the
  original's SkillUsedBadge words (bundled, yours,
  workspace), so a skill is identified by name plus
  source word on both new surfaces, matching how
  pins are keyed (name plus source).
- Java: SkillAttachSheet (the picker sheet in the
  SheetUi bottom sheet shape: Skills title, the
  original's subtitle, Search skills field, grouped
  rows, empty texts), SlashSkillList (the docked
  list over the composer: ranked rows, first row
  highlighted on a non-empty query, the no-match
  note, the arguments hint row with the
  "instructions, optional" usage, the unknown
  note), MainActivity wiring (attachedSkill state,
  the chip in the attach bar with its source word
  and close, the "Add a note or send" hint, a
  TextWatcher driving the list, sendMessage
  composing through nativeSkillAttachCompose and
  clearing the attachment on a successful send),
  and a PlusSheet "Attach a skill" row that opens
  the picker through a new Host callback.
- Telemetry: the shell pulses skill_attach_picker_
  opened, skill_attach_picked, skill_attach_slash_
  shown, skill_attach_slash_picked,
  skill_attach_cleared, and skill_attach_sent
  through the app telemetry channel (Beacon). Event
  names only, never a skill's text, a query, or any
  chat content.

## One load path

Attaching loads nothing by itself. A pick sets
composer state; Send composes "/name note" (the
original's composeSend) and the composer's existing
send path carries it into the prepare seam in
skills_jni, which loads the named skill exactly as
it does for a slash name typed by hand, command
expansion and all. There is no second skill engine.
Attaching also grants nothing: David's law stands,
a skill's allowed-tools list is data, never an
approval, and no code here touches the approvals
ladder.

## Deliberate differences from the original

- The slash list carries skills only. The original's
  menu mixes built-in commands and snippets into the
  same list; ours has no snippet store yet (KG33)
  and its built-in slash words already resolve
  inside the existing send path, so this list is the
  skill section of the original's menu with the same
  ranking. The group filter chips (All, Commands,
  Skills, Snippets) do not appear: with one group
  they would be decoration.
- The picker sheet's door is the plus sheet's
  "Attach a skill" row. The original also opens the
  sheet from its /skills slash command; in ours
  "/skills" is not a skill name and keeps its
  existing behavior (plain text through the send
  path), unchanged by this release.
- The picker sheet is a plain-view bottom sheet in
  our SheetUi shape, not a Compose ModalBottomSheet;
  ours has no Compose anywhere. Grouping, search,
  row shape, and empty texts follow the original.
- The attached chip stands in the attach chips bar
  over the composer instead of inside the text
  field (our field is a plain EditText). It shows
  "/name", the source word, and a close that clears
  it; the hint reads "Add a note or send" while one
  is attached, both the original's behaviors.
- The picker search lowercases the name and
  category before matching; the original compares
  the query against the raw name and category (its
  names are lowercase in practice). The ranked list
  maps the original's title and subtitle ranks onto
  our name and description: a description that
  starts with the query ranks 3, one that merely
  contains it ranks 4, where the original folds
  both into its title-or-subtitle rank 4. Order
  inside the list is otherwise the original's.
- List caps are named settings (picker cap, slash
  cap) instead of the original's height-only cap;
  the slash list's on-screen height is still capped
  by the sheet shape it docks in.

## Gates and build

- Gate counts and build receipts are in the PR
  receipts comment for this release. The local VM
  ran out of home quota mid-gate (other lanes'
  target dirs), so the full workspace gates of
  record ran on ubuntu-server on a hash-verified
  identical tree; the new crate's own tests and the
  full-tree javac also ran locally (javac exit 0,
  402 classes, log read directly).

## Emulator proof (harness90, adb port 6164, 2026-12-27)

The APK was installed on harness90 and dumpsys
read versionCode 133, versionName 0.36.90 BEFORE
any capture. Captures live in docs/proof-0.36.90/
on this branch.

- 90-04-picker.png: the picker sheet opens from
  the chat plus sheet's "Attach a skill" row and
  lists the installed skills grouped under
  "general", each row "/name", its source word
  (bundled), and the description.
- 90-05-picker-search.png: typing "files" in the
  sheet's search field narrows the list to
  /app-files alone.
- 90-06-attached-chip.png: tapping /app-files
  closes the sheet; the composer carries the chip
  "/app-files · bundled" with its remove control,
  and the hint reads "Add a note or send".
- 90-07-sent.png: sending with the note "where is
  my file" sent the composed text "/app-files
  where is my file" as the user message, the stub
  door answered, and the chip cleared. The stub's
  wire log for that request carries the full
  Loaded playbooks block with the complete
  app-files SKILL.md body, injected by the
  existing loader: the attach took effect through
  the one load path.
- 90-08-slash-list.png: typing "/app" in the
  composer opens the slash list filtered to the
  app skills, each row with source word and a one
  line description.
- 90-09-slash-attached.png: tapping /app-gmail in
  the slash list attaches it through the same path
  (chip "/app-gmail · bundled").
- 90-10-slash-bare.png: a bare "/" lists the
  skills unfiltered.

The stub door was lane 0.36.86's leftover stub
server on port 18286, which the cloned AVD's
seeded provider points at; the model had to be
re-picked once in the model picker before the
first send would enable. That is the cloned
fixture's stale state, not this release.

## PHONE-PROOF (exact end-test steps)

The emulator proof covers the picker, the attach
chip, the composed send, and the slash list on the
harness90 instance. These settle only on David's
phone:

1. Real model load through the sheet: open a plain
   chat, tap the plus button, tap Attach a skill,
   pick a skill whose instructions you can recognize
   (for example one that answers in a set format),
   type a short note, send, and confirm the reply
   follows the skill's instructions. Then open the
   run's record and confirm the skill stands in the
   loaded playbooks for that turn.
2. Keyboard behavior: with the on-screen keyboard
   up at phone width, type "/" and confirm the
   slash list sits over the composer and stays
   reachable, and that picking a row leaves the
   words typed around the slash word in the
   composer.
3. The clear path mid-draft: attach a skill, type a
   note, tap the chip's close, and confirm the note
   stays, the chip is gone, and the send goes out
   as plain text with no skill loaded.
