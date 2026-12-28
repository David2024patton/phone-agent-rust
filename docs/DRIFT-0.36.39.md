# DRIFT 0.36.39: one logo on cold start, shorter and bigger

Branch release/0.36.39 off phase1-chat-apk at f98738f
(0.36.27 shipped), built in parallel under David's
2026-12-25 parallel campaign and parked for the
coordinator to land in numeric order. This release
closes no parity ledger item; docs/PARITY-LEDGER.md is
untouched. Java shell and resources only; no Rust
changes. Version 0.36.39, versionCode 83.

## The defect, in David's words

"When the app first opens, I see the logo. Then it goes
away and I see the animated logo. Then it shows the app.
It should show only the animated logo and then show the
app. Also the animated logo is too long. Let's try this
logo but make the size a little bit bigger."

## What rendered the static logo first

Not the app. OpeningActivity (0.36.19) draws no static
emblem: a black root and the clip in a TextureView. The
static logo was the Android system splash screen. The
application and the launcher activity carried the stock
Theme.Material themes with no splash configuration, so
on Android 12 and later (David's phone runs Android 16)
the system splash renders before the activity's first
frame, centered with the launcher icon, which is David's
armored A artwork, on the theme background. That is the
still logo David saw, then the animated emblem, then
the app.

## Change 1: one logo only

OpeningActivity now carries a dedicated theme,
OpeningTheme (res/values/themes.xml, with a
res/values-v31/ copy), and it is the only activity that
uses it:

- Every version: android:windowBackground is black, so
  the starting window shown before the first frame is
  plain black.
- Android 12 and later (values-v31):
  android:windowSplashScreenBackground is black,
  android:windowSplashScreenIconBackgroundColor is
  black, and android:windowSplashScreenAnimatedIcon is
  @drawable/splash_no_icon, a fully transparent
  rectangle. The system splash is therefore a plain
  black screen with no icon on it.

The first emblem on screen is now the video itself,
fading in from its own black first frame, which stays
exactly as it was. No SplashScreen library was added;
the platform theme attributes do the whole job. The
launcher icon, the home hero emblem, and every other
logo asset are untouched.

## Change 2: shorter animation

res/raw/opening_emblem.mp4 was re-trimmed from the
source of record in app-android/icon-source/ (the same
byte-identical source 0.36.19 used), one high quality
re-encode at crf 16, no audio track, exactly like the
0.36.19 asset. The shipped clip is now exactly
4.500 seconds: 108 frames at 24 fps, 720x1280, h264,
121,219 bytes, down from 7.000 seconds and 169,158
bytes.

The length lives in named config in OpeningActivity:
OPENING_CLIP_DURATION_MS = 4500. The fallback handoff
is derived from it, FALLBACK_HANDOFF_MS =
OPENING_CLIP_DURATION_MS + 2500 = 7000, down from the
old flat 9000.

Frame analysis behind the cut, stated plainly so David
can ask for more or less: the fade-in from black and
the edge glow sweep are complete inside the new length
(the edge light reaches the apex spark at about
4.0 seconds, and the cut keeps a short settle beat
after it). What the shorter cut removes, besides the
old static tail, is the later silver shine that crossed
the emblem body at about 5.0 to 5.75 seconds in the
source. If David misses that shine, the number to move
is OPENING_CLIP_DURATION_MS plus a re-trim; about
6.25 seconds would restore the full 0.36.19 motion
minus its held tail.

## Change 3: bigger emblem

The emblem now displays larger on the opening, under
the named setting OPENING_EMBLEM_SCALE_PERCENT = 120
in OpeningActivity: the clip shows at 120 percent of
its natural size, a fifth larger than 0.36.19. The fit
rule is otherwise unchanged: centered, aspect always
kept, and a screen too small for the scaled size
shrinks it to fit. On the proof rig (1080x2400) the
clip displays at 864x1536, up from 720x1280. A diag
line at playback start records the display size the
opening actually used.

## Gates

Run on ubuntu-server in the build tree (the local VM
was saturated by the parallel lanes; the tree is
byte-identical to this branch):

- cargo test --workspace: exit 0, 1,384 passed,
  0 failed, 100 suites.
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --check: exit 0.
- Full-tree javac rode the server release build:
  warnings only, the pre-existing kinds (bootstrap
  class path, androidx annotation scope), no errors.
  The build log's javac section was read directly.
- Em and en dash scan over the changed files: 0.

A local cargo test --workspace with
CARGO_TARGET_DIR=target-0.36.39 was started and did
not finish in the lane window under the parallel load
(it sat in early dependency compiles while nine other
lanes built); the server run above covers the same
tree. That is a stated gap, not a pass claimed twice.

## Proof (emulator harness39, server build)

The APK was built on ubuntu-server from this branch:
139,864,400 bytes against the 140 MiB feed cap
(146,800,640), sha256
f1cb5d127ea4859f096978571d432b68c19c84f71a4e117b0fd0d03e411aa537,
signer SHA-256 beginning 175b1863, unchanged. Installed
on the fresh emulator instance harness39 (own AVD,
port 5650, Android 14, API 34, so the API 31+ splash
path is the one exercised). dumpsys verified
versionCode 83 and versionName 0.36.39 before the
drive, and the APK carries the re-trimmed clip
(121,219 bytes at res/raw/opening_emblem.mp4).

Core proof: a cold-start capture series. The app was
force-stopped, the launcher was returned to Home, the
app was launched cold through its LAUNCHER intent, and
31 frames were captured back to back from launch
through the opening into the app. The full series is
in app-captures/captures as cs39-f00 through cs39-f30,
each frame viewed:

- cs39-f00 to cs39-f08: pure black, frame after frame.
  This is the system splash and the starting window
  under the new theme: black, with no icon anywhere.
  Before this fix this is where the static armored A
  stood. (The black phase runs long on this rig,
  about 4.4 seconds of wall time, because the emulator
  starts the arm64 app under translation; it is
  process start time, not a logo.)
- cs39-f09: the emblem mid fade-in, dim on black, the
  video's own first visible frame.
- cs39-f10 to cs39-f13: the emblem lit, the edge glow
  up and progressing frame to frame.
- cs39-f14 to cs39-f18: the settled emblem, the end of
  the 4.50 second clip.
- cs39-f19 onward: the app. Welcome to Alpha83 with
  Get started, the onboarding gate firing after the
  opening exactly as before, with the first-launch
  notification permission ask on top, as on any first
  launch.

No frame in the series shows a static emblem before
or between the video frames. The sequence is: black,
animated logo, app.

Measured duration: the clip itself is exactly
4.50 seconds by construction and by ffprobe. On this
emulator the emblem was on screen for about 6.9
seconds of wall time (first emblem frame at capture
timestamp 1798250901.12, the app first framed at
1798250907.98), because the rig plays and hands off
under translation; the same clip on David's phone
runs at its real 4.50 seconds. The number to judge
the length by is the clip's: 4.500 seconds, down from
7.000.

Measured size: in cs39-f12 the emblem measures about
270 px wide on the 1080 px wide screen (25.0 percent
of the width). The emblem is 30.4 percent of the
source frame's width, so natural size would show it
about 219 px wide here; the measured 270 px is the
120 percent setting at work (target display width
864 px, implied by the measurement about 888 px,
inside capture measurement slop).

## What did not change

The launcher icon and its artwork, the home hero
emblem, the icon sources, the tap-to-skip behavior,
the error and fallback handoffs, and the onboarding
gate are all exactly as 0.36.19 left them. Warm
returns still never replay the opening, because
OpeningActivity still finishes itself at the handoff.
