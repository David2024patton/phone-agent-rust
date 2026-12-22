# DRIFT 0.34.0: the new logo, the 83 emblem

David's order, 2026-12-21 21:25 EST: "The new logo",
with his artwork (app-android/icon-source/
10464_12_fvb4.jpg, 2048 by 2048): the same armored
triangular emblem, teal left edge, blue right edge,
silver inlays, with a big silver 83 set into the
center plate, on black. The upload is saved in
icon-source next to the original artwork
(10344_4_ur47.jpg, kept as history); the copy is
byte-identical to his file (SHA-256
9ac73ff8296c2fcc654452d91f730970e62ab4b54b297ef03f2579530067f525).
His JPG was only read, never edited.

Queued behind 0.33.0 by David's own ordering (the
run fix shipped first); this build is the logo only.

## The launcher icon: re-cut from the new artwork

The 0.20.0 method, followed exactly (DRIFT-0.19.0
and DRIFT-0.20.0 Item C): the emblem is cut from the
JPG by silhouette (largest connected component of
non-background pixels, holes filled, interior
pixels untouched, feathered edge decontaminated so
no black fringe survives; no flood fill, which
0.19.0 rejected for eating the emblem's black
channels). The adaptive background stays
@android:color/transparent. The generator is saved
in the repo at app-android/icon-gen/
generate_icon_from_art.py and is reproducible.

Placement: the outgoing icons were measured first
and the new emblem placed at the same canvas
fractions, so the icon's on-screen size does not
change: alpha box x 0.194444 to 0.805556, y 0.219907
to 0.780093 of each canvas (the xxxhdpi foreground's
alpha core, 432 px canvas: x 84 to 347, y 95 to 336).
The new xxxhdpi foreground's alpha core measures
the same fractions after generation. These are also
the fractions HeroEmblemView insets the twin by, so
the hero's size basis is unchanged.

Assets: foreground PNGs at 108, 162, 216, 324, 432
px and legacy PNGs at 48, 72, 96, 144, 192 px, the
legacy set the same cutout resampled onto full
transparency with RGB zeroed under fully
transparent pixels. Verified on the rendered
assets: corners exactly [0,0,0,0] at every density
for both files, exactly one emblem per file, no
non-zero RGB under fully transparent pixels. The
pipeline was validated against the outgoing icon
first: run on the old artwork, it reproduces the
old foreground's alpha core at IoU 0.9915.

Legibility, stated plainly: the 83 is crisp in the
108 px mdpi foreground and at every larger size,
including the drawer on the emulator (capture 196).
It is NOT legible in the 48 px mdpi legacy icon:
at 48 px the two digits blur into one light blob
that reads closer to 03. That file is the
pre-API-26 fallback; every density a current phone
draws (the adaptive foreground at xhdpi and up)
reads cleanly. The artwork and the placement were
not altered to chase the 48 px case.

Icon bytes grew slightly (the 83 adds detail):
foregrounds 7,697 to 8,447 (mdpi) through 73,430 to
78,098 (xxxhdpi); legacy 2,314 to 2,310 (mdpi)
through 19,995 to 21,118 (xxxhdpi).

## The hero twin gains the 83

EmblemTwin gains two named pieces, digit_8 and
digit_3, drawn over the center plates after
plate_lower_center and before the silver inlays.
The piece count goes 21 to 23 (the hero's own
diagnostics line reports the count from the map).

Measurement, not eyeballing (the DA-2026-12-21-06
lesson): the digits were segmented off the new
artwork's pixels with a silver mask (value at
least 60, saturation at most 0.30, central window;
the two digit blobs are unambiguous, the next
largest central components about 30 times smaller;
mask stable for thresholds 50 to 70). Contours are
marching-squares loops simplified with
Douglas-Peucker (epsilon 2.0 source px), mapped to
emblem space through the silhouette box (value
over 12, largest component, holes filled: x 438 to
1609, width 1172; y 487 to 1563, height 1077). The
icon lane's silhouette, at its own threshold, read
x 437 to 1611, y 487 to 1563; the twin mapping uses
the measurement lane's box, and the difference is
one to two source pixels at the edges. The lane
verified its polygons on overlay renders against
the artwork before handing the numbers over.

The measured digits:
- digit_8: emblem box x 354.1 to 488.9, y 521.8 to
  704.7 (135.7 wide, 183.8 high), centroid
  (421.5, 613.1), stroke about 30.7 emblem units
  (distance-transform ridge median). One path of
  three subpaths (outline plus its two counters)
  under even-odd fill.
- digit_3: emblem box x 510.2 to 645.1, y 521.8 to
  704.7 (same size), centroid (586.0, 613.2),
  stroke about 29.0. A single 29-point outline,
  no counters.
- The gap between the digits is 20.5 emblem units;
  together they span x 354.1 to 645.1, centered at
  499.6 against the emblem center 500, nearly
  filling the center plate's width (350 to 650).
  Vertically they cross the seam between
  plate_center (308 to 612) and plate_lower_center
  (628 to 766), their center (about 613) sitting
  almost exactly on that seam, as in the artwork,
  where the 83 sits in one merged center plate.

Motion: the digits ride the center, per the order.
Spread weight 0.3 (plate_center's), voice rate
0.45 (plate_center's), anchors on their measured
centroids, flare off. Fill is the twin's silver
stops graded over the digits' own span (emblem
y 518 to 708) so each digit is lit at its top and
deep at its bottom bevel. Every existing motion
contract is untouched: hero_motion_enabled, system
reduced motion, setLevel and feedVoiceLevel, the
tap compress, the stepped mechanical pulses, and
the per-piece rates of every other piece.

## Proof

Emulator captures in app-captures/captures, each
viewed by the coordinator before being cited:

- 196-launcher-new-icon.png: the app drawer, the
  new icon labeled Alpha83, the 83 legible at
  drawer size, the emblem sitting on the drawer's
  own dark background (this launcher composites a
  black circle behind it; the asset carries no
  surround, the 0.20.0 disclosure).
- 197-hero-twin-83.png: the workspace home, the
  twin at the current hero_emblem_size_dp (192)
  with the 83 in its center, headline, cards, and
  composer all in place.
- 198-twin-side-by-side-83.png: the new artwork
  emblem over the twin, same size, both at rest,
  from the temporary proof surface. Rest was
  verified by measurement, not by eye: this
  frame's twin box (570 by 523 px) equals a second
  rest frame's exactly, and the two frames differ
  only in 207 status-bar clock pixels; driven
  frames measure larger (see 199).
- 199-twin-voice-peak-83.png: the proof surface at
  the voice hold (level full, detent 6 of 6). The
  twin measures 604 by 546 px against its rest
  570 by 523: the whole emblem is lifted and
  scaled by the voice, the rim and silver are
  spread furthest, and the digits sit displaced
  with the center plates, the least-traveled
  pieces, still registered on the center plate
  while the emblem talks around them.

The proof surface (TwinProofActivity, the 0.30.0
pattern) was removed before the release build,
manifest entry and all; the shipped APK's dex was
checked and contains no trace of it.

## Fidelity, stated plainly

The twin's digits are his digits in placement,
size, and outline: the contours are traced from
his artwork, the blocky octagonal style is real
geometry in the render, and at hero size the 83
reads exactly where he put it. What the flat
pieces cannot carry is the render's metal: his
digits are beveled and shaded, with a bright top
edge, a darker bottom bevel, and light pooled
inside the counters; the twin's are one silver
gradient per digit, flat inside their outlines.
Same 83, same place, drawn flat next to a shaded
render, the same honest gap as the rest of the
twin (DRIFT-0.30.0). The launcher icon carries his
actual artwork and has no such gap, except the
48 px legacy legibility noted above.

## Gates

- cargo test --workspace: 992 passed, 0 failed
  (unchanged from 0.33.0; this release touches no
  Rust).
- cargo clippy --workspace --all-targets: no code
  warnings (the per-crate manifest lint-inheritance
  notes predate this build).
- cargo fmt --check: clean.
- readelf sweep of the finished APK: six libraries
  (libggml-base, libggml-cpu, libggml, libllama,
  libmtmd, libphoneagent); NEEDED entries are
  sibling libraries and libc, libm, libdl only.
- Signer: SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  unchanged.
- No-secret grep over the diff: no matches.
- APK: 104,597,398 bytes, 260,202 bytes under the
  104,857,600 limit.

## Honest gaps

- All proof is emulator-side. The closing proof is
  David's phone: the drawer icon there and the
  hero moving on his screen.
- The 48 px mdpi legacy icon's 83 is not legible
  (above). No shipped surface on a current phone
  uses that file.
- The voice-peak frame is from the proof surface's
  driven sweep, not from a live dictation; the
  hero's voice path is the same one 0.25.0 shipped,
  and the digits ride it by their piece weights.
