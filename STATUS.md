# STATUS

2026-12-21 (0.34.0): David's new logo (his words
"The new logo", artwork 10464_12_fvb4.jpg: the
armored emblem with a big silver 83 set into the
center plate). The launcher icon was re-cut from
the new artwork by the 0.20.0 silhouette method at
the outgoing icons' measured placement fractions,
so the on-screen size is unchanged; the generator
is saved at app-android/icon-gen/
generate_icon_from_art.py. The 83 is legible in
the 108 px mdpi foreground and every larger asset,
and NOT in the 48 px mdpi legacy fallback (the
digits blur into one blob there; no current phone
draws that file). The hero vector twin gains two
pieces, digit_8 and digit_3 (21 to 23 pieces),
drawn over the center plates from contours
measured off the artwork's silver mask (marching
squares, Douglas-Peucker, mapped through the
silhouette box; digits span emblem x 354 to 645,
y 522 to 705, gap 20.5, centroids (421.5, 613.1)
and (586.0, 613.2)); they ride the center at
plate_center's spread weight (0.3) and voice rate
(0.45), no flare, silver graded over their own
span. Every motion contract is unchanged. Gates:
992 workspace tests, clippy and fmt clean, readelf
sweep clean (six libraries), signer 175b1863, APK
104,597,398 bytes. Emulator proof, captures 196
to 199: the drawer icon labeled Alpha83 with the
83 legible, the workspace hero with the 83 twin,
the side-by-side at rest (rest verified by pixel
measurement), and the voice-hold frame with the
digits riding the center. The temporary proof
activity was removed before the release build and
the shipped dex carries no trace of it. Detail in
docs/DRIFT-0.34.0.md. David's phone is the closing
proof.

2026-12-21 (0.33.0): one fix, proven on David's
phone that evening (app 0.32.0): every Code-mode
first message against his AlphaSi server door died
at context assembly. The door's window is unknown
to the app (AlphaSi is not in the models.dev
catalog), so the shell assumed 8,192, while the
cloud brain-class reserves (conversation 16,000 +
answer 8,192 = 24,192) were charged whole: floor
469 + 24,192 = 24,661 over the 8,192 window, and
shedding cannot touch the floor. The reserves are
window-aware now: each clamps in the assembly to a
named fraction of the effective window
(reserve_conversation_window_fraction 0.25,
reserve_answer_window_fraction 0.125), never below
its named minimum (256 and 128), and shrinks
further toward those minimums when the floor still
does not fit. David's case now charges 2,048 +
1,024 and the run starts; at a huge window the
class row still charges whole. Supporting changes:
context_min_window_tokens = 1024 names the smallest
supported window, both refusal shapes now tell the
user to pick a model with a bigger context window,
the assembly report carries the charged reserves,
and the unknown-window assumption moved from a
Java constant to the pa-config setting
assumed_window_unknown_tokens (8192, unchanged)
read through the agent config JSON. Gates: 992
workspace tests, clippy and fmt clean, readelf
sweep clean (six libraries), signer 175b1863, APK
104,585,110 bytes. Emulator proof, captures 192
to 195: the shipped 0.32.0 reinstalled against a
local stub door with an uncatalogued model
reproduces the refusal word for word (floor parts
474 on the emulator, reserves 24,192, window
8,192, zero model calls), and this build runs the
identical Code-mode card drive to a finished run
(Work summary 1/1, the stub's answer in the
thread, one model call). Detail in
docs/DRIFT-0.33.0.md. David's phone is the closing
proof: a Code-mode card tap against AlphaSi.

2026-12-21 (0.32.0): three fixes from David's
phone session (his phone still on 0.28.0). One,
the update installer failure: the root cause is
provenance, not the size check. His 0.31.0
download resumed a leftover update.apk.part from
an interrupted earlier update (0.29.0's head)
and appended 0.31.0's tail; the mixed file's
length matched the feed exactly, so the exact
size gate passed and Android refused the corrupt
file at install with
INSTALL_PARSE_FAILED_UNEXPECTED_EXCEPTION.
Fixes: the part file is version-bound
(update-{versionCode}-{expectedBytes}.apk.part)
and stale parts are deleted with a diagnostics
line before each update download; the engine
refuses an update whose expected size is
unknown; an oversized part is discarded and
restarted; the engine logs expecting, resuming,
complete, and stopped lines with byte counts;
and Updater verifies the finished file (exact
length, then PackageManager parse as this app's
own package) before the install prompt, deletes
a refused file, and shows plain words instead of
the raw installer error. The same parse guard
sits at the top of install(). Two, suggestion
cards send: the card text and the home composer's
first message now ride MainActivity.EXTRA_RUN_TEXT
and go through the real send path
(ChatRunner.send, or the agent run on a Code
thread) when the model is ready; the unread
EXTRA_DRAFT_TEXT handoff is deleted, and the
composer path no longer pre-saves an unsent
message. Three, the hero emblem is bigger: new
named setting hero_emblem_size_dp (default 192,
double the old hard-coded 96), read by the shell
through Core.nativeMultimodalConfigJson key
heroEmblemSizeDp; the twin and its motion
contracts are untouched. Gates: 987 workspace
tests, clippy and fmt clean, readelf sweep clean
(six libraries), signer 175b1863, APK
104,581,014 bytes. Emulator proof, captures
184 to 187: the home with the bigger emblem; a
card tap landing in chat with the card text as
the blue user bubble and a full reply under it;
and a local proof feed serving a right-size but
corrupt file, which downloaded, failed the parse
check, and was refused with the plain-words
status and the diag line "update file refused:
the file does not parse as an app package", the
updates folder left empty. Detail in
docs/DRIFT-0.32.0.md. David's phone is the
closing proof for all three, and note his phone
still runs the OLD updater: its first install of
0.32.0 rides the old code path, so if that
install fails the same way, the fallback is
handing him the APK directly.

2026-12-21 (0.31.0): brand-only rename, AlphaAide
to Alpha83, David's coinage (Alpha plus his birth
year). Inventory method: grep for AlphaAide and
ALPHAAIDE across the repo, every hit sorted into
changed, plumbing left alone, and fence items
listed in docs/DRIFT-0.31.0.md. Changed is the
user-visible brand only: launcher label, speaker
label, settings and About, guide, sign-in and
connector screens, notifications, and the standing
identity core. The identity core change is the name
only: the core went from 435 to 433 chars, the token
estimate is unchanged at 109, and the assembled
identity is 189 of the 400 cap (was 190; the two
fewer chars cross one rounding step of the assembly
estimate, recorded in docs/DRIFT-0.31.0.md). The store
upgrade chain is extended so installs holding
either earlier default core receive the Alpha83
core, while user-edited cores are untouched.
Plumbing left alone on purpose: package name,
signing key, update feed address, saved sign-ins
and keys, and the alphaaide://oauth scheme.

2026-12-21 (0.30.0): the vector twin hero, at
David's order ("Build the vector twin"). The hero
no longer draws his flat logo picture; it renders
EmblemTwin, a 21 piece named vector redraw of the
emblem (backing, base plate, ten armor plates
including the center hexagon and the lower center
plate split at the artwork's middle seam, six muted
steel inlays, three rim bands), living in
app-android/src/net/itak/phoneagent/EmblemTwin.java.
HeroEmblemView draws the pieces inside the exact box
the flat picture occupied (fractions measured off
the launcher foreground PNG's alpha box), keeps
every 0.28.0 contract (hero_motion_enabled, reduced
motion, setLevel and feedVoiceLevel, tap compress),
and adds per-piece motion: each piece shifts
radially from the emblem center by its own spread
weight times the pulse depth, rides the voice
detents at its own voice rate, and the flare pieces
(the two edge runs, the bottom chevrons) take a
brief white overlay as the level climbs. Geometry
was measured off the source JPG with a pixel
analysis (silhouette row profile, teal and blue
extents, silver density grid); the first eyeballed
drawing failed the side-by-side and was redrawn
from the numbers. Final measured match on capture
177: original 547x502, aspect 1.090; twin 537x494,
aspect 1.087. The rim's outer edge follows the
backing silhouette, so no backing border shows
outside it. Proof: captures 172 (real workspace
home), 178 (side-by-side), 179 (working frame from
the recording), 180 (voice sweep), and
hero-motion-0.30.0.mp4 (16 seconds; phases differ
in 20 to 24 percent of sampled emblem pixels, pieces
separating by different amounts). The temporary
TwinProofActivity proof surface was removed before
the release build. The launcher icon and all other
artwork uses are untouched. Flat fills cannot carry
the render's beveled shading; stated in
docs/DRIFT-0.30.0.md.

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
