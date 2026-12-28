# DRIFT 0.35.0: the hero is David's actual artwork again

## The call

On 2026-12-21, after the 0.34.0 side-by-side showed
the vector twin's flat 83 next to his shaded render,
David decided: "No I'll just use this image." The
workspace hero now shows his actual new artwork
itself (icon-source/10464_12_fvb4.jpg, the armored
emblem with the silver 83), drawn as one piece, the
way the flat picture hero worked in 0.28.0 before
the twin existed. EmblemTwin.java stays in the tree
complete and unused by the hero: parked at David's
call, not removed.

## The asset

New generator: app-android/icon-gen/
generate_hero_from_art.py, mirroring the launcher
icon generator's method exactly (largest connected
component over the brightest-channel threshold,
holes filled, interior pixels untouched, feathered
edge decontaminated against the estimated black
background, RGB zeroed under fully transparent
pixels; no flood fill). The emblem is placed on a
square transparent 1728 px canvas at the icon
master's placement fractions (x 0.194444..0.805556,
y 0.219907..0.780093), so the emblem itself
measures 1056 by 968 px on the canvas, above the
1024 px long-side floor, and the hero drawing the
full canvas into its square puts the emblem exactly
where it sat as the twin.

Encoding, chosen by the size rule and recorded
here: PNG was 699,574 bytes, WebP lossless 399,950,
WebP lossy quality 95 was 108,718, and WebP lossy
quality 90 is 71,886 bytes. The APK had 260,202
bytes of headroom at 0.34.0, so the shipped asset
is app-android/res/drawable-nodpi/hero_emblem.webp,
WebP lossy quality 90 with alpha, 71,886 bytes.
One encoding caveat: lossy WebP does not preserve
the RGB-zeroed transparency exactly; 19,984 fully
transparent pixels decode with nonzero RGB (max
116). They are alpha 0 and invisible in any
composite; it is inherent to the lossy encoding
the size rule selected.

## The view

HeroEmblemView decodes R.drawable.hero_emblem and
draws the bitmap as one piece, restoring the
0.28.0 draw path: the stepped idle pulse (2,400 ms
cadence), the quicker working pulses (700 ms), the
voice level driving the emblem's scale and upward
shift in quantized detents with a peak pulse at
0.85, and the tap compressing the emblem. The
constructor's diagnostics line now reads "hero
emblem: artwork bitmap 1728x1728". Everything else
in the view is byte-identical to 0.34.0: the
hero_motion_enabled gate, the system reduced-motion
gate, the setLevel and feedVoiceLevel signatures,
the frame loop, and the state listener. The twin's
per-piece spread and flare machinery is out of the
view; nothing else in the app changed. The
launcher icon (already his artwork), the name, and
every other surface are exactly as 0.34.0 shipped
them.

## Proof

Emulator captures in app-captures/captures, each
viewed by the coordinator before being cited:

- 200-hero-artwork-home.png: the shipped build's
  workspace home. The hero is David's shaded render
  itself: beveled plates, the silver 83, the teal
  and blue edges, at the current
  hero_emblem_size_dp (192). Headline, cards, and
  composer all in place.
- 201-hero-artwork-voice-peak.png: the artwork at
  the voice hold (level full, detent 6 of 6), from
  the temporary proof surface. Measured, not
  eyeballed: on the 504 px proof view the emblem
  box at rest is 307 by 282 px; at the voice hold
  it is 321 by 295 px and shifted up about 17 px,
  the whole emblem scaled and lifted by the voice,
  moving as one piece.
- 202-launcher-83-icon.png: the app drawer, the
  Alpha83 icon with the 83 legible, unchanged from
  0.34.0.

The proof surface (HeroProofActivity, the
established pattern) was removed before the
release build, manifest entry and all; the shipped
APK's dex was checked and contains no trace of it.

## Gates

- cargo test --workspace: 992 passed, 0 failed
  (unchanged from 0.34.0; no Rust touched).
- cargo clippy --workspace --all-targets: no code
  warnings (the per-crate manifest lint-inheritance
  notes predate this build).
- cargo fmt --check: clean.
- readelf sweep of the shipped APK: six libraries
  (libggml-base, libggml-cpu, libggml, libllama,
  libmtmd, libphoneagent); NEEDED entries are
  sibling libraries and libc/libm/libdl only.
- Signer: SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  unchanged.
- No-secret grep over the change set: no matches.
- APK: 104,671,210 bytes, 186,390 bytes under the
  104,857,600 limit.

## Honest gaps

- All proof is emulator-side. The closing proof is
  David's phone: the artwork hero moving there.
- The voice-hold frame came from the temporary
  proof surface's driven level, not a live
  dictation (the emulator host has no working
  audio input; the standing gap since 0.25.0).
- The hero asset is lossy WebP at quality 90, so
  at full size it is a hair softer than the source
  JPG. That was the price of the size gate; the
  PNG would not fit beside everything else in the
  feed limit.
