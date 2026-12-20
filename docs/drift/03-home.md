# Drift 03: Home and Drawer (AlphaAide v0.10.1)

Lane: HOME AND DRAWER. Analysis only, no code was changed for this file.

Sources read this cycle:

- Reference captures in `harness-captures/captures/`: `07-home.png`, `08-nav-drawer.png`, `09-home-chat-mode.png`, `10-tools-card.png`, `36-dark-home-drawer.png`, and the XML dumps `07-ui.xml`, `08-ui.xml`, `09-ui.xml`, `10-ui.xml` (no XML dump exists for 36; its facts come from the PNG only).
- Our code, read directly: `app-android/src/net/itak/phoneagent/HomeActivity.java` and `app-android/src/net/itak/phoneagent/HomeRows.java`, plus `UiTheme.java` for the colors and sizes those two files actually use. Branch `phase1-chat-apk`, HEAD is the 0.10.0 skeleton commit.
- Repo rules in `docs/RULES.md` were read first.

Method notes:

- Our app is dark only, so colors are judged against `36-dark-home-drawer.png`. Structure, text, and ordering are judged against all five captures.
- Sizes quoted from the XML are converted from pixels at about 2.625 px per dp (1080 px wide captures; the reference primary button is 147 px tall and our matching height is 56 dp, which pins the scale).
- The product name difference is NOT counted as drift: the reference says "AndroidHarness", we say "AlphaAide" on purpose. Everything else about the header is fair game.
- Bottom door labels, icons, and order (Providers left, Settings right) match the reference, and the main vertical order in our home (mode toggle, primary button, search, list area, Tools, doors) matches the drawer order. The entries below are the differences on top of that shared skeleton.

---

## Entry 1: There is no drawer at all; the drawer content is our whole home screen

- Capture: `08-nav-drawer.png`, `09-home-chat-mode.png`, `10-tools-card.png`, `36-dark-home-drawer.png`; XML node `Project and chat sidebar` bounds `[0,128][945,2400]`, and `Close navigation menu` bounds `[945,0][1080,2400]` in `08-ui.xml`, `09-ui.xml`, `10-ui.xml`.
- Reference: The Code/Chat toggle, New chat button, search, chat list, Tools card, and Providers/Settings doors all live inside a left sidebar about 945 px wide (about 360 dp, about 87 percent of the screen). It slides over the home screen in `07-home.png`. The strip to its right is a tappable scrim that closes it. The sidebar has rounded top-right and bottom-right corners (visible in 09, 10, 36).
- We ship: `HomeActivity.java` builds one full-screen vertical `LinearLayout` (`buildUi`, root padded 16 dp on all sides) and calls `setContentView(root)`. A search of `app-android/src` finds no drawer, sidebar, or navigation view class anywhere. What the reference keeps in a drawer, we promote to the only home surface, full width, no scrim, no slide, no underlying screen.
- Fix: Build a real drawer container about 360 dp wide over the home surface, with a scrim and a close affordance, and move the current home column into it. HomeActivity becomes the surface behind it (see Entry 2).

## Entry 2: The underlying home screen from 07-home is missing from the home lane

- Capture: `07-home.png`, `07-ui.xml`.
- Reference: Behind the drawer, home is a chat workspace screen: top bar with hamburger (`Open navigation`), a `free` model picker with dropdown chevron, a thinking pill with brain icon and text `On`, then folder (`Workspace files`), GitHub (`Open GitHub`), and overflow (`More options`) icons. Below that a centered workspace selector `App workspace` with dropdown chevron, a large scalloped AH badge, headline `What do you want to build?`, subtitle `Start with an idea or create a new project.`, a dismissible donation banner (`We're short on funds to keep AndroidHarness development going. Your support helps us keep building.` with `Donate` and `Discord`), a 2 by 2 grid of suggestion cards (`Create a Python hello world and run it`, `Explore my workspace and summarize it`, `Build a simple HTML landing page`, `Set up a new project with a README`), and a bottom composer pill with placeholder `Message...`, plus button, permission shield (`Permission - Confirm risky actions`), microphone, and a round send button.
- We ship: None of those elements exist in `HomeActivity.java` or `HomeRows.java`. Our home has no hamburger button to open a drawer, no model or thinking pills, no workspace selector, no headline, no suggestion cards, and no composer. (The donation banner and Discord link are AndroidHarness product content and may be intentionally dropped for AlphaAide; the structural pieces, workspace selector, headline, suggestions, and composer, have no counterpart at all.)
- Fix: Build the 07 home surface as the activity content (workspace selector, headline, suggestion grid, composer, top bar) and open the Entry 1 drawer from its hamburger button.

## Entry 3: Header right side: we ship a Settings shortcut, the reference ships a collapse control

- Capture: `08-nav-drawer.png`, `36-dark-home-drawer.png`; XML node `Collapse sidebar` bounds `[837,189][887,239]` in `08-ui.xml`, `09-ui.xml`, `10-ui.xml`.
- Reference: Header row is the app icon (a rounded square, black with white AH in light mode, light with black AH in 36 dark), the app name, and at the far right one icon only: a collapse-sidebar glyph (stacked lines with a left chevron). Its tap area is the header block `[799,151][925,277]`. No other button sits in the header.
- We ship: `HomeActivity.buildHeader` uses the launcher app icon at 36 dp and the name `AlphaAide`, then adds a circular pill button (`UiTheme.pill` on `COLOR_SURFACE`, `ICON_BTN` 44 dp) holding `ic_sliders`, which opens `SettingsActivity`. Settings is therefore reachable twice (header and bottom door), and there is no collapse or close control anywhere.
- Fix: Replace the header sliders button with the collapse-sidebar icon and wire it to close the drawer. Settings stays only on the bottom door.

## Entry 4: Two extra conditional rows sit between the header and the mode toggle

- Capture: all drawer captures (08, 09, 10, 36).
- Reference: Directly under the header comes the Code/Chat toggle. Nothing intervenes in any capture.
- We ship: `HomeActivity.buildUi` inserts an `Install update` primary button (hidden until an update is ready, then visible with text `Install update <version>`) and a no-model box (`No model yet` label plus a `Choose a model` secondary button, `buildNoModelBox`) between the header and `modeSeg`. When either is visible it pushes the toggle, primary button, and search down and breaks the reference spacing stack.
- Fix: Move the update prompt and the no-model call to action off the drawer column (update is already also handled by the launch pop-up in the same file; the no-model state belongs on the 07 home surface or in onboarding), so the drawer stack starts with the toggle.

## Entry 5: Mode toggle (Code/Chat): selected fill color and label size are wrong

- Capture: `36-dark-home-drawer.png` for color; `08-ui.xml` / `09-ui.xml` for structure (Code text bounds `[246,353][338,400]`, Chat text bounds `[676,353][757,400]`).
- Reference: A full-width pill track in dark grey. The selected half is an inset pill filled with a muted slate blue-grey (about #404A5E in 36), the unselected half shows muted text on the track. Icons are `<>` for Code and an outline speech bubble for Chat, and the labels are full body size (the label glyphs are about 47 px tall, roughly 17 to 18 sp). In light captures the selected fill is a pale periwinkle with dark text.
- We ship: `HomeRows.segContainer` plus `segHalf` fill the selected half with `UiTheme.COLOR_USER_BUBBLE` (#2563EB, a saturated bright blue), with white icon and text. Labels are set at `UiTheme.TEXT_SMALL` (13 sp), noticeably smaller than the reference. The same builder and the same two defects are reused for the Chats/Projects toggle (Entry 9).
- Fix: Give segmented controls their own selected color in UiTheme (muted slate to match 36, not the user-bubble blue) and raise the seg label size to body size. Keep the pill track and inset pill shape, which already match.

## Entry 6: Primary button: wrong icon, and the fill is brighter than the reference dark fill

- Capture: `08-nav-drawer.png` (`New Code chat`), `09-home-chat-mode.png` (`New chat`), `36-dark-home-drawer.png`; container bounds `[37,477][908,624]` in `08-ui.xml` (about 56 dp tall, full width, fully rounded pill).
- Reference: Label is `New Code chat` in Code mode and `New chat` in Chat mode, centered, preceded by a list-with-pencil (compose) icon. In 36 dark the fill is a deep navy blue (about #2A4A7F), lighter than the background but well short of bright blue; text and icon are near-white.
- We ship: `HomeActivity.buildPrimary` gets the labels and the 56 dp pill height right, but the icon is `R.drawable.ic_plan` (a plan/list icon, not the compose pencil icon) and the fill is `COLOR_USER_BUBBLE` #2563EB, brighter and more saturated than the reference navy. Label is `TEXT_BODY` bold in `COLOR_ON_ACCENT`, which is close.
- Fix: Swap `ic_plan` for a list-plus-pencil compose icon and add a dedicated primary-button color in UiTheme matched to the 36 navy.

## Entry 7: Search bar: we ship a bordered rounded box; the reference is a borderless full pill, live in both modes

- Capture: `08-ui.xml`, `09-ui.xml`, `10-ui.xml`: the search node is an `EditText`, bounds `[37,651][908,782]` (about 50 dp tall), content description `Search chats and messages`, inner text node with the exact text `Search chats and messages`.
- Reference: A full pill (fully rounded ends), solid grey fill, no visible border or stroke, magnifier icon inside left, placeholder text `Search chats and messages`. The identical bar appears in Code mode (08, 10) and Chat mode (09), under the primary button in both.
- We ship: The hint text matches exactly (`searchBox.setHint("Search chats and messages")` in `HomeActivity.buildSearch`), but the shape does not: `UiTheme.roundedEdge` with `RADIUS_INPUT` (24 dp) plus a 1 dp `COLOR_EDGE` stroke draws a bordered rounded rectangle, not a borderless pill. Behavior also differs: the `TextWatcher` only calls `rebuildBody()` when `mode == MODE_CHAT && listTab == 0`, so typing in Code mode or on the Projects tab changes nothing on screen, while the reference keeps the same working search in Code mode.
- Fix: Make the search bar a borderless pill (`UiTheme.pill` on the surface color, no stroke) and run the filter rebuild in Code mode as well as Chat mode.

## Entry 8: Code mode body: we ship a placeholder card and a phase note; the reference ships the toggle and the chat list

- Capture: `08-nav-drawer.png`, `10-tools-card.png`, `36-dark-home-drawer.png`.
- Reference: In Code mode the area under search still shows the Chats/Projects toggle row and then the conversation list area (empty text in 08 and 10, grouped recent chats in 36). Code mode is a list mode, not a placeholder page.
- We ship: `HomeActivity.rebuildBody` branches on Code mode first and shows only `projectsCard()` plus one muted line, `Code chats arrive with the agent loop (Phase 5).` There is no Chats/Projects toggle, no archive icon, and no chat list in Code mode, and tapping the primary button in Code mode opens a `SlotActivity` placeholder (`Code chats`, `Phase 5`) instead of a chat.
- Fix: Give Code mode the same toggle-plus-list body as the reference (Chats/Projects toggle, archive affordance, list), and drop the phase note line from the drawer.

## Entry 9: Chat mode: we keep the Chats/Projects toggle; the reference replaces that whole row with an Archived chip

- Capture: `09-home-chat-mode.png`; XML node `Archived chats` bounds `[37,809][344,935]`, label `Archived` bounds `[153,846][302,899]`.
- Reference: In Chat mode there is no Chats/Projects toggle at all. In its place, left-aligned, sits one pill chip about 307 by 126 px (about 117 by 48 dp) with the archive-box icon and the label `Archived`, filled with the same selected-pill tint as the toggles. The conversation area follows directly under it.
- We ship: `rebuildBody` in Chat mode always builds the Chats/Projects segmented row plus a separate archive button (Entry 10). There is no `Archived` labeled chip in either mode. Our Projects tab, reached from that toggle, has no reference counterpart in Chat mode at all.
- Fix: In Chat mode, remove the Chats/Projects toggle row and render the single labeled `Archived` pill chip in its place.

## Entry 10: Archive affordance in Code mode: bare icon for the reference, filled round button and a placeholder for us

- Capture: `08-nav-drawer.png`, `10-tools-card.png`, `36-dark-home-drawer.png`; XML node `Show archived chats` bounds `[837,842][887,892]`, inside a tap area `[799,804][925,930]`, in `08-ui.xml` and `10-ui.xml`.
- Reference: Beside the Chats/Projects toggle sits a plain archive-box icon (box with a down arrow), no circle, no fill, no label. It is a real route to archived chats (and in Chat mode it becomes the Entry 9 chip).
- We ship: `HomeActivity.rebuildBody` builds a 44 dp circular pill filled with `COLOR_SURFACE` holding `ic_archive`, and its click opens a `SlotActivity` placeholder titled `Archived chats` / `Phase 4` whose text tells the user to long-press a chat to delete it instead. Shape, fill, and function all differ.
- Fix: Render the archive icon bare (no pill background) next to the toggle in Code mode, and point it at a real archived-chats view instead of the Phase 4 slot page.

## Entry 11: Empty list text: wrong words, wrong alignment

- Capture: `08-nav-drawer.png`, `09-home-chat-mode.png`, `10-tools-card.png`; XML text `Your conversations will appear here.` bounds `[53,1004][592,1043]` in `08-ui.xml`, `09-ui.xml`, `10-ui.xml`.
- Reference: One line of plain body text, left-aligned at the drawer margin, no card, no button: `Your conversations will appear here.`
- We ship: `HomeRows.chatList` renders a centered (`Gravity.CENTER`) small muted line reading `No chats yet. Start one with New chat.` when the query is empty, or `No chats match your search.` when filtering. Different words, different alignment, different size and weight.
- Fix: Use the reference sentence, left-aligned, body size, in the list area for the empty state. Keep a separate no-results line for an active search if needed, but the default empty state must match.

## Entry 12: Missing section header: "Recent Code chats"

- Capture: `36-dark-home-drawer.png`.
- Reference: When Code chats exist, the list starts with a bold section header, `Recent Code chats`, above the workspace group. It is part of the list structure, not a card.
- We ship: No section header exists anywhere in `HomeActivity.java` or `HomeRows.java`. Our list (Chat mode only) goes straight from the toggle row to chat cards.
- Fix: Add the `Recent Code chats` header at the top of the Code mode list (and the matching grouping under it, Entry 13).

## Entry 13: Missing workspace group row, count badge, and tree line

- Capture: `36-dark-home-drawer.png`.
- Reference: Under the Entry 12 header, chats are grouped by workspace: a group row with a small down chevron, a purple scalloped tile holding a phone icon, the workspace name `App workspace`, and a count badge at the far right, a dark pill containing `1`. A thin vertical tree line runs down the left edge from the group row into its chat rows.
- We ship: `HomeRows.chatList` is a flat list of every thread from `ChatStore.list`, ungrouped. No workspace row, no chevron, no count badge, no tree line, and no workspace name anywhere on the home screen.
- Fix: Group the Code chat list by workspace with a collapsible group row (chevron, workspace tile and name, count badge) and the left tree line into the child rows.

## Entry 14: Chat row shape, state, time format, and missing overflow menu

- Capture: `36-dark-home-drawer.png`.
- Reference: The chat row is a full-width pill (fully rounded ends) filled with the selected slate color, because it is the open chat. Inside: the title `Create a Python hello world and run it` in bold on one line, and under it a relative time, `5m ago`, in smaller muted text. At the right edge sits a horizontal `...` overflow menu. There is no preview-text line; the second line is the time.
- We ship: `HomeRows.chatRow` builds a `UiTheme.rowCard` (rounded rectangle, radius 16 dp, `COLOR_SURFACE`), with the title on line one and the last-message preview text (`t.lastText`) on line two, and an absolute clock label on the right of the first line formatted `h:mm a` for today or `MMM d` otherwise (`timeLabel`). No selected-state fill, no pill shape, no overflow button (row actions are tap to open and long-press to delete, with a delete confirm dialog), and the time format never produces a relative label like `5m ago`.
- Fix: Restyle chat rows as full pills with a selected fill for the open chat, put a relative time (`5m ago` style) under the title instead of the preview text, drop the right-side absolute time, and add the `...` overflow affordance per row.

## Entry 15: Tools card, collapsed subtitle text is wrong

- Capture: `08-nav-drawer.png`; XML in `08-ui.xml`: title `Tools`, subtitle `1 workspace - Primary: App workspace` (rendered with a middle dot: `1 workspace · Primary: App workspace`), subtitle bounds `[168,2101][699,2137]`, card container bounds `[32,2027][913,2164]`.
- Reference: Collapsed Tools card subtitle reports workspace state: `1 workspace · Primary: App workspace`.
- We ship: `HomeRows.toolsCard` hard-codes the body text `No workspace yet. Tools arrive with Phase 6.` Wrong on both halves: it denies the workspace the reference shows, and it carries a phase note the reference never shows.
- Fix: Bind the subtitle to real workspace state in the reference format, `1 workspace · Primary: App workspace` (with the actual primary workspace name from settings, per the nothing-hard-coded rule in `docs/RULES.md`).

## Entry 16: Tools card subtitle is dynamic in the reference; ours is one static string

- Capture: `36-dark-home-drawer.png`.
- Reference: In 36, with a code chat open and changes pending, the same collapsed Tools card reads `Tools` / `1 files changed` (the reference's own wording, singular count with plural noun). The subtitle tracks what changed in the workspace, not a fixed workspace summary.
- We ship: The subtitle is the single compile-time string from Entry 15 in every state. There is no files-changed state anywhere in `HomeRows` or `HomeActivity`.
- Fix: Drive the Tools subtitle from state: workspace summary when idle, `<n> files changed` when the current workspace has pending changes.

## Entry 17: Tools card icon tile: wrong shape and wrong color

- Capture: `08-nav-drawer.png`, `10-tools-card.png`, `36-dark-home-drawer.png`.
- Reference: The Tools icon sits in a scalloped, wavy-edged blob tile in a muted periwinkle blue (light blue in light mode, deep blue in 36 dark), and the four-squares grid glyph on it is dark (light mode) or light (dark mode) against that muted tile. The card itself is a large rounded rectangle (about 52 dp tall header row) in the drawer surface grey.
- We ship: `HomeRows.iconTile` builds a rounded square, radius 10 dp, 40 dp tile (`ICON_TILE`), filled solid with `COLOR_TILE_BG` (#2563EB, the same bright blue as the primary button), with a white glyph at 22 dp. Same builder is used for the Projects card. Saturated solid blue square versus muted scalloped blob.
- Fix: Add a scalloped tile background in a muted blue to UiTheme for card leading tiles, with the glyph tinted to contrast it, and use it for Tools (and any card that shares the reference tile treatment).

## Entry 18: Tools card does not expand; tapping it leaves the drawer for a placeholder page

- Capture: `10-tools-card.png` versus `08-nav-drawer.png`.
- Reference: The Tools card expands in place inside the drawer. Collapsed (08) the chevron points down; expanded (10) the chevron points up, the header row stays at the top of the same card, and the tool rows appear inside the card under it (Entries 19 to 21). The doors stay pinned below the card in both states.
- We ship: `HomeRows.toolsCard` passes `chevron = true` to `titledCard`, which always draws `ic_chev_down`; it never flips. The click handler in `HomeActivity.buildUi` opens `SlotActivity` with title `Tools`, phase `Phase 6`, and an explanatory paragraph. There is no expanded state, no in-place expansion, and no tool rows.
- Fix: Make the Tools card a two-state expandable card in the drawer: chevron down when collapsed, chevron up when expanded, rows rendered inside the card, no navigation away.

## Entry 19: Expanded Tools, first row missing: Terminal and Build & test

- Capture: `10-tools-card.png`; XML in `10-ui.xml`: `Terminal` bounds `[190,1720][330,1767]`, container `[53,1670][464,1817]`; `Build & test` bounds `[617,1720][804,1767]`, container `[480,1670][892,1817]`.
- Reference: The first expanded row is a pair of half-width pill buttons side by side inside the card. Left: a terminal icon (`>_ ` in a screen) inside a white scalloped tile, label `Terminal`. Right: a wrench icon inside a white scalloped tile, label `Build & test`. Both pills are a light grey fill, about 56 dp tall.
- We ship: Neither row exists. `HomeRows` has no Terminal or Build & test builder, and the expanded state itself does not exist (Entry 18).
- Fix: Add the half-width pair as the first expanded row, with those exact labels, icons, and tiles.

## Entry 20: Expanded Tools, second row missing: Scheduled tasks

- Capture: `10-tools-card.png`; XML in `10-ui.xml`: `Scheduled tasks` bounds `[190,1883][459,1930]`, container `[53,1833][892,1980]`.
- Reference: A full-width pill button under the Terminal pair, with a clock icon inside a white scalloped tile and the label `Scheduled tasks`.
- We ship: No Scheduled tasks row exists anywhere in `HomeRows.java` or `HomeActivity.java`.
- Fix: Add the full-width Scheduled tasks pill as the second expanded row, exact label and clock-in-tile treatment.

## Entry 21: Expanded Tools, third row missing: Workspaces for this chat

- Capture: `10-tools-card.png`; XML in `10-ui.xml`: `Workspaces for this chat` bounds `[190,2028][599,2075]`, subtitle `1 workspace · Primary: App workspace` bounds `[190,2075][721,2111]`, container `[53,1996][892,2143]`.
- Reference: The last expanded row is a full-width pill, taller than the others because it carries two lines: a folder icon inside a white scalloped tile, the bold title `Workspaces for this chat`, and under it the same workspace summary line as the collapsed card subtitle, `1 workspace · Primary: App workspace`.
- We ship: No Workspaces row exists. The closest thing is the separate Projects placeholder card (Entry 22), which has different text, a different shape, and lives in the list area, not inside Tools.
- Fix: Add the Workspaces for this chat row, with its subtitle bound to the same workspace state as Entry 15, as the last expanded Tools row.

## Entry 22: Extra Projects card in the list area has no reference counterpart

- Capture: all drawer captures (08, 09, 10, 36). In every one, `Projects` appears only as a toggle half; no standalone Projects card appears in the drawer in any state.
- Reference: There is no Projects card. Workspaces surface inside the Tools card (Entry 21) and as list group headers (Entry 13).
- We ship: `HomeRows.projectsCard` builds a titled card, `Projects` / `Group chats around a folder of work.`, with the Entry 17 blue tile and no chevron. It is shown as the entire Code mode body (Entry 8) and as the entire Projects tab body in Chat mode, and tapping it opens a `SlotActivity` placeholder (`Projects`, `Phase 5`). Extra card, extra subtitle text, extra placeholder route.
- Fix: Remove the standalone Projects card from the drawer. Projects content belongs behind the Projects toggle half as a list, and workspace detail belongs in the Tools card.

## Entry 23: Bottom doors: labels and order match; height and grouping are slightly off

- Capture: `08-ui.xml`, `09-ui.xml`, `10-ui.xml`: Providers container `[32,2185][462,2311]`, Settings container `[483,2185][913,2311]` (each about 48 dp tall, pill shaped, gap about 8 dp between them).
- Reference: Two equal half-width pills pinned at the drawer bottom, directly under the Tools card, about 48 dp tall. Icons: a nodes/share glyph for `Providers`, a gear for `Settings`.
- We ship: `HomeRows.door` matches the labels, icons (`ic_nodes`, `ic_gear`), order, and pill shape, but the height is `DOOR_H` 52 dp against the reference 48 dp, and the doors are built by `HomeActivity.buildDoors` as a plain row in the activity column rather than as the pinned bottom group of a drawer (a consequence of Entry 1).
- Fix: Set the door height to 48 dp and keep the pair pinned under the Tools card inside the drawer container.

---

## Count

23 drift entries: 1 structural (no drawer), 1 missing home surface, 2 header/extra-row entries, 3 toggle/primary/search entries, 5 list-area entries (Code body, Chat archive row, archive icon, empty text, section header), 2 grouping/row entries, 6 Tools entries (subtitle x2, tile, expansion, three expanded rows counted as Entries 19, 20, 21), 1 extra Projects card, 1 doors entry. Entries 19 to 21 are the three expanded Tools rows from `10-tools-card.png`.
