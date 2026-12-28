# Drift 08: First run and first chat home

Lane: FIRST RUN AND FIRST CHAT HOME. Analysis only, no code was changed.

Reference: `harness-captures/captures/` 01-first-launch.png through
07-home.png, plus the matching XML dumps 01-ui.xml through 07-ui.xml.
All reference text below is quoted exactly from those XML dumps and
checked against the PNGs.

Ours (v0.10.1, branch phase1-chat-apk), read from source:
`app-android/src/net/itak/phoneagent/OnboardingActivity.java`,
`PrivacyRow.java`, `StepDots.java`, `TierCard.java`, and
`HomeActivity.java` for the 07 comparison. Supporting facts pulled
from `HomeRows.java` (chat list empty line), `ModelCatalog.java` and
`core/02-model-store/src/catalog.rs` (tier card words, which are
computed in Rust and handed to the cards as JSON).

Big picture: the reference first run is a 4-step capability checklist
(welcome, file access, power-ups, all-set summary). Ours is a 2-step
flow (model pick, privacy page). Several reference steps describe
capabilities AlphaAide does not ship; those entries are marked
reference-only so the fix lane does not invent features.

---

## Entry 1: Notification permission is asked before any setup content

- Capture: 01-first-launch.png, 01-ui.xml.
- Reference: The very first thing on first launch is the system
  notification dialog, shown over the welcome screen (the welcome
  cards are visible dimmed behind it). Dialog text:
  "Allow AndroidHarness to send you notifications?" with buttons
  "Allow" and "Don't allow". The ask happens before the user has
  seen a single setup step, and its result is remembered and shown
  again later (see Entry 7, the Notifications row in Power-ups is
  already in the done state).
- Ours: `HomeActivity.onCreate` calls
  `requestPermissions(POST_NOTIFICATIONS)` in the same method that
  launches `OnboardingActivity`, so the system dialog lands on top
  of our step 1, the model pick. There is no welcome screen under
  it, no in-app framing before it, and the result is never shown
  back to the user anywhere in onboarding.
- Fix: Sequence the ask so it fires over the first onboarding
  screen (the welcome screen from Entry 2), not over the model
  pick, and keep the grant result so a later step can show it as a
  done row the way the reference does. The dialog wording itself is
  Android system text and is not ours to copy.

## Entry 2: No welcome screen; the flow opens on the model pick

- Capture: 02-after-notif-permission.png, 02-ui.xml.
- Reference: A welcome screen: the app mark in a scalloped badge,
  headline "Welcome to AndroidHarness", body "Your coding agent,
  right on your phone. Let's get you set up.", then two large
  choice cards with icon, title, one-line body, and a right arrow.
  First card (filled, primary): "Start fresh" / "Set up a brand new
  AndroidHarness". Second card (light): see Entry 3.
- Ours: There is no welcome screen. The first screen of
  `OnboardingActivity` is the model pick, headline "What model
  would you like to use?". The user is making a multi-hundred-MB
  download decision as the first act of the app, with no greeting
  and no "what is this app" line before it.
- Fix: Add a welcome screen as step 1 in the reference shape: mark,
  "Welcome to AlphaAide" headline, one-line body, and one primary
  card that enters setup. The body wording must be ours and true:
  the reference line sells a coding agent, which AlphaAide is not
  yet, so adapt the pattern, do not copy the sentence.

## Entry 3: "Restore AndroidHarness" card is reference-only

- Capture: 02-after-notif-permission.png, 02-ui.xml.
- Reference: Second welcome card: "Restore AndroidHarness" /
  "Bring back your chats and settings from a backup file", with a
  restore icon and right arrow.
- Ours: No counterpart. AlphaAide has no backup or restore feature
  anywhere in the app.
- Fix: No counterpart, reference-only element, do not copy. Do not
  add a restore card until a real backup/restore feature exists;
  a card that opens nothing would be a fake door.

## Entry 4: Step count and "Step N of M" framing

- Capture: 03-ui.xml, 04-ui.xml, 05-ui.xml, 06-ui.xml (the step
  indicator view carries content-desc "Step 2 of 4", "Step 3 of 4",
  "Step 3 of 4", "Step 4 of 4"; bounds [448,170][633,191]).
- Reference: The flow is 4 steps. The welcome screen counts as
  step 1 (it shows no indicator), file access is step 2, Power-ups
  is step 3, the summary is step 4. Every later step announces its
  position as "Step N of 4" to accessibility.
- Ours: `OnboardingActivity` builds `new StepDots(this, 2)`: the
  shipped flow has 2 steps and neither step carries any "Step N of
  M" text or content description.
- Fix: When the welcome screen (Entry 2) and the closing summary
  (Entry 9) land, set the step count to the real number of shipped
  steps and give the indicator a "Step N of M" content description
  matching it. Do not label the flow "of 4" unless four real steps
  ship.

## Entry 5: Progress indicator shape and placement

- Capture: 03-setup-start.png, 04-setup-step3.png,
  06-setup-step4.png.
- Reference: A centered row near the top of the screen. Completed
  steps are small filled dots, the current step is one elongated
  pill, upcoming steps are small pale dots. On step 2 the pill is
  the second element; on step 3 the third; on step 4 the fourth,
  with three small filled dots before it.
- Ours: `StepDots` renders every step as a uniform 40dp x 4dp bar
  (`UiTheme.STEP_BAR_W = 40`, `STEP_BAR_H = 4`, gap 8). Steps up to
  and including the current one are all full accent bars, the rest
  edge color, so current and completed steps look identical and
  nothing reads as a dot. The row sits left-aligned at the top of
  the root layout instead of centered.
- Fix: Rework `StepDots` to the reference treatment: small dots for
  completed and upcoming steps (accent vs pale), one elongated pill
  for the current step only, row centered horizontally.

## Entry 6: File access step is reference-only; its optional-step pattern is the reusable part

- Capture: 03-setup-start.png, 03-ui.xml ("Step 2 of 4").
- Reference: Centered icon badge (SD card glyph in a scalloped
  badge), headline "Allow file access", body "Optional. Without it,
  AndroidHarness works in its own folder and asks when a task needs
  your files." Then two permission cards, each with icon, title,
  body, and its own inline action button on the right:
  "All files access" / "Read and edit any folder, the way the
  terminal and file tools expect. Best for coding." / button
  "Allow" (filled); and "Photos & media" / "Read your photos,
  videos and music." / button "Allow" (outline). Bottom bar: "Back"
  text at left, filled pill "Skip for now" with a right arrow at
  right. The primary button says "Skip for now", not "Continue",
  because the whole step is optional.
- Ours: No counterpart. Onboarding never asks for any file or media
  permission, and AlphaAide ships no terminal or file tools in this
  phase (the Tools card on home is a labeled Phase 6 slot).
- Fix: No counterpart, reference-only step, do not copy. Asking for
  all-files access now would be asking for a capability the app
  does not use. What carries over for the fix lane, when a real
  optional permission step exists: body text leads with "Optional."
  and states the fallback in the same sentence; each permission is
  its own card with its own inline "Allow" button; and on an
  all-optional step the primary button reads "Skip for now" instead
  of "Continue".

## Entry 7: Power-ups checklist step: framing pattern applies, two of its rows do not

- Capture: 04-setup-step3.png, 04-ui.xml ("Step 3 of 4").
- Reference: Headline "Power-ups" (top left), body "All optional.
  You can turn any of these on later in Settings." Then a checklist
  of capability cards. Each card is icon badge, title, one-line
  body, and either a done state (filled circle with a check, no
  button) or a small outline button whose label is the verb for
  that row:
  - "Notifications" / "Runs report progress and approvals" (done
    state, check; it was granted back in capture 01)
  - "Shizuku" / "Optional: full shell toolchain & background
    servers" / button "Refresh"
  - "Linux environment" / "Optional: bash, git, python, pip, node,
    npm for real commands" / button "Install"
  - "Battery optimization" / "Optional: keeps long runs alive on
    aggressive OEMs" / button "Fix"
  Bottom bar: "Back" at left, filled pill "Continue" with right
  arrow at right.
- Ours: No counterpart step. Onboarding has no optional-capability
  checklist at all. Notifications exist only as the bare launch
  dialog (Entry 1); battery optimization exemption is never asked
  anywhere, even though model downloads are exactly the kind of
  long run it protects.
- Fix: The Shizuku and Linux environment rows are reference-only,
  do not copy; AlphaAide has neither. The pattern is the fix: if an
  optional-capabilities step is added, copy this shape exactly:
  "All optional..." body line, one card per capability, the row
  button labeled with that row's own verb, and a granted/done row
  shown as a check badge with no button. The two rows that map to
  real AlphaAide needs are Notifications (result of Entry 1) and
  Battery optimization (for model downloads).

## Entry 8: Linux install completion is shown by a state-word swap, not progress numbers

- Capture: 05-linux-installing.png, 05-ui.xml (still "Step 3 of
  4", same Power-ups screen as 04).
- Reference: Despite the file name, the capture shows the completed
  state, not an in-progress one. Compared with 04, the Linux
  environment row has changed in place: the "Install" button is
  gone, the row is highlighted, the icon badge is replaced by a
  filled check circle, and the body text changes from "Optional:
  bash, git, python, pip, node, npm for real commands" to "Ready:
  bash, git, python, node and npm for real commands". There is no
  percent, no spinner, and no "Installing..." text anywhere in the
  PNG or the XML; the XML contains no progress element at all.
- Ours: No Linux environment exists. Our only in-flow progress is
  the model download, treated completely differently: a numeric
  percent on the TierCard itself (`TierCard.setPercent`) plus a
  status line under the cards (see Entry 12).
- Fix: No counterpart, reference-only step, do not copy; do not add
  a Linux row or a "Ready:" line for a feature we do not ship.
  Recorded as the reference's progress language for checklist rows:
  the state word in the body swaps ("Optional:" becomes "Ready:")
  and the action button is replaced by a check. If Entry 7's
  checklist step is ever built, use that pattern there instead of
  numeric progress.

## Entry 9: No closing summary step; the flow ends on the privacy page

- Capture: 06-setup-step4.png, 06-ui.xml ("Step 4 of 4").
- Reference: A dedicated closing screen: large filled check circle,
  headline "You're all set", body "Here is what's ready to go.",
  then summary chips with checkmarks naming what actually got
  enabled: "Notifications" and "Linux tools". Bottom bar: "Back"
  at left, filled pill "Start harness" with right arrow at right.
- Ours: There is no completion or summary screen. The flow ends on
  step 2, the privacy page, where the full-width primary button
  "Start chatting" sits under the privacy rows. Nothing ever
  recaps what setup accomplished: the model that was picked or
  downloaded is not named back to the user at the end of the flow.
- Fix: Add a closing step in this shape: check hero, "You're all
  set" style headline, one-line body, and chips naming only what is
  actually ready in AlphaAide (the downloaded model's tier name,
  notifications state if Entry 7 lands). Move the final call to
  action onto this screen; keep our own destination wording
  ("Start chatting" is fine as the label; "Start harness" is their
  product name, do not copy it).

## Entry 10: Bottom bar pattern: reference has Back plus a labeled pill on every step; ours has neither consistently

- Capture: 03-setup-start.png, 04-setup-step3.png,
  06-setup-step4.png.
- Reference: Every setup step uses the same bottom bar: a plain
  text "Back" at the bottom left, and a filled rounded pill at the
  bottom right carrying a right arrow and a label that fits the
  step: "Skip for now" (optional step), "Continue" (checklist
  step), "Start harness" (final step). "Back" and the primary
  button share one baseline at the same bounds on every step
  (Back [98,2196][180,2249]; primary text ends at x=880).
- Ours: Onboarding has no Back control on any step (system back
  only) and no shared bottom bar. Step 1's only bottom element is a
  centered, underlined text link: "Don't want to download a model?
  Use the app without one for now." Step 2's only bottom element is
  the full-width "Start chatting" button. No button in onboarding
  carries an arrow.
- Fix: Adopt the two-part bottom bar on every onboarding step:
  "Back" text button at left (hidden or disabled on step 1), filled
  pill with right arrow at right, label chosen per step. The skip
  path on the model step can keep its meaning, but it should live
  in this bar pattern instead of as a lone underlined link.

## Entry 11: Step headline and body pattern: ours asks a question and adds a hardware readout

- Capture: 03-ui.xml, 04-ui.xml, 06-ui.xml (reference headlines and
  bodies), compared with `OnboardingActivity.showStep1`.
- Reference: Step headlines are short phrases, not questions:
  "Allow file access", "Power-ups", "You're all set". Each is
  followed by exactly one short body paragraph ("Optional. Without
  it, ...", "All optional. You can turn any of these on later in
  Settings.", "Here is what's ready to go."). Fit and capability
  detail lives on the cards, never in a header readout.
- Ours: Step 1 headline is a full question, "What model would you
  like to use?", followed by two body blocks: "You can change this
  later, but pick the one that best suits your needs." and a device
  readout line, "This phone: <model>, N GB memory. The picks below
  are sized for it." The fit information then appears a second time
  on every TierCard ("Fits this phone well", "Tight on this phone,
  may run slow", "Too big for this phone", from `TierCard.fitLabel`,
  next to the size, e.g. "Lightweight" / "For quick responses and
  simple tasks." / "Fastest typing on this phone").
- Fix: Shorten the step 1 headline to the reference pattern (short
  phrase, e.g. "Pick your model") and cut the header to one body
  line. The device readout line is ours-only and true, so this is a
  wording drift, not a falsehood: either drop it (the cards already
  carry the fit verdict per model) or keep it knowingly as a
  deliberate difference. Do not duplicate the fit verdict in both
  the header and every card.

## Entry 12: Model download uses a modal confirm and numeric progress; the reference acts inline

- Capture: 04-ui.xml and 05-ui.xml (reference install actions are
  inline row buttons; no dialog and no numeric progress appear in
  any first-run capture).
- Reference: Acting on a capability never opens a modal. The row's
  own button ("Install") starts the work, and completion is shown
  by the row changing state in place (Entry 8).
- Ours: Tapping a TierCard opens an AlertDialog titled "Download
  model?" with message "This will download the model to your
  device. It is <size> in size." and buttons "Continue with
  download" and "Cancel". During the download the card shows a
  numeric percent and the page status line reads "Downloading: X
  of Y MB. You can turn the screen off, it keeps going." (and on
  failure "Download stopped: <detail> Tap the model again to
  resume.", card percent replaced by "Stopped").
- Fix: Recorded difference, mostly keep ours: a multi-GB download
  earns a size warning before it starts, and a percent is more
  honest progress for a download than a state word. The drift to
  fix is only the shape: if the model pick is ever restyled as
  checklist cards per Entry 7, the confirm and the percent should
  move onto the card itself (tap card, confirm inline, percent on
  the card) instead of a modal plus a page-level status line. Do
  not remove the size disclosure.

## Entry 13: Our step 2 (privacy) has no reference counterpart and currently doubles as the finale

- Capture: none. Captures 01 through 06 contain no privacy or
  data-handling step.
- Reference: The first run goes welcome, permissions, power-ups,
  summary. Nothing in it explains data handling.
- Ours: Step 2 of 2 is "Data Handling & Privacy": intro "With
  AlphaAide, your chats and the model itself stay on this phone.",
  then three `PrivacyRow` icon rows: "Chats stay on this phone",
  "The model runs on this phone", and "Diagnostics are your call",
  each with a two-to-three-line body. Because it is the last step,
  this page also carries the flow's finish button (Entry 9).
- Fix: No copy action in either direction: the reference has no
  privacy step to copy, and our privacy content is true of this app
  and should not be deleted to match. The fix is structural only:
  once the closing summary (Entry 9) exists, the privacy page stops
  being the finale, and the step count and dots (Entry 4) should
  count it as the middle step it is.

## Entry 14: First chat home: reference lands in the chat; ours lands on a launcher

- Capture: 07-home.png, 07-ui.xml.
- Reference: Finishing setup lands directly on the chat screen.
  Top bar, left to right: "Open navigation" (hamburger), the model
  chip "free" with content-desc "Switch model", a "Thinking level"
  chip showing "On", then "Workspace files", "Open GitHub", and
  "More options". Under it a workspace switcher, "App workspace"
  with a chevron. The composer is already at the bottom of this
  first screen (Entry 18). There is no separate home or launcher
  screen in the flow.
- Ours: `HomeActivity` is a launcher, not a chat. Header: app icon,
  "AlphaAide", and a sliders button that opens Settings. Then a
  Code|Chat segmented switch, a big pill button "New chat" (or "New
  Code chat"), a search field (hint "Search chats and messages"), a
  Chats|Projects segmented list with an archive button, a Tools
  card, and Providers and Settings doors at the bottom. The actual
  chat is a different activity (`MainActivity`) reached by tapping
  "New chat" or a list row.
- Fix: This is the lane's headline structural drift. Matching the
  reference means the first screen after setup is the chat itself:
  model chip in the top bar, greeting in the middle, composer at
  the bottom. Whether to retire the launcher home is a product
  decision for David, but the fix lane should not paper over it:
  no wording change to `HomeActivity` closes this gap.

## Entry 15: No greeting or empty-state headline on our home

- Capture: 07-home.png, 07-ui.xml.
- Reference: The empty chat home centers the app mark in a
  scalloped badge, then the greeting headline "What do you want to
  build?" and the body line "Start with an idea or create a new
  project."
- Ours: Home has no greeting and no empty-state headline at all.
  The only empty-state text in the home flow is one small muted
  line inside the chat list (`HomeRows.chatList`): "No chats yet.
  Start one with New chat." (or "No chats match your search." when
  a search query is active).
- Fix: Give the first chat home a centered greeting block in the
  reference shape: mark, one headline, one body line. Wording must
  fit what AlphaAide actually does today (plain chat, on-device
  model); the reference headline promises building and projects,
  so adapt it rather than copying "What do you want to build?"
  verbatim until Code mode ships.

## Entry 16: Starter prompt cards: pattern is copyable, three of the four contents are not

- Capture: 07-home.png, 07-ui.xml.
- Reference: A 2x2 grid of tappable starter cards under the
  greeting, each with an icon badge and a full prompt as its label:
  "Create a Python hello world and run it", "Explore my workspace
  and summarize it", "Build a simple HTML landing page", "Set up a
  new project with a README".
- Ours: No starter cards anywhere. Home offers only the "New chat"
  and "New Code chat" buttons as ways to begin.
- Fix: Three of the four reference starters depend on a workspace,
  file tools, and code execution that AlphaAide does not ship yet:
  reference-only contents, do not copy, do not fake. The pattern
  (a small grid of tappable, ready-to-send prompts under the
  greeting) can be adopted with starters that match shipped
  ability, i.e. plain chat prompts that work with the on-device
  model today.

## Entry 17: Donation banner is reference-only

- Capture: 07-home.png, 07-ui.xml.
- Reference: Under the greeting, a dismissible banner: "We're short
  on funds to keep AndroidHarness development going. Your support
  helps us keep building.", an X with content-desc "Dismiss
  donation message", and two links, "Donate" and "Discord".
- Ours: No counterpart, and none wanted.
- Fix: No counterpart, reference-only element, do not copy. It is
  the reference project's own fundraising, not a home-screen
  pattern to replicate.

## Entry 18: Composer sits on the reference home; ours is one tap away

- Capture: 07-home.png, 07-ui.xml.
- Reference: The first chat home already carries the full composer
  at the bottom: a plus button (content-desc "Message actions"), a
  shield button (content-desc "Permission · Confirm risky
  actions"), the input with hint text "Message…", a mic button
  (content-desc "Voice & speech"), and a send button (content-desc
  "Send message"). A first-run user can type immediately.
- Ours: `HomeActivity` has no composer. Its only text field is the
  search bar (hint "Search chats and messages"). The composer
  exists only inside `MainActivity`, reached after tapping "New
  chat" or an existing chat row.
- Fix: Follows from Entry 14: if home becomes the chat, the
  composer with the "Message…" style hint belongs at the bottom of
  home. Until then, record the drift plainly: our first screen
  after setup cannot accept a message.

## Entry 19: Current model is a tappable chip in the reference top bar; ours is invisible on home

- Capture: 07-home.png, 07-ui.xml.
- Reference: The active model is named in the chat top bar as a
  chip, text "free" with a chevron and content-desc "Switch model",
  next to a thinking chip ("Thinking level", state "On"). Model
  identity and thinking state are visible at all times and one tap
  from changing.
- Ours: The home header shows only the app icon, "AlphaAide", and
  the Settings (sliders) button. The downloaded model is never
  named on home. The only model surface on home is the absence
  state: a "No model yet" note with a "Choose a model" button
  (`buildNoModelBox`), shown only when nothing is downloaded.
- Fix: Surface the active model on the chat home as a tappable chip
  in the top bar (tier title from the catalog, e.g. "Lightweight"),
  opening the existing pick-only onboarding flow
  (`EXTRA_PICK_ONLY`) the way the "Choose a model" button already
  does. A thinking-level chip has no counterpart in our engine
  settings yet; do not add the chip until the setting exists.

---

## Summary counts

- Total entries: 19.
- Reference-only, do not copy: Entries 3, 6, 8, 17 in full; the
  Shizuku and Linux rows inside Entry 7; three of the four starter
  cards inside Entry 16.
- Structural fixes (new or moved screens): Entries 2, 9, 14, 18.
- Pattern and wording fixes on existing screens: Entries 1, 4, 5,
  7, 10, 11, 13, 15, 19.
- Recorded difference, keep ours by design: Entry 12.
