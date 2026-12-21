# DRIFT 0.28.0: the hero is just the logo, and the logo moves

Two corrections from David on the morning of 2026-12-21
drove this release.

The first, at 09:30 EST: "The logo wasn't supposed to
have stuff around it move. The icon itself should be
animated." The hero shipped in 0.20.0 animated the
surround: a 24-segment ring stepping around the emblem,
six armor plates shifting, a seam scan travelling. The
emblem artwork itself sat still in the middle. That was
backwards.

The second, at 09:41 EST, superseded the first build's
shape: David sent his original logo artwork beside a
shot of the workspace hero and said, "It needs to be
just a logo not the circle thing around it." So the
surround does not go still, it goes out. The ring was
our addition; his logo never had it.

## What the hero is now

HeroEmblemView draws one thing: the emblem bitmap,
unclipped, at the slot, on the screen background. The
segmented ring, the armor plates, and the seam scan
are removed from the code entirely, paints, geometry,
colors and all. Nothing is drawn around the logo.

The emblem itself animates, and the motion stays
mechanical, in stepped discrete increments with no
smooth easing. A pulse is a short staircase of held
detents (six steps of 75 ms): the emblem's size is
picked outright from the step index on each frame,
never interpolated.

- IDLE: mostly still. Every 2,400 ms (the cadence the
  ring stepped on) one small pulse runs, out to 3
  percent over rest size and back.
- WORKING (the GenerationState feed, chat turns and
  agent runs): pulses run every 700 ms at 4.5 percent,
  and entering WORKING fires one at once.
- VOICE: the level input wired in 0.25.0 (setLevel /
  feedVoiceLevel, fed by the microphone while
  dictating and by speech word ranges while a reply is
  spoken) now drives the emblem itself. The level is
  quantized into six detents; each detent adds 0.75
  percent of scale and lifts the emblem by 0.4 percent
  of its size, so the emblem grows and rises in steps
  as the voice gets louder, like it is talking. An
  upward crossing of 0.85 fires one bigger pulse (6
  percent), replacing the old plate lock pulse; it
  rearms below 0.50.
- TAP: the emblem compresses briefly (5 percent in,
  same staircase back out). The old tap response moved
  the plates; it moves the emblem now.

The contract is unchanged: the hero_motion_enabled
named switch (default on) stills all of it, the system
reduced-motion signal stills it, the frame loop runs
only while the view is attached and shown, and the
level API keeps its shape for the 0.25.0 voice states.
Motion values are named constants in the view, the
same pattern the ring's values used; the one hero
setting in the settings store remains
hero_motion_enabled. (A research pass proposed moving
eleven motion values into the Rust settings store; the
release kept the established Java-constant pattern of
the view it replaces instead. Recorded here so the
choice is visible.)

## Proof, and how the voice leg was driven

All proof is on the ubuntu-server emulator (AVD
harness), captures in app-captures/captures/:

- 168-hero-idle.png: the shipped release build's
  workspace home. The emblem sits alone above the
  headline; no ring, no circle, nothing around it.
  Viewed by the coordinator.
- hero-motion-0.28.0.mp4 (about 30 s): idle, a working
  stretch, and a voice level sweep, recorded against a
  temporary proof build. Frame measurements over the
  recording: the emblem rests at a constant size
  through idle apart from its pulses, pulses at the
  working cadence during the working stretch, and
  steps through its detents during the sweep, with
  one peak pulse at each of the sweep's three loud
  peaks and a matching upward shift. The app's own
  diagnostics, read back from the telemetry pulses,
  logged "hero emblem: state WORKING", three "hero
  emblem: voice peak emblem pulse" lines, and "hero
  emblem: tap answer (emblem compress)" for a tap on
  the home hero.
- 169-hero-working.png and 170-hero-voice-peak.png:
  frames from that video, the emblem at a working
  pulse and at a voice peak. Viewed by the
  coordinator.

What was driven and how, plainly: the shipped app has
no debug path to feedVoiceLevel or GenerationState,
and the emulator's microphone is dead (no host audio
on ubuntu-server, the standing 0.25.0 gap), so the
working stretch and the voice sweep were driven
through a temporary HeroProofActivity added for the
recording only: it showed one HeroEmblemView on the
app background, set GenerationState to WORKING for
five seconds, then fed an eighteen-step level sweep
through the same feedVoiceLevel entry the microphone
and the speech player call. The proof activity and
its manifest entry were removed before the release
build; the release APK contains no trace of it
(checked by grep over the sources and the manifest).
The first real dictated words moving the emblem on a
phone remain David's on-phone proof, the same standing
gap as 0.25.0.

## Gates

- 980 workspace tests pass, 0 failed. No Rust changed
  in this release.
- cargo clippy and cargo fmt clean (one pre-existing
  pa-inference manifest warning, unchanged).
- readelf sweep of every .so in the finished APK:
  six libraries (libggml-base, libggml-cpu, libggml,
  libllama, libmtmd, libphoneagent); NEEDED entries
  are sibling libraries or Android system libraries
  (libc, libm, libdl) only.
- Signer is the AlphaAide key, certificate SHA-256
  begins 175b1863.
- No-secret grep over the changed sources: clean.
- APK 104,568,726 bytes, the same byte count as
  0.26.0 and 0.27.0, 288,874 bytes under the feed
  limit.

## Honest gaps

- The tap compression is proven by the diagnostics
  line, not by a still: at 450 ms it is shorter than
  the emulator's screenshot latency.
- The voice sweep was scripted through the temporary
  proof activity, not produced by real speech; see
  the proof section above.
- One unrelated line in the emulator's diagnostics at
  this build's first start: the memory store reported
  it could not be read with its stored key. No memory
  code changed in this release and the store was
  exercised across many emulator installs and the
  0.27.0 seed; it is recorded here as observed, not
  diagnosed.
