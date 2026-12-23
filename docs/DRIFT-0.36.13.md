# DRIFT 0.36.13

David's calls from his phone screenshots,
2026-12-22 23:22 EST: "The thinking needs to be on
the model card the whole bottom section needs to
go away also the top is stupid looking and needs
to be smaller and show the name of the model."
Three changes, all in the Java shell. No Rust
changes, no config changes.

## Change 1: the Thinking switch lives on the
current model's card

In ModelPickerSheet, modelRow now builds the card
as a vertical layout: the head row (provider tile,
text column, check badge) exactly as before, and,
for the current model's card only, a divider and
the thinking row under it, inside the card's
background. The thinking row itself is the same
code that sat in the footer: thinkingRow,
thinkingValue, writeThinking, and refreshThinkingRow
are unchanged, so the 0.36.4 scoping is preserved
exactly (per-thread value under This chat, global
otherwise; a flip writes at once through
UiSettings; the state line names the scope, appends
the on-device engine note for a local current
model, and names a non-thinking model instead).
Other models' cards do not grow switches.

The row and its switch take their own taps, so
flipping the switch does not fire the card's pick
listener; capture 388 proves it on the emulator
(the sheet stayed open through the flip).

## Change 2: the picker's bottom section is gone

Deleted whole, nothing replaces it: footer(),
refreshFooter(), footerScopeText(), infoButton(),
the State fields footerScope, footerName,
footerSub, footerBtnText, and the constants
INFO_RING, INFO_BOX, FOOTER_BTN_H. The sheet now
ends with the options row. applyScope calls
refreshThinkingRow where it called refreshFooter;
the rebuilt current card's thinking row reads the
new scope's value at build. UiTheme's
COLOR_FOOTER_BTN_BG went too: the deleted footer
button was its only user in the tree (grep over
the whole repo), and its comment line went with
it. CHECK_GLYPH and DIVIDER_H stay: the check
badge uses the first, the new card divider the
second.

One behavior the deletion carries: the circled-i
details button lived in the footer, so its toast
(provider, context, size, download state) is gone
with the section David ordered removed. The same
facts still show on the card itself (provider and
context in the subtitle, size in the catalog
facts line).

## Change 3: compact top bars

HomeSurface: TOP_BAR_H 48 to 40, a new TOP_BAR_BTN
of 36 scoped to the top bar through an iconButton
overload (the menu button and headerButton use
it), and the model chip's padding tightened from
12 by 8 to 10 by 5. The chip already named the
model; it still does (captures 386 and 390).

MainActivity: the header's literal 48 is now a
named HEADER_H of 40, with HEADER_BTN 36 through
the same overload pattern, and modelBox carries
the same pill the home chip uses
(UiTheme.pill over COLOR_SURFACE, padding 10 by 5,
WRAP_CONTENT height) so both screens show the
model name in the same compact pill. refreshHeader's
text logic is untouched (title, or title plus
provider name joined by META_SEPARATOR for a
remote pick).

UiTheme.ICON_BTN stays 44 everywhere else: the
composer buttons in both files call the original
iconButton, and captures 386 and 391 show them
visibly larger than the top bar buttons, as
intended. The 36 dp top bar buttons are below the
usual 48 dp touch target guidance; that is
David's explicit call for a smaller top, recorded
here.

## Proof (emulator, captures 386 to 392)

The emulator showed the Welcome screen at drive
start, the known artifact the batch 3
investigation explained (neither onboarding mark
present in the rig's app data). The drive
onboarded fresh and downloaded Qwen 3.5 0.8B
(Lightweight), which also left the rig holding a
model mark.

- 386: Chat home after onboarding. The compact top
  bar: menu button, model pill, dots button in a
  slim band; composer buttons below keep their
  full size. The pill reads "No model" here
  because no pick had been made yet; 390 is the
  same bar after the pick.
- 387: the picker. The current (Lightweight) card
  carries the Thinking row under a divider inside
  the slate card: "On for all chats. The on-device
  engine manages its own thinking.", switch on.
  The Balanced and Powerful cards carry no switch.
  The sheet ends with the options row: no scope
  summary line, no name row, no Current model
  button.
- 388: the switch tapped off on the card. The
  sheet stayed open (the flip did not pick the
  model), the switch reads off, and the state line
  reads "Off for all chats. The on-device engine
  manages its own thinking."
- 389: the sheet dismissed and reopened. The
  switch is still off with the same state line:
  the flip persisted through the stored value, not
  the view.
- 390: the card head tapped to pick (the sheet
  dismissed, as before), and the home pill now
  names the model: "Lightweight". Thinking was
  flipped back on before the pick, so the rig is
  left at the default.
- 391: a new Code chat (MainActivity). The header
  is the compact bar with the model name in the
  new pill, against capture 313's plain text name
  and taller bar on the old build.
- 392: the picker opened from that Code chat: the
  scope chip is present and the current card
  carries the switch, checked on, state line "On
  for all chats...".

## The shared emulator, stated plainly

This rig is shared by the parallel release crews.
Partway through this drive, another crew's work
took the foreground (the transcribe bench app),
and by the time this drive resumed, that crew's
0.36.15 build (versionCode 59) was installed over
this build. Captures 386 to 392 were all taken
while build 57 was the installed build (verified
at install: versionCode 57, versionName 0.36.13,
and the new UI is visible in the captures
themselves). The one extra drive this release
meant to run, the This chat scope flip below, was
abandoned rather than fight another crew over the
rig mid-proof.

## Honest gaps

- The This chat thinking flip was not driven end
  to end in this release (see above). The All
  chats flip and its persistence are proven; the
  This chat write path is the same unchanged
  UiSettings pair, and the scope chip renders in
  the Code chat picker (capture 392), but no
  capture drives a This chat flip. This is the
  same gap DRIFT-0.36.4 recorded; it stays open.
- The wire-level proof from 0.36.4 (the stub
  door's logged bodies, captures 250 and 251) was
  not re-run. The switch's write path is
  byte-identical code moved to a new parent view;
  this release proves the relocated control drives
  the same stored value (flip, state line, and
  persistence across a reopen). The reasoning
  exclude field's presence in request bodies
  rests on 0.36.4's proof.
- When the current model's row is filtered out of
  the rendered list (a search or tab that excludes
  it, or the preview cut when it sits beyond the
  first five rows with Show all off), no card
  carries the switch in that render, and when no
  model is current there is no switch anywhere in
  the sheet. That is the honest consequence of the
  switch living on the current model's card,
  David's design; the switch is there whenever
  the current card renders.
- All proof is emulator-side. David's phone is
  the closing proof, as with every release.

## Gates and build

- cargo test --workspace: 1,182 passed, 0 failed.
  cargo fmt clean. Clippy exit 0 with only the
  known state (the 29 manifest lints warnings and
  the one pre-existing pa-pals style suggestion);
  this branch touches no Rust.
- Java: full-tree javac (139 sources plus
  generated R.java against android-34) exit 0,
  344 class files, run on this tree and again on
  the judge's test-merge tree.
- No-secret grep and em dash grep over the branch
  diff: clean.
- This VM OOM-kills the fat-LTO release link, so
  the APK was built on ubuntu-server from the
  same tree: signer SHA-256 begins 175b1863
  (unchanged), readelf sweep clean on all six
  libraries (NEEDED entries only siblings or
  Android system libraries).
- Proof build: 133,920,746 bytes against the
  146,800,640 cap (140 MiB, raised by David
  2026-12-23). The published build's bytes and
  hash are in STATUS.md; packaging bytes differ
  between invocations of the same tree.

## Landing

Landed under the PR flow, built in
parallel per David's 2026-12-23 order: branch
release/0.36.13 off the 0.36.12 merge (f575def),
PR #4, manual judge verdict with receipts on the
PR, squash merge, branch deleted, feed published
from the merged result. One flow note: GitHub
refuses a pull request with zero commits between
the branches, so the draft PR opened with the
first commit (4034f64) instead of at branch
start. The recon for this release was written
against the 0.36.9 tree; NG11 had since grown
ModelPickerSheet and moved every line number, and
refreshHeader joins with META_SEPARATOR (a middle
dot), not the hyphen the recon described. Every
recon claim was re-verified against the current
tree before editing; the tree won where they
differed.
