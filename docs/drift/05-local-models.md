# Drift 05: Local models

Lane: LOCAL MODELS. Analysis only, no code changed.
App version under review: AlphaAide 0.10.1, branch `phase1-chat-apk`.

## Sources read this cycle

Reference (AndroidHarness captures, `~/workspace/phone-agent-rust/harness-captures/captures/`):

- `29-local-models.png` and `29-ui.xml`: the Local models screen, "My models" tab selected, no models downloaded yet.
- `30-local-models-explore.png` and `30-ui.xml`: the same screen, "Explore" tab selected, GGUF sub-tab, Curated source, "Suggested for your phone" list.

Ours (read from source, not from any prior report):

- `app-android/src/net/itak/phoneagent/OnboardingActivity.java`: step 1 of onboarding is the model chooser; with the `pick_only` extra it is also the whole "Local models" destination. `SettingsActivity.java` routes its "Local models" row ("Choose and manage models that run on your phone") to exactly this activity in pick-only mode. There is no other Local models screen in the app.
- `app-android/src/net/itak/phoneagent/ModelCatalog.java`: parses the chooser JSON from the Rust core; the only device fact it asks Android for is total RAM (`totalRamBytes`).
- `app-android/src/net/itak/phoneagent/TierCard.java`: renders one tier card.
- `app-android/src/net/itak/phoneagent/ModelEntry.java`: the fields Java receives: `id`, `title`, `blurb`, `speedLine`, `url`, `fileName`, `bytes`, `sizeText`, `fit`, `recommended`. No format field, no downloaded or current flag.
- `app-core/src/chooser.rs` and `core/02-model-store/src/catalog.rs` / `fit.rs`: the real catalog data and fit logic the fixes must keep.

Our real data, which every fix below keeps: three tiers in catalog order, Lightweight (Qwen3.5-0.8B GGUF, 532,517,120 bytes, sizeText "0.53 GB", blurb "For quick responses and simple tasks.", speedLine "Fastest typing on this phone"), Balanced (Qwen3.5-2B GGUF, 1,280,835,840 bytes, "1.28 GB", "For a balance of speed and accuracy.", "Slower, thinks a bit more"), Powerful (Qwen3.5-4B GGUF, 2,708,804,288 bytes, "2.71 GB", "Heavier model for the best accuracy.", "Slowest, best answers"). Fit verdicts are real, computed in Rust against total RAM: `comfort` / `tight` / `toobig`, rendered by `TierCard.fitLabel` as "Fits this phone well" / "Tight on this phone, may run slow" / "Too big for this phone". The `recommended` flag is speed-first (largest Comfort model at most `recommend_speed_fraction` of RAM, fallback smallest Comfort; on an 8 GB phone it lands on Lightweight).

Bounds below are the XML dump bounds, in the capture's 1080x2400 space.

## Entries

### 1. Screen identity: a titled sub-screen vs an onboarding step

- Capture: `29-ui.xml`, `30-ui.xml`.
- Reference: a back arrow (content-desc "Back", bounds [12,145][138,271]) and the title "Local models" ([158,181][414,234]) in a fixed header above everything. The screen is a place you navigate to and back from.
- We ship: no header at all. The chooser is step 1 of `OnboardingActivity`: a 2-dot `StepDots` indicator at the top, a gradient background, and the headline "What model would you like to use?". In pick-only mode (the Settings "Local models" row) the user still lands on an onboarding step, dots included, with no "Local models" title and no back arrow.
- Fix: give the pick-only entry a real Local models scaffold: back arrow plus "Local models" title header, no step dots. Keep the first-run onboarding flow as the onboarding flow; the standalone screen adopts the reference's header.

### 2. Top tab bar missing entirely: "My models" / "Explore" / "Performance"

- Capture: `29-ui.xml`, `30-ui.xml`.
- Reference: three tabs in a row at [42,331][1038,457]: "My models" ([118,367][299,420]), "Explore" ([478,367][603,420]), "Performance" ([764,367][981,420]), with an underline indicator under the selected tab. Capture 29 has "My models" selected; capture 30 has "Explore" selected. Everything below the "On this phone" banner changes with the tab.
- We ship: no tabs. One scrolling page holds the headline, the device line, and the three tier cards; downloaded-model management and the catalog are the same list.
- Fix: adopt the three-tab structure. Our three tiers live under "Explore" (see entry 16); downloaded models live under "My models" (entries 5, 6, 24). The "Performance" tab's content is not in either capture, so this report claims only the tab's presence and position; build it as a labeled slot, do not invent its content.

### 3. "On this phone" banner card missing; device facts demoted to a caption line

- Capture: `29-ui.xml`, `30-ui.xml`.
- Reference: directly under the tabs, a large tinted banner card ([42,499][1038,770]) with a chip icon in a dark rounded tile ([95,553][258,716]), the heading "On this phone" ([295,552][650,625]), the free-space line under it (entry 4), and a tune icon button on the right (content-desc "Local model options", [860,573][986,699]). The banner is identical on both tabs: it is the screen's persistent device summary.
- We ship: no banner. The device fact is one small muted text line under the onboarding subtitle: "This phone: " + `Build.MODEL` + ", " + total RAM + " GB memory." + " The picks below are sized for it." No icon tile, no options button, no card.
- Fix: build the banner card in the reference's shape (icon tile left, "On this phone" heading, metrics line, options button right) and pin it under the header on both content tabs. The options button's destination is not shown in the captures; wire it only to what we really have or leave it a labeled slot.

### 4. Banner metrics: free RAM and free storage vs our total RAM only

- Capture: `29-ui.xml`, `30-ui.xml`.
- Reference: the banner line reads "2.5 GB RAM free · 6.8 GB storage free" ([295,636][822,717]). Two live free-space facts, separated by a middle dot, one decimal place.
- We ship: total RAM only, and nothing about storage anywhere in the chooser. `ModelCatalog` asks Android for `MemoryInfo.totalMem` and nothing else; no free-RAM read, no free-storage read exists in the chooser path.
- Fix: read free RAM and free storage on the Android side and phrase the banner line the reference's way: "<x.x> GB RAM free · <x.x> GB storage free". Keep the total-RAM number where the fit logic needs it (it drives the Rust verdicts); the banner shows free space, the suggested subtitle (entry 15) shows total memory. Those are two different facts and the reference shows both, in different places.

### 5. "My models" empty state missing

- Capture: `29-ui.xml` (PNG `29-local-models.png`).
- Reference: on "My models" with nothing downloaded, a card headed "No models added yet" ([84,854][435,901]) with the body "Download a GGUF below or import your own model to get started." ([84,912][996,993]).
- We ship: no empty state and no concept of "my models" in the chooser. The three catalog cards are always the content, downloaded or not.
- Fix: add the "My models" tab with this empty state when no model file is on the phone, using the reference's heading and body pattern, with "GGUF" kept because every model we ship today is a GGUF.

### 6. In-card "Explore" button missing

- Capture: `29-ui.xml`.
- Reference: the empty-state card carries a filled pill button "Explore" ([84,1005][335,1131], text [147,1041][272,1094]) that takes the user to the catalog tab.
- We ship: no equivalent. The closest element is the bottom skip link, "Don't want to download a model? Use the app without one for now.", which leaves the flow instead of moving to a catalog.
- Fix: the empty state's button switches to the Explore tab. Drop the skip link from the standalone Local models screen (it belongs to first-run onboarding only).

### 7. "Storage" card missing

- Capture: `29-ui.xml`.
- Reference: a "Storage" card ([42,1209][1038,1470]): heading "Storage" ([84,1251][215,1298]), the line "0 MB used by local models · 6.8 GB free on this phone" ([84,1324][883,1363]), and "No local model files yet." ([84,1389][442,1428]).
- We ship: storage is never mentioned in the chooser; the user cannot see what local models cost or what is free.
- Fix: add the Storage card under "My models" with the same three-part shape, fed by real numbers: bytes used by downloaded model files in the app folder, free storage on the phone, and the no-files line when the count is zero.

### 8. "Experimental features" / "GGUF GPU preview" toggle row missing

- Capture: `29-ui.xml`.
- Reference: at the bottom of "My models", a checkable row ([42,1507][1038,1657]) with a flask icon, "Experimental features" ([184,1539][547,1586]), the sub-line "GGUF GPU preview" ([184,1586][473,1625]), and a switch on the right ([854,1519][991,1645]), off in the capture.
- We ship: no experimental-features row and no GPU preview switch anywhere in the chooser.
- Fix: add the row in the reference's position and phrasing as a settings-switched feature per repo rules (named switch, named opt-out). If GPU preview is not real in our engine build, the row ships as an honest labeled slot, never as a live-looking toggle that does nothing.

### 9. Format sub-tabs missing: "GGUF" / "Safetensors"

- Capture: `30-ui.xml`.
- Reference: under the banner on Explore, a second tab row ([42,812][1038,938]): "GGUF" ([240,848][342,901], selected, underlined) and "Safetensors" ([691,848][888,901]). The catalog below is filtered by format.
- We ship: no format tabs. All three of our models are GGUF, but nothing on screen says so.
- Fix: add the sub-tab row. "GGUF" is the live tab holding our three tiers. "Safetensors" gets a labeled slot (we have no Safetensors catalog or loader); do not present it as an empty-but-real catalog.

### 10. "From link" and "Import file" actions missing

- Capture: `30-ui.xml`.
- Reference: two outlined pill buttons side by side under the format tabs: "From link" with a link icon ([42,976][529,1102], text [242,1012][393,1065]) and "Import file" with a folder icon ([550,976][1038,1102], text [739,1012][912,1065]).
- We ship: neither. The only way in is tapping a catalog card; there is no import path and no paste-a-link path in the chooser. (Our catalog URLs are Hugging Face resolve URLs under the hood, but that is invisible to the user.)
- Fix: add both buttons in the reference's row. "Import file" maps to a real file pick that copies a GGUF into the model folder and validates it against the same completeness rule the catalog uses. "From link" ships only when a URL download path is really wired; otherwise it is a labeled slot.

### 11. Source chips missing: "Curated" / "Hugging Face"

- Capture: `30-ui.xml`.
- Reference: two checkable chips under the import row: "Curated" ([42,1138][263,1264], checked, filled) and "Hugging Face" with a search icon ([284,1138][641,1264], unchecked, outlined). The suggested list below belongs to the Curated source.
- We ship: no source concept on screen. Our list is curated by construction (three hand-picked tiers from the Rust catalog) but is never labeled that way, and there is no Hugging Face browse or search entry.
- Fix: add the chip row; our tier list sits under "Curated", which is the truthful label for it. The "Hugging Face" chip is a labeled slot until a real HF search exists behind it.

### 12. Card anatomy: horizontal icon row vs the reference's vertical model card

- Capture: `30-ui.xml`.
- Reference: a model card is a full-width vertical stack ([42,1435][1038,2063] for the first card): name, size-and-format line, overflow button top-right, description, badge, fit sentence, Download button. There is no icon or letter tile on the model card.
- We ship: `TierCard` is a horizontal row: a tier icon in a tile on the left, then a text column (title row, blurb, speed line, size-and-fit line). Different orientation, different element order, and an icon the reference does not have.
- Fix: rebuild the card as the reference's vertical stack and drop the tier icon tile from it. The drawn tier icons can live on the "On this phone" banner instead if a home is needed; the model card itself carries none.

### 13. Card title: tier name hides the real model name

- Capture: `30-ui.xml`.
- Reference: the card title is the model's real name: "Qwen 2.5 0.5B" ([89,1482][328,1529]), and the second card "SmolLM2 360M" ([89,2147][344,2194]). Family, version, and parameter count are the headline.
- We ship: the title is the tier word only: "Lightweight", "Balanced", "Powerful". The actual model (Qwen3.5-0.8B, Qwen3.5-2B, Qwen3.5-4B) appears nowhere on the card; it exists only inside the download URL and file name in the Rust catalog.
- Fix: title each card with the real model name in the reference's pattern (for example "Qwen 3.5 0.8B"), and carry the tier word where the reference carries the description, or as a secondary label. Add the model name to the chooser JSON (the Rust catalog knows the family; Java currently receives no name field separate from `title`).

### 14. Size line: "491 MB · GGUF" vs our "0.53 GB" with no format

- Capture: `30-ui.xml`.
- Reference: under the name, "491 MB · GGUF" ([89,1540][308,1579]) and "271 MB · GGUF" ([89,2205][304,2244]): size in MB when the file is under a gigabyte, a middle-dot separator, and the format as the second field.
- We ship: `sizeText` is always decimal GB with two places ("0.53 GB", "1.28 GB", "2.71 GB"), and the card line is `sizeText + "  -  " + fitLabel`, so the second field is the fit verdict, not the format. The word GGUF never appears.
- Fix: format the line the reference's way: MB under 1 GB, GB above, then " · GGUF". Move the fit verdict out of the size line into its own sentence slot (entry 19). This is a display-format change only; `bytes` stays the source of truth.

### 15. "Suggested for your phone": heading, device subtitle, and how the device is read

- Capture: `30-ui.xml` (PNG `30-local-models-explore.png`).
- Reference: the section heading "Suggested for your phone" ([42,1301][470,1348]) with a device subtitle directly under it: "AOSP ranchu · 4.1 GB memory · entry-level chip" ([42,1359][736,1398]). Three dot-separated facts: the device's build name, total memory to one decimal place, and a chip class in plain words ("entry-level chip"). The list that follows is presented as picked for that device.
- We ship: no "Suggested" heading at all. Our device sentence sits at the top of the onboarding page, reads "This phone: " + `Build.MODEL` + ", " + RAM rounded to a whole number (`%.0f`) + " GB memory." and adds " The picks below are sized for it." Three concrete differences: we name the marketing model (`Build.MODEL`) where the reference names the build device; we round 4.1 GB to "4 GB"; we have no chip-class fact at all, in the UI or in the data the chooser requests (only total RAM crosses into Rust).
- Fix: add the "Suggested for your phone" heading above the tier list on Explore, with the subtitle in the reference's three-fact pattern: device build name, total memory at one decimal, chip class. The chip class needs a real source (a named config mapping in core/01-config, per repo rules) or the third fact is omitted rather than guessed; do not hard-code a class per device model string in the view. Keep our sentence's honest core, that the picks are sized for this phone, as the meaning of the section; the heading now carries it.

### 16. Section placement: the suggested list is one source under Explore, not the whole screen

- Capture: `30-ui.xml`.
- Reference: "Suggested for your phone" appears only inside Explore, under the format tabs, the import row, and the Curated chip. It is one curated section of a larger catalog screen; the same screen offers import and a second source.
- We ship: the tier list is the entire chooser screen, in both first-run and pick-only mode. There is no surrounding catalog structure for it to be a section of.
- Fix: demote our list to the Suggested section of the Explore tab, keeping its order and data. First-run onboarding can keep presenting the same three cards as its step 1, but the standalone Local models screen presents them as this section.

### 17. Description line: capability caveats in plain sentences vs our generic blurb plus speed line

- Capture: `30-ui.xml`.
- Reference: one description line per card, two short sentences that say what the model is like and where it is weak: "Small download, basic chat. Limited coding ability." ([89,1634][839,1673]). There is no speed line anywhere on the reference card.
- We ship: two separate lines: the blurb ("For quick responses and simple tasks.") and a speed line of our own ("Fastest typing on this phone", "Slower, thinks a bit more", "Slowest, best answers"). Our blurb never names a weakness, and our extra line is about typing speed, a fact the reference card does not state.
- Fix: merge to the reference's one description slot, written in its pattern: what it is good for, then its limit, in plain sentences, using our real per-tier facts (our blurbs plus the honest caveat each tier carries). Keep the speed fact if it stays, but as part of that description text from the catalog data, not as a separate structural line the reference does not have.

### 18. Badge: "Best quality" under the description vs our "Recommended" pill in the title row

- Capture: `30-ui.xml`.
- Reference: the badge is a filled pill on its own line below the description ([89,1699][294,1757], text "Best quality" [110,1710][273,1746]). Only the suggested-best card in view carries one.
- We ship: `TierCard` puts a "Recommended" pill (`UiTheme.badge`) in the title row, to the right of the tier name, on the same line as the title and the download percent.
- Fix: move the badge to the reference's slot, a pill on its own line under the description. Keep our word "Recommended": our flag is a speed-first recommendation, not a quality ranking, so copying the reference's "Best quality" text onto it would state something our logic does not mean (see entry 20).

### 19. Fit phrasing: a full sentence only on the badged card vs a verdict label on every card

- Capture: `30-ui.xml`.
- Reference: under the badge, a full explanatory sentence: "The largest model your memory and chip should handle comfortably." ([89,1783][991,1864]). It explains why this card is badged, in terms of memory and chip. The second card in view (SmolLM2 360M) shows no fit text at all in the visible part of the capture.
- We ship: every card carries a short verdict appended to its size line: "Fits this phone well", "Tight on this phone, may run slow", or "Too big for this phone". The verdicts are real and stay; the placement and phrasing pattern differ, and no card explains the badge.
- Fix: give the badged card the reference's sentence slot under the badge, carrying our real reason (the largest model that still types fast and fits comfortably, per the Rust `recommended` rule), phrased as a sentence about memory and chip. Keep the per-card fit verdicts, since ours are real safety information the reference's visible cards do not show, but move them off the size line (entry 14) into their own line under the description.

### 20. Recommendation semantics: reference badges the largest comfortable model; ours badges the fastest comfortable one

- Capture: `30-ui.xml`.
- Reference: "Best quality" sits on Qwen 2.5 0.5B, and its sentence defines it: the largest model the phone should handle comfortably. Smaller models below it (SmolLM2 360M) carry no badge.
- We ship: the opposite instinct, deliberately. `fit.rs` `recommended()` is speed-first: on an 8 GB phone all three tiers are Comfort, yet the badge lands on Lightweight, because typing speed falls off long before memory runs out (David's 2026-12-20 finding that Balanced typed too slow on his 8 GB phone). Our badge can sit on the smallest card while a larger card also "Fits this phone well".
- Fix: keep our semantics and our data; this is a phrasing adoption, not a logic change. The drift to close is presentational: badge position (entry 18) and the explanatory sentence (entry 19) must describe our speed-first pick truthfully. Do not adopt the reference's "largest model" sentence or its "Best quality" label, because both would misdescribe the pick our code actually makes.

### 21. Download action: a filled "Download" button on the card vs tap-the-card plus a confirmation dialog

- Capture: `30-ui.xml`.
- Reference: each card ends with a filled pill button "Download" ([89,1891][382,2017], text [152,1927][319,1980]), bottom-left of the card. The call to action is visible without tapping anything first.
- We ship: no button on the card. The whole card is the tap target (and only when the tier fits), and tapping opens an `AlertDialog`: title "Download model?", message "This will download the model to your device. It is " + sizeText + " in size.", buttons "Continue with download" and "Cancel". The size is stated in the dialog, not as a card action.
- Fix: put a filled "Download" button at the bottom of each card in the reference's position, labeled with the action. Whether the confirmation dialog survives behind that button is a product call; the visible drift is that our card has no download affordance at all until tapped. If the dialog stays, its message should repeat the size in the reference's size format (entry 14).

### 22. Per-card overflow menu missing

- Capture: `30-ui.xml`.
- Reference: every model card has a three-dot overflow button at top-right: [865,1482][991,1608] with content-desc "Options for Qwen 2.5 0.5B", and [865,2147][991,2273] with content-desc "Options for SmolLM2 360M". The menu contents are not shown in the captures.
- We ship: no per-card menu. A card tap is the only interaction, plus dimming for too-big tiers.
- Fix: add the overflow button in the reference's position with the same content-desc pattern ("Options for <model name>"). Populate it only with actions we really have (download, and delete or set-current where those exist); do not invent menu items from the reference, whose menu is never opened in the captures.

### 23. Download progress and failure states live in different places

- Capture: neither capture shows an in-progress or failed download; this entry compares our states against the reference card shape only.
- Reference: no progress or failure text is visible in 29 or 30. The card's only state element shown is the "Download" button.
- We ship: progress is a percent in the card's title row (`TierCard.setPercent`, with `setDownloading` giving the card an accent outline), plus a status line under all the cards: "Downloading: X of Y MB. You can turn the screen off, it keeps going." Failure sets the percent slot to "Stopped" and the status line to "Download stopped: <detail> Tap the model again to resume." Other cards are disabled during a download.
- Fix: when the card gains its Download button (entry 21), move progress onto that button's slot (percent or a progress label where the button was) so state lives on the card element it belongs to, and keep the failure wording on the card itself rather than only in a page-level status line. Keep the resume-by-retapping behavior; it is real and matches the service's partial-file handling.

### 24. Downloaded and current state not shown on chooser cards

- Capture: `29-ui.xml` shows the state from the other side: downloaded models belong to "My models", which is empty in the capture, so the reference separates "what you have" from "what you can get" by tab.
- Reference: Explore cards offer "Download"; owned models live under "My models".
- We ship: the chooser cards are stateless about ownership. A tier whose file is already downloaded looks identical to one that is not, and tapping it re-opens the download dialog. (The chat model picker sheet, `ModelPickerSheet`, does know: its rows read "On this phone", "On this phone - Current", or "<size> - not downloaded". That knowledge never reaches the Local models chooser.)
- Fix: feed the same on-disk check the picker sheet already uses (`file exists and length == bytes`) into the Local models screen: downloaded tiers appear under "My models", and their Explore cards stop offering a fresh download as the primary action.

### 25. Too-big handling: we dim and disable; the reference's suggested list simply stays tappable

- Capture: `30-ui.xml`.
- Reference: both suggested cards in view are fully enabled, each with its overflow button and (on the first) a Download button. No dimmed or disabled card appears in either capture, and no "too big" wording appears anywhere.
- We ship: a `toobig` tier is rendered at 45 percent alpha and given no click listener (`TierCard.fits` gates the tap in `OnboardingActivity.showStep1`). The safety verdict is real and must stay.
- Fix: keep the TooBig verdict and keep the download blocked, but present it in the reference's card language: full-opacity card, the fit line stating plainly it is too big for this phone, and the Download button replaced by that explanation rather than a silently dead, faded card. A dimmed card with no stated reason reads as a rendering bug; our own diagnostics rule says every refusal says why.

### 26. List ordering: strictly smallest-first vs the badged pick leading a mixed catalog

- Capture: `30-ui.xml`.
- Reference: the suggested list leads with the badged model, Qwen 2.5 0.5B (491 MB), and follows with SmolLM2 360M (271 MB): not size order, since the smaller file is second. The list is a catalog that continues below the fold (the second card is cut off at the bottom of the capture, [42,2100][1038,2295]).
- We ship: catalog order is strictly smallest to largest (Lightweight, Balanced, Powerful) from `catalog()` in Rust, and the badge lands wherever the RAM rule puts it: first card on most phones, last card only on a 32 GB phone. Exactly three cards, always the whole list.
- Fix: keep our three real tiers and their catalog order (with only three entries, reordering by badge would shuffle the size ladder the fit verdicts depend on being readable). Adopt the reference's presentational point only: the badged card is visually distinguished by the badge and sentence (entries 18, 19), not by position. Note the difference in the section so a future catalog expansion revisits ordering deliberately instead of inheriting size order by accident.

### 27. Page chrome: bottom skip link and gradient onboarding page vs a plain tabbed screen

- Capture: `29-ui.xml`, `30-ui.xml`.
- Reference: below the tab content there is nothing: no bottom bar, no skip or escape link. Navigation is the header back arrow and the tabs.
- We ship: a bottom bar under the chooser holds the underlined, centered skip link "Don't want to download a model? Use the app without one for now.", and the page sits on the onboarding gradient background with step dots above it (entry 1).
- Fix: on the standalone Local models screen, remove the skip link and the step dots and use the plain screen background of the reference. First-run onboarding keeps its own escape path; that is an onboarding need, not a Local models need.

## What already matches

- Both present the catalog as a vertical scrolling stack of full-width cards, one model per card, with the model description in muted text under the name.
- Both put a single badge on exactly one recommended model rather than ranking all of them.
- Both ground the suggestion in a device read taken on the phone (theirs: free RAM, total memory, chip class; ours: total RAM driving real Rust fit verdicts).

## Not claimed

- The "Performance" tab's content, the overflow menus' items, the "Local model options" button's destination, the Safetensors tab's content, and the Hugging Face source's content are never shown in captures 29 and 30. This report records their presence, position, and labels only.
- The second suggested card (SmolLM2 360M) is cut off at the bottom of capture 30; anything below its size line is out of view in both the PNG and the XML and is not described here.
