# DRIFT 0.36.26: The renames, Code and Assistant, Pals to Pros

## What this release is

Two visible renames David ordered on 2026-12-24, shipped
together because they are one kind of work and one string
sweep covers both:

- Phase 21 step 1: the plain conversation mode stops
  being called Chat and is called Assistant. The two
  modes read Code and Assistant wherever they are named
  together.
- Phase 22 step 1: Pals are Pros. Every user-visible
  place that named the feature says Pro.

The rule, on the 0.31.0 precedent: visible names only.
Stored keys, the pa-pals crate name, class and file
names, the Pal data format, JNI names, and config keys
do not rename. No behavior changes anywhere. This
release touches no Rust code at all: the whole diff is
Java display strings in seven shell files, plus
VERSION and CHANGELOG.

## The sweep

Method: every string literal in the shell (app-android
Java sources) and the core (core and app-core Rust
sources) containing the word Pal or the word Chat was
listed, read in context, and dispositioned one by one.
Pre-rename counts: 72 Java lines and 40 Rust lines
carrying Pal; 26 Java lines and 19 Rust lines carrying
Chat. Post-rename, the same sweeps were re-run and
every remaining line is accounted for below.

### Renamed: 54 string replacements

Pal to Pro, 47 replacements:

- PalEditActivity.java, 30: the editor title (New Pro,
  Edit Pro), the built-in note, the name, description,
  instructions, and persona field hints, the thinking,
  knowledge, tool set, strictness, shared history, and
  skills notes, the Save Pro button, the Brain dialog
  title, and every cap and refusal popup (knowledge
  full, knowledge total, skills full, skill duplicate,
  skill total, name required, name length, starters
  cap, save failure).
- PalsActivity.java, 14: the screen title Pros, the
  intro paragraph, the New Pro button, the Built-in
  Pros and Your Pros sections, the empty library line,
  the library full dialog, the copy failure dialog,
  the switch dialog, and the delete dialog title.
- QuickMenu.java, 1: the Pros row.
- SettingsActivity.java, 2: the Pros row label, and
  the Assistant settings body sentence "on its Pro,
  under the Pros row."

Chat to Assistant, 7 replacements:

- HomeActivity.java, 1: the home mode segment's second
  half now reads Assistant; the pair reads Code and
  Assistant (capture 560).
- AgentRunner.java, 1: the run environment label,
  (code ? "Code" : "Assistant"). Phase 21 step 1 names
  this label explicitly. Nothing in the shell or the
  core parses this string; the sweep for equality and
  containment checks on the literal came back empty.
- SettingsActivity.java, 3: the settings row and its
  slot title read Assistant settings, and the body's
  first sentence reads "There is no single assistant
  settings screen."
- FileImporter.java, 2: the attach refusal now reads
  "Assistant can read text files and PDFs with
  readable text." See the borderline calls.

### Kept, with reasons

Everything below was read and deliberately left as is.

Diagnostics (kept: the diag channel is not a user
surface, and its "pals:" prefix is a channel name):
the Pal and pal diag strings in Pals.java (12),
PalEditActivity.java (2), AgentRunner.java (1), and
PalsActivity.java (2); in Rust, the validation and
store reason strings in core/15-pals pal.rs (24) and
store.rs (6), the builtins.rs parse reasons (2), and
the app-core agent_jni.rs run note (1). One Rust test
in store.rs matches a diag string verbatim; it is a
test of the diagnostic, not of a format.

Code documentation (kept: comments use the code name
of the feature, like the class names do): the Pal
mentions in comments and format docs in Pals.java,
PalEditActivity.java, PalsActivity.java, and
AgentRunner.java; in Rust, the doc comments in
pal.rs, store.rs, and pals_jni.rs (5 lines). The
built-in preset data file (core/15-pals/assets/
pals.json) contains no Pal wording at all; Aide,
Coder, and Researcher keep their preset names.

Identifiers the sweep pattern caught (kept: not text):
Pals.palToJson, Pals.brainSummary, Pals.MAX_USER_PALS,
and the stored JSON key pal_tool_set.

Model-facing prompt text (kept: bytes sent to a
model are behavior, and this release changes no
behavior): core/15-pals prompt.rs builds the Pal
prompt block with "# Selected Chat agent", "ordinary
Chat/Code conversations" (also in its test), and
"Instruction-only Chat skill" (also in its test).

Chat naming a conversation, not the mode (kept):
ChatDetailsSheet "Chat details"; ChatRenameDialog
"Chat title" and "Rename chat"; ContextSheet "Chat
history stays visible."; the drawer's "Chats" list
tab in HomeActivity; HomeRows' untitled-conversation
fallback "Chat" and its per-conversation "Chat
details" and "Delete chat" menu; SavedActivity's
FALLBACK_TITLE "Chat"; ChatStore's DEFAULT_TITLE
"New chat"; FindBar's "Find in chat"; the
OnboardingActivity sentences about chats living on
the device and running through a provider (3);
SettingsActivity's "Chats and settings" line;
FileImporter's "too large to read in chat" line
(below); and every lowercase chat in diag strings.

The tool family (kept: Phase 21 names the chat tool
family as left alone): "Chat tools" in
SettingsActivity (3 lines, the row, its subtitle, and
a mention inside the Coding row's body), ToolsActivity
MASTER_TITLE, core/15-pals resolve.rs family display,
and the model-facing refusal in core/08-tools-chat
("Chat tools are turned off..."). The family id
chat_tools is a stored tool set value and never
renames.

Product names (kept): "Connect your ChatGPT account"
in SettingsActivity, and "Output limit managed by
ChatGPT" in core/16-cloud-brain thinking_specs.rs.

Test fixtures (kept: data, not display): the
app-core threads.rs and saved.rs fixtures titled
"Chat t100" and friends (9 lines), and the
stream.rs test references to Wire::ChatCompletions,
which are code.

### Borderline calls, recorded

1. FileImporter refusal, renamed. "Chat can read text
   files and PDFs with readable text" names the mode
   as the acting reader; in the renamed world the
   Assistant is that reader, so the sentence follows
   the mode. The original's refusal named Chat the
   same way.
2. AgentRunner environment label, renamed. The line
   is assembled for the model, but Phase 21 step 1
   lists the run environment label as part of the
   rename, and the string is built fresh per run and
   parsed by nothing.
3. SettingsActivity "Chat settings", renamed to
   Assistant settings. The row sits in the "Your
   assistant" section and names the mode's settings.
   Inside its body, "Standing instructions for a chat"
   keeps chat, because there it names one conversation.
4. The drawer's "Chats" tab, kept. It labels the list
   of conversations under the mode segment, not the
   mode; the segment directly above it carries the
   rename (capture 560 shows both).
5. GuideActivity's roadmap line "Phase 4: Chat home",
   kept. It is the historical name of the phase as it
   shipped, in an in-app record of the build order;
   renaming it would falsify the record.
6. FileImporter's "too large to read in chat", kept.
   "In chat" names the conversation the file would
   ride in, not the mode label.

## Gates

Run on ubuntu-server in the staged branch tree (the
local full run stalled past 28 minutes under cross-lane
CPU contention on this VM; the local run and its queued
clippy were stopped once the server run finished):

- cargo test --workspace: 1,333 passed, 0 failed.
- cargo clippy --workspace --all-targets: no findings
  in this release's diff (the release touches no Rust);
  the tree carries two pre-existing warn-only style
  lints (a manual char comparison in pa-pals
  knowledge.rs, a clone-to-slice in a pa-skills test),
  both present before this branch and untouched.
- cargo fmt --all -- --check: clean.
- javac (the build.sh shape, aapt2 link plus javac
  -source 8 against android-34): exit 0, 354 class
  files, warnings only the pre-existing shizuku notes.

## Proof

Own emulator instance: AVD harness26 on ubuntu-server,
adb emulator-5580, work area /mnt/alphaflux-data/lulu/
emu26/. The branch APK was built on ubuntu-server from
the branch tree (build-0.36.26.sh): 134,432,818 bytes,
sha256 f419032b..., signer SHA-256 unchanged
(175b1863...), readelf sweep clean (six libraries,
NEEDED entries only siblings and Android system libs).

Storage compatibility was proven on the real surface,
not only by the storage tests: the published 0.36.22
APK (feed build, code 66, verified by dumpsys) was
installed first; a Pal named Compat Pro was created
and saved through its editor; the 0.36.26 build was
then installed over it (code 70, verified by dumpsys
before captures). The same record renders under Your
Pros in 0.36.26 with its data intact (captures 561
and 561b). No stored key, JSON field, or file format
string appears in this release's diff.

Captures, in ~/workspace/phone-agent-rust/app-captures/
captures/:

- 560-home-mode-assistant.png: the home drawer with
  the mode segment reading Code and Assistant,
  Assistant selected.
- 561-pros-list.png: the Pros list: title Pros, the
  "A Pro is a brain..." intro, New Pro, Built-in Pros
  (Aide, Coder, Researcher), Your Pros, and the
  Compat Pro card at the foot.
- 561b-your-pros-compat-record.png: the list scrolled
  to Your Pros, Compat Pro named.
- 562-new-pro-editor.png: the editor titled New Pro,
  with the Pro name field and the "What this Pro is
  for" and "What this Pro should be and do" hints.
- 563-assistant-empty-state.png: the Assistant mode
  empty state, hero, greeting, and starters, in
  Assistant mode after the upgrade.

## Honest notes

- The Assistant empty state and the mode segment are
  the same surfaces that said Chat before; only the
  words moved, which is the release.
- The picker proof in the Phase 22 gate list is the
  Pros list and the QuickMenu Pros row; the in-chat
  Pal picker carries no Pal wording of its own (its
  rows are Pro names), so there was nothing to rename
  or capture there beyond the list itself.
