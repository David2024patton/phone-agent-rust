# DRIFT 0.31.0: the rename to Alpha83

David renamed the app. The new name is Alpha83, his own
coinage (Alpha plus his birth year), picked 2026-12-21
after a 27 name collision hunt; the sweep verdict and
the decision are recorded in the Settled entry in
docs/HARNESS-PLAN.md. This release changes the
user-visible brand only.

## Method

The whole repo was grepped for AlphaAide and ALPHAAIDE
before any edit: 187 lines across about 85 files. Every
hit was sorted into one of three piles before work
started: changed (a person sees it), plumbing (changing
it breaks updates, sign-ins, or saved data), and fence
(left in place, listed below for David to judge).

## Changed

37 user-facing strings in 20 Android files: the
manifest application label and the eyes service label,
the chat speaker label in ChatLog, the in-app home
name, the workspace hero content description, the
Settings headline and About and up-to-date lines, the
onboarding and guide text, the eyes (perception)
screens and tool status lines, the second-screen
(virtual display) status lines in pa-virtual-display
policy, notification titles and texts (capture, voice
session, download, hands), the voice sample line and
the Apps guidance line, the Shizuku status lines, the
location error sentence, the debug log share subject,
the update toast, and the capsule display name.

In Rust: the standing identity core in pa-config now
opens "You are Alpha83," (default and its test mirror),
the GitLab connector's not-set-up error names Alpha83,
and five connector READMEs plus the Bitbucket case doc
carry the new name. Docs: new entries in CHANGELOG.md,
STATUS.md, and a Settled entry in docs/HARNESS-PLAN.md.
app-android/VERSION moved to 39 / 0.31.0.

One catch from the coordinator's own post-lane sweep:
the two second-screen status lines in
core/11-virtual-display/src/policy.rs are user-facing
strings, not comments, and no lane owned them. They are
changed in this release and counted above.

## Token accounting

The identity core went from 435 to 433 chars (the name
loses two chars). The core's own estimate is unchanged
at 109 tokens. The assembled identity the session
charges (core plus a newline plus the armor line) went
from 190 to 189 tokens, because the assembly estimate
rounds over the whole stapled text and two fewer chars
cross one rounding step. The local identity cap (400)
did not move. The pinned session test was renamed to
default_identity_core_loads_189_tokens_with_no_identity_
refusal and asserts 189; the STATUS entry records the
same figures. No output filter was added; the name in
the prompt is the whole change, as in 0.29.0.

## Settings migration

An installed app saves its full settings set, so a
phone can hold an older default identity core in
settings.json. The 0.29.0 loader already upgraded a
stored core equal to the pre-0.29.0 default. This
release adds PRE_0_31_0_AGENT_IDENTITY_CORE (the exact
0.29.0-era default) to core/01-config/src/store.rs, and
the loader now upgrades a stored core equal to either
known default to the Alpha83 default. A core the user
edited matches neither and is left alone. Tests pin all
three directions.

## Plumbing, deliberately unchanged

- The Android package name (net.itak.phoneagent), class
  and file names, and config keys.
- The signing key: same keystore file
  (app-android/alphaaide.keystore), same alias, same
  certificate (SHA-256 begins 175b1863). The rename
  does not change the key, so updates install over the
  top.
- The KeyVault record names and the Android Keystore
  alias alphaaide_provider_keys (changing it would
  orphan every saved provider key).
- The memory export format string
  alphaaide-memory-export (changing it would break
  imports of files already exported).
- The update feed address and the releases repo name.
- The OAuth return scheme alphaaide://oauth and
  everything that pins it: the manifest data element,
  the forgejo_redirect_uri default and its assert,
  ForgejoActivity.REDIRECT_URI, the Forgejo connector
  tests, and its SETTINGS.md row. Changing the scheme
  would break the Forgejo sign-in return on every
  registered instance.
- Thread names and internal names (alphaaide-eyes,
  alphaaide-pixelcopy, and the rest), and the two
  historical store constants above, which must keep the
  old text byte for byte or the upgrade checks fail.
- SIGNING.md, which records the key under its real
  file and alias names.

## Fence: left in place for David to judge

- Code comments and doc comments that name the app:
  Java file headers (UiTheme, SettingsPalette,
  PerceptionService, and others), the pa-config doc
  comments describing the registered OAuth apps, the
  virtual-display contract and host doc comments, and
  the icon generator docstrings.
- The six forge User-Agent constants in app-core
  (github, gitlab, forgejo, bitbucket, azuredevops,
  sourcehut JNI files), which still send "AlphaAide"
  to the forge servers on every request.
- The memory export's suggested file name in
  MemoryActivity (alphaaide-memories.json). The format
  inside the file is plumbing (above); the file name
  itself is only a suggestion in the save dialog.
- Historical documents: past CHANGELOG and STATUS
  entries, the earlier HARNESS-PLAN Settled entries
  and phase notes, MAPPING-LEDGER entries, the
  docs/drift notes, DRIFT-0.10.2 through DRIFT-0.30.0,
  and the prose of SIGNING.md. They describe the app
  under the name it carried when they were written.
- Test fixtures that name a foreign app
  (net.itak.alphaaide in the perception tests) and the
  synthetic identity strings in the agent-loop tests
  ("You are AlphaAide." as arbitrary fixture text, not
  the shipped default).

Context, outside this repo: the GitHub and GitLab
OAuth app registrations were renamed to Alpha83 on the
providers' side in the same cycle. The in-code comments
that describe those registrations still use the old
name and sit in the fence above.

## Gates

- Workspace tests: 984 passed, 0 failed (983 at 0.30.0
  plus the new store upgrade test). One pin moved with
  the rename: the assembled identity figure, 190 to
  189, above.
- cargo clippy and cargo fmt --check: clean.
- Readelf sweep of the shipped APK: six libraries
  (libggml-base, libggml-cpu, libggml, libllama,
  libmtmd, libphoneagent); every NEEDED entry is a
  sibling library or an Android system library (libc,
  libm, libdl). No libomp, no libc++_shared.
- Signer: the existing key, certificate SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d.
- No-secret grep: no matches outside the pre-existing
  fake test fixtures.
- APK: 104,576,918 bytes, 280,682 bytes under the
  104,857,600 feed limit. Badging reads versionCode 39,
  versionName 0.31.0, application label Alpha83.

## Proof

Emulator captures in app-captures/captures, PNG plus
XML, each viewed by the coordinator:

- 181-launcher-alpha83: the system app drawer shows
  David's emblem with the label Alpha83 under it (the
  launcher XML carries text and content-desc Alpha83).
- 182-chat-alpha83-label: the stored two exchange
  thread from capture 171, blue user bubbles, both
  replies labeled ALPHA83.
- 183-settings-alpha83: the Settings screen, guide
  card headline "Learn Alpha83".

## Honest gaps

- Proof is emulator side. The closing proof is
  David's phone: the update pop-up offering 0.31.0,
  the Alpha83 label in his drawer, and ALPHA83 over
  AlphaSi's replies.
- The identity core change reaches an install only
  when its stored core matches a known default (the
  upgrade chain above) or on a fresh install. David's
  phone holds the untouched default, so his upgrades
  on first load; a hand-edited core would keep
  whatever name it carries, by design.
- The fence list above is real: server logs at the
  forges will still show an AlphaAide user agent, and
  exported memory files still suggest the old file
  name, until David rules on them.
