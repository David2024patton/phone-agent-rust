# DRIFT 0.26.0: real forge logos, and the task menu scrolls

Two fixes, both ordered by David from his phone screenshots on
2026-12-21: the Sign in list's placeholder glyphs, and the
right-hand task menu (QuickMenu) whose lower rows sat below the
bottom of his screen with no way to scroll to them.

## Fix 1: real logos

The six forge rows shipped with stand-in glyphs: GitLab carried
the branch glyph, Forgejo a generic code sign, Bitbucket stacked
layers, Azure DevOps a globe, SourceHut the branch glyph again.
Each forge now carries its real brand mark as an Android vector
drawable in `app-android/res/drawable/` (`ic_logo_github`,
`ic_logo_gitlab`, `ic_logo_forgejo`, `ic_logo_bitbucket`,
`ic_logo_azuredevops`, `ic_logo_sourcehut`), drawn as a single
opaque path and tinted by the app theme at each use site, the
same chip style as every other icon in the app. Path geometry
comes from the Simple Icons set for five of the six; Azure
DevOps comes from devicons/devicon because Simple Icons carries
no Azure DevOps mark. Full source list in docs/forge-logos.md.

Applied everywhere a forge appears: the SignInListActivity rows,
the SettingsActivity Integrations rows for the same six forges,
the QuickMenu GitHub row, and the GitHub header button on both
chat surfaces (MainActivity, HomeSurface). The connector screens
themselves show no forge icon and needed none. The non-forge
rows that shared the old glyphs (Web search, Connected tools,
the Assistant and Data sections) keep them; only the forge rows
changed.

One defect caught by the emulator proof, fixed inside this
release: the Bitbucket vector rendered as an empty chip. The
verbatim Simple Icons path packs its arc flags (`0 00-...`),
which Android's vector path parser rejects silently, dropping
the whole path. The shipped file re-expresses the identical
geometry with separated arc flags and an evenOdd fill for the
bucket's inner opening. The other five paths parse as shipped.

## Fix 2: the menu scrolls, fixed at the sheet primitive

The defect lived in SheetUi, the shared sheet shapes, not in
QuickMenu itself: `floatingCard` built the dialog window at
WRAP_CONTENT height with no cap and set the caller's plain
LinearLayout as the content, so a tall menu simply extended
past the bottom of the screen and nothing could scroll.

SheetUi now caps every shape and scrolls plain content inside
the cap:

- New `CappedScrollView` caps its measured height at a named
  ceiling, so the cap holds even when content grows after the
  sheet opens.
- `scrollableContent` wraps caller content in that scroll view,
  unless the content already owns a ScrollView (as a root or a
  direct child), in which case it is returned untouched.
- `capWindowHeight` pins the dialog window to the cap as a
  backstop after layout; content that fits keeps WRAP_CONTENT
  and looks exactly as before.
- floatingCard (QuickMenu, PlusSheet, PermissionsSheet,
  ThinkingPopup): cap is the screen height minus the card's
  offset from its gravity edge minus a 16dp far-edge margin.
- bottomSheet: cap is 92 percent of the screen height, with the
  drag handle kept pinned above the scroll area.
- cardSheet: cap is 92 percent of the screen height minus its
  bottom margin.

Sibling audit, by caller: ModelPickerSheet, AddProviderSheet,
ContextSheet, and ProviderForm each own a direct ScrollView
(weighted or fixed height) and take the window cap only, since
an outer ScrollView would starve their inner one. ToolRecordSheet
already passed a ScrollView and now also gains the cap.
UpdatePrompt owns a ScrollView for its notes and takes the cap
only, so its action row stays pinned. ChatDetailsSheet,
ApprovalPrompt, GithubSignInSheet, GitlabSignInSheet, and the
SkillsActivity manifest sheet pass plain content and are now
wrapped; ApprovalPrompt was the real trap among them, since a
long tool prompt could push its Allow and Deny rows off screen.
PlusSheet and PermissionsSheet were trapped in principle and are
covered by the floatingCard fix. ThinkingPopup is short today
and is protected if it grows. PalsActivity is an Activity with
its own ScrollView and never passes through SheetUi.

## Proof (emulator, AVD harness, captures in app-captures)

- 160: workspace home; the header GitHub button carries the
  real Octocat mark.
- 161: the Sign in list with all six real logos rendering,
  Bitbucket included after its path fix.
- 162 and 163: the QuickMenu at full height; its content sits
  inside a ScrollView bounded to the screen (XML bounds
  [289,245][1055,2241] on the 1080x2400 display), last row
  fully visible.
- 164 and 165: the same menu on a temporarily shortened
  1080x1700 display (wm size, reset afterward). In 164 the
  capped card cuts off at Pals; in 165, after swiping up
  inside the menu, it has scrolled and the last row, Undo
  file changes, is fully visible inside the card. This is
  the scrolling behavior David's phone was missing.

## Gates

- Workspace tests: 980 passed, 0 failed (no Rust changed;
  the fixes are Java and resources).
- clippy clean, fmt clean.
- readelf sweep of the finished APK: six libraries, NEEDED
  entries only sibling or Android system libraries.
- Signer: the AlphaAide key, cert SHA-256 begins 175b1863.
- No-secret grep: no matches in the shipped dex; the only
  repo hits are the pre-existing fake_token fixtures in the
  GitLab connector's own tests, untouched by this release.
- APK 104,568,726 bytes against the 104,857,600 feed limit
  (288,874 bytes of headroom; growth over 0.25.0 is 4,570
  bytes).
