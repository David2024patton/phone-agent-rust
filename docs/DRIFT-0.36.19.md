# DRIFT 0.36.19: the opening logo

Branch release/0.36.19 off phase1-chat-apk at 52fb078
(the 0.36.16 records commit), built in parallel under
David's 2026-12-23 parallel-branches order and merged
last, in numeric order, after 0.36.17 and 0.36.18.
Java shell and resources only; no Rust changes. David
supplied the animation himself on 2026-12-23 with the
order "Make this the app opening logo."

## The artwork and the trim

The source of record sits byte-identical in
app-android/icon-source/ under its supplied name
(5b0ffa03...mp4, 362,789 bytes, sha256 5b0ffa03...),
beside the existing icon sources. David's standing law
held: the art is his, nothing redrawn or restyled.

Frame inspection of the source (720x1280, 24 fps,
10.03 s): the first frame is fully black, the emblem
fades up over about the first 2 seconds, the edge
light sweeps through about 5 s, a shine crosses and
peaks around 5.0 to 5.75 s, and the per-frame change
falls to the compression noise floor at about 6.25 s.
The emblem is settled from there to the end of the
file. The shipped clip therefore runs 0 to 7.00 s:
the whole animation through its settle at about
6.25 s, plus a 0.75 s held beat on the settled emblem,
cutting 3.03 s of static tail.

The shipped asset is res/raw/opening_emblem.mp4,
169,158 bytes, exactly 7.000 s, 168 frames, h264. It
was re-encoded once at high quality (crf 16) for a
frame-exact cut; its settled frame matches the
source's settled frame at a mean absolute difference
of 0.022 of 255, visually identical. The source's
audio track was measured digital silence (peak
-81 dB) and is dropped: the opening is silent, and
the shipped file has no audio track.

## The handoff design

OpeningActivity is the launcher root now; the
MAIN/LAUNCHER intent filter moved from HomeActivity
to it, and nothing else in the manifest changed.
HomeActivity's exported stayed "true", the smaller
seam change, noted here rather than silently tightened.

OpeningActivity shows a black full-screen root with
the clip centered at its natural size (the player's
own reported video size, shrunk only if a smaller
screen cannot fit it, aspect always kept). Playback
finishing hands off: it starts HomeActivity and
finishes itself, so it leaves the stack and a warm
return to the app never replays it. HomeActivity then
runs exactly the flow it ran before, onboarding gate
included: the opening runs before that flow, never
instead of it.

The user cannot be trapped. A tap on the root or the
clip skips to the handoff at once. A decode or
playback error hands off at once and leaves a diag
line. A named fallback, FALLBACK_HANDOFF_MS = 9000,
posted before anything is built, hands off even if
playback stalls with no error. The setup itself sits
in a guard that hands off on any failure. The activity
depends on nothing from Core beyond a guarded diag
call, the CaptureConsentActivity pattern, so a core
failure cannot trap the opening either. No settings
switch was added: the opening is a built-in, per
David's no-bloat rule. The launcher icon and the home
hero are untouched.

## Why TextureView and not VideoView

The first build used the platform VideoView. On the
test emulator it played the clip to completion with
the right timing (OpeningActivity on top for the
clip's length, then HomeActivity), but the picture
captured pure black in every frame, in both screencap
and a 10 s screenrecord, at 1 s, 5 s, and 6.8 s, all
byte-identical black frames. The clip itself was
proven good on the same rig: the stock Photos player
rendered it with the emblem plainly visible. A throw
away variant using MediaPlayer into a TextureView
showed the emblem mid-glow and settled on the first
drive. The reading: VideoView's separate surface layer
does not reach this emulator's captured frame (the rig
runs the arm64 app under translation; the same rig has
an emulator-only media gap on record from 0.36.10).
Shipping the surface that could not be seen would have
meant shipping an unverified face, so the opening
renders in the window instead: platform MediaPlayer
plus TextureView, still no added libraries of any
kind. On real hardware VideoView would very likely
have shown the picture; the shipped path is the one
proven on the rig, and it is also the one a screenshot
can check.

The proof drive then caught a real crash in the first
TextureView cut: setBackgroundColor on a TextureView
throws UnsupportedOperationException, and the first
build died in onCreate back to the launcher. The view
carries no background now (the black root and the
clip's own black ground are the backdrop), and the
guarded setup above came from the same catch. Fixed
and re-proven in the same cycle; the fix is the
second commit on the branch (d568612).

## Proof (emulator, branch build, versionCode 63
verified by dumpsys before the drives)

Captures in app-captures/captures, each viewed:

- 428: cold start, about 1.6 s in: emblem dark,
  mid fade-up on black.
- 429: about 5 s in: the edge light up, emblem lit.
- 430: about 6.9 s in: the settled emblem.
- 431: after the clip: the home screen, hero and all,
  unchanged.
- 432: tap at about 2 s: home screen, with
  HomeActivity the top activity 1.5 s after the tap.
- 433: leave with Home and return: home directly,
  no opening replay; the top activity stayed
  HomeActivity.
- 434: after pm clear, the opening plays on the
  fresh install (emblem lit at about 5 s).
- 435: after that opening, Welcome to Alpha83 is
  offered with Get started, the onboarding gate
  firing after the opening exactly as before (the
  first-launch notification permission ask sits on
  top of it, as it does on any first launch).

## Sizes

The proof APK and the shipped APK both measure
134,322,226 bytes against the 140 MiB feed cap
(146,800,640), of which the shipped clip is 169,158
bytes stored uncompressed in the APK. The six native
libraries are the feed 0.36.16 build's own (this
branch changes no Rust; its Rust tree is identical to
the base), and the readelf sweep over them is clean:
NEEDED entries are siblings and Android system
libraries only. The signer is the standing key,
SHA-256 beginning 175b1863.

## Landing proof (finisher, combined tree)

The branch was rebased onto phase1-chat-apk at
e9e871b (0.36.18 shipped) by the finisher; conflicts
only in VERSION (63 / 0.36.19) and CHANGELOG (the
0.36.19 entry on top, every lane's entries kept).
Gates re-run on the combined tree: cargo test
--workspace 1,323 passed, 0 failed; clippy exit 0;
fmt clean; secret and dash scans over the diff
clean. The combined-tree APK, built on ubuntu-server
with a private target dir, measures 134,420,530
bytes (the 0.36.18 evaluator crate rides in the core
now, hence the growth over the branch build), signer
SHA-256 175b1863 unchanged, readelf sweep clean on
all six libraries, full-tree javac rode the build.

Proof re-run on the combined build, installed over a
fresh uninstall, dumpsys verified versionCode 63 /
0.36.19 before any capture. Captures in
app-captures/captures, each viewed:

- 481: fresh install, about 1.6 s in: emblem mid
  fade-up on black.
- 482: about 5 s in: emblem lit, shine crossing.
- 483: about 6.9 s in: the settled emblem.
- 484 and 485: after the clip, Welcome to Alpha83
  offered with Get started (the first-launch
  notification permission ask on top in 484), the
  onboarding gate firing after the opening.
- 486: set-up cold start, about 5 s in: the shine
  peak at the emblem's apex, edge fully lit.
- 487: after that clip: the home screen, hero and
  all, unchanged.
- 488: tap at about 2 s: home screen 1.5 s after
  the tap, HomeActivity the top activity.
- 489: leave with Home and return: the same home
  frame byte for byte, no opening replay; the
  system brought the existing task to the front.

One correction to the pull request body, recorded
here: it describes playback on the platform
VideoView, but the shipped build renders with
MediaPlayer into a TextureView, for the reasons in
the TextureView section above.
