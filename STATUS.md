# STATUS

2026-12-21 (0.29.0): two fixes from David's first
real AlphaSi chat through his own server door. His
messages are blue now: ChatLog fills the user bubble
with UiTheme.COLOR_USER_BUBBLE (0xFF2563EB, the named
value that sat unused in the palette) and white
COLOR_ON_ACCENT text, and the find-in-chat restore
path matches. ChatLog is the single renderer for
both the Chat and Code surfaces, so one change covers
both. The standing identity core in pa-config now
ends with the no em dash rule ("Never use em dashes
or double hyphens; use commas, periods, or colons
instead."), one sentence, prompt rule only, no output
filter. The core went from 356 to 435 chars (89 to
109 tokens by the house estimate); the assembled
identity the assembly charges (core plus armor line)
went from 170 to 190 tokens, still well under the
400 local identity cap, and a session test pins the
190 with no identity refusal. Because an installed
app saves its full settings set to settings.json, the
config loader upgrades a stored identity core that
still equals the pre-0.29.0 default to the new text;
a core the user edited is left alone. Emulator proof
in app-captures 171 (a stored two exchange thread
rendered by this build, blue bubbles sampled at
#2563EB). Details in docs/DRIFT-0.29.0.md.

2026-12-21 (0.28.0): the hero is the emblem alone.
David corrected the hero twice this morning: the logo
was not supposed to have stuff around it move, the
icon itself should be animated, and then, with his
original artwork beside a hero shot, "just a logo not
the circle thing around it." The segmented ring, the
armor plates ring, and the seam scan are removed from
HeroEmblemView entirely; the emblem is drawn unclipped
on the screen background, exactly as the artwork
carries it. The emblem itself animates in stepped
mechanical increments: an occasional small pulse at
idle (2,400 ms cadence), quicker pulses while working
(700 ms), the voice level driving its scale and a
slight upward shift in quantized detents with a peak
pulse at 0.85, and a brief compression on tap. The
hero_motion_enabled switch, system reduced motion,
and the setLevel / feedVoiceLevel contract are
unchanged. Emulator proof: capture 168 (the shipped
build's workspace home, emblem alone), 169 and 170
(frames from the proof video), and hero-motion-
0.28.0.mp4; the voice sweep and working stretch were
driven through a temporary proof activity that was
removed before the release build, disclosed in
docs/DRIFT-0.28.0.md. Details there.

2026-12-21 (0.27.0): the QuickMenu's static GitHub row
is now live connection rows built by ForgeConnections:
one row per signed-in forge with its real logo and the
stored account label, or a single Sign in row when
nothing is signed in. Labels were already captured at
sign-in and on health checks into each forge's own
preferences; this release adds the reader, not new
plumbing. No per-chat repo attachment exists anywhere
in the app, so the second line carries the forge name
and no repo line was invented. Emulator proof in
app-captures 166 (signed out) and 167 (seeded fake
GitHub state, disclosed in DRIFT-0.27.0.md, seed
removed after). Details in docs/DRIFT-0.27.0.md.

2026-12-21 (0.26.0): two fixes from David's phone
screenshots that morning. The six forge rows in the
sign-in list (and the Settings Integrations rows, the
QuickMenu GitHub row, and the chat header GitHub
button) carry the real brand logos as vector glyphs;
sources in docs/forge-logos.md. The QuickMenu's
unscrollable overflow is fixed at the shared SheetUi
primitive: floating cards and sheets are height
capped and their plain content scrolls inside the
cap, while sheets that own a ScrollView keep theirs
and take the cap only. Emulator proof in app-captures
160 to 165, including a shortened 1080x1700 display
where the menu visibly scrolls to its last row.
Details in docs/DRIFT-0.26.0.md.

2026-12-21 (Phase 13 part two gate, set before the builder):
the on-device transcription road (Phase 13 part two, gated on
David's feed-host decision) will be judged on David's TCL with
the on-device model part two chooses, against this fixed
phrase set, at a ceiling of 10 percent word error rate (the
named setting voice_wer_ceiling_percent in 01-config). The
set is eight dictation-style lines, recorded verbatim:

1. "Open my GitHub and check the phone agent repo for new
   issues."
2. "Remind me to call Skyler about the Meta leads tomorrow
   morning."
3. "What is on my screen right now?"
4. "Draft a text to Liz saying I am running fifteen minutes
   late."
5. "Search the web for the weather in Mount Washington
   Kentucky."
6. "Remember that I take my coffee black and I hate seafood."
7. "Set an alarm for six thirty tomorrow morning."
8. "Read me the last message I got from Chris."

2026-12-15 (Rust rebuild): 0.7.0 built and published. Everything
that is ours is Rust now: pa-config, pa-model-store, pa-downloader,
pa-inference (hand-rolled FFI on the pinned llama.cpp 4530d1c; the
llama_cpp crate was evaluated and rejected, it cannot load the
qwen35 architecture), pa-diagnostics, pa-telemetry, and the new
app-core cdylib (libphoneagent.so) whose JNI exports replace
bridge.cpp. Java is a thin shell: UI and platform calls only.
Gates at publish: 69 workspace tests green, clippy and fmt clean,
readelf sweep of the shipped APK clean (every .so needs only
sibling or Android system libs; no libomp, no libstdc++), all 17
JNI exports present in the shipped library, chooser JSON seam
verified on both sides. Host smoke through the Rust session loads
the real SOMPOA model and streams a reply with intact emoji
(the think filter is byte-based; per-piece decoding provably
corrupts characters split across tokens). On-device proof awaits
David installing 0.7.0; the app on his phone should offer the
update on its next check.

2026-12-15 (build law): David restated hard modularity for this
build (every feature its own module, tiny single-purpose files,
defined interfaces only; violations are defects fixed before the
milestone closes, now a gate in docs/RULES.md) and noted a harness
planning guide is being drafted in parallel. When the guide lands
in this repo it governs the harness build-out order. The parity
rebuild continues on the current plan meanwhile.

2026-12-15 (scope update): David confirmed the end goal is the
full phone harness (ENDGOAL.md, PLAN.md section 10): multi-provider
by design (local GGUF, Anthropic, OpenAI-style, free shelf), his
router as module 18-provider-router, GitHub the first connector
after the parity rebuild. The Rust parity rebuild still lands
first.

2026-12-15: Phase 0 scaffold. The Craft Anything deep study of
ClosePaw and PocketPal is done, the rebuild plan is written
(PLAN.md), and the hardware and model fit reference is checked and
filed under docs/. First target device: TCL NXTPAPER 70 Pro.

2026-12-15 (later): Phase 1 quick build shipped. app-android holds
a working chat APK (Java shell, JNI bridge to llama.cpp, in-app
model download, diagnostics). APK delivered to David in chat; host
smoke proof green against the real model file. On-device TCL proof
pending David's install. Work lives on branch phase1-chat-apk.
