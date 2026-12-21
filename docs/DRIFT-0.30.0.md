# DRIFT 0.30.0: the vector twin hero

David's order: "Build the vector twin." His logo sat
in the app as one flat picture, so the workspace hero
could only move it whole. The hero now renders a
vector twin of the emblem: the same emblem redrawn as
named vector shapes, one shape per piece, so the code
can move every piece on its own. The launcher icon and
every other use of his original artwork are untouched;
the twin is the hero only. His JPG was never edited.

## Where the twin lives

- `app-android/src/net/itak/phoneagent/EmblemTwin.java`
  is the piece map: every piece is a named `Piece`
  (name, path, paint, anchor, spread weight, voice
  rate, flare flag) in one list, in draw order.
- `HeroEmblemView` renders the twin instead of the
  flat picture. The 0.28.0 motion contracts hold:
  the `hero_motion_enabled` switch, system reduced
  motion stills it, `setLevel` / `feedVoiceLevel`
  keep working, tap compresses the emblem. On top of
  the whole-emblem stepped pulse, each piece now also
  shifts radially from the emblem center by its own
  spread weight times the current pulse depth, rides
  the voice detents at its own voice rate, and the
  flare pieces (the two edge runs and the lower
  silver inlays) take a brief white overlay as the
  voice level climbs. Motion constants are named in
  HeroEmblemView (PIECE_SPREAD_PULSE_MAX,
  PIECE_SPREAD_VOICE_STEP, PIECE_FLARE_VOICE_MAX,
  PIECE_FLARE_PULSE). The twin is drawn inside the
  exact box the flat picture occupied, measured off
  the launcher foreground PNG's alpha box (ART_LEFT_
  FRAC and friends in HeroEmblemView), so the hero's
  size and placement on the home did not change.

## The piece map (21 pieces, draw order)

Support:

- `backing`: the emblem silhouette itself, near-black,
  the shape every other piece sits on. Never moves.
- `base_plate`: the small trapezoid under the bottom
  center, between the two rim ends.

Armor plates (dark fills a few steps apart, so the
seams read):

- `plate_apex_left`, `plate_apex_right`: the pair
  flanking the apex slot under the dome.
- `plate_flank_left`, `plate_flank_right`: the tall
  side plates.
- `plate_corner_left`, `plate_corner_right`: the
  bottom corner plates.
- `plate_foot_left`, `plate_foot_right`: the small
  plates under the bottom chevron ends.
- `plate_center`: the hexagonal plate under the apex.
- `plate_lower_center`: the plate beneath it, split
  from the hexagon by the seam the artwork carries
  across its middle.

Silver inlays (muted steel gradient, one shared paint):

- `silver_flank_left_upper`, `silver_flank_right_upper`:
  the bent bars along the inner walls.
- `silver_flank_left_lower`, `silver_flank_right_lower`:
  the diagonal bars under them.
- `silver_chevron_left`, `silver_chevron_right`: the
  bottom pair meeting at the center; these two flare
  with the voice.

Rim (drawn last, over the plate edges):

- `rim_top`: the dark steel dome band; its ends reach
  down to where the edge runs begin.
- `rim_left`: the teal edge run, tip at the left
  shoulder, wrapping the bottom corner to the bottom
  center. Flare piece, the fastest voice rate.
- `rim_right`: the blue edge run, mirror of the left,
  at a deliberately different voice rate so the two
  sides do not move in lockstep.

The rim's outer edge follows the backing silhouette's
own curve, so the rim is the emblem's outer edge, with
no border of backing showing outside it.

## How the drawing was made

The geometry was measured, not eyeballed. A pixel
analysis of the source artwork (2048x2048) gave the
emblem's bounding box, a row-by-row silhouette
profile (a rounded dome, nearly straight sloping
sides, widest low, rounded bottom corners), the
pixel extents of the teal and blue classes (where
the rim tips start and how wide the bands run), and
a density grid for the silver (upper bent bars,
diagonal lower bars, the shallow chevron pair at the
bottom). Piece paths were authored from those
numbers in a 1000x1000 emblem space.

Iteration record, kept honest: the first drawing
(capture 175) was eyeballed and read as a different
emblem (tall, narrow, egg shaped, silver ribs too
big and bright). It was redrawn from the
measurements (176), the rim was rebuilt to follow
the silhouette after black backing showed outside it
at the corners (177), and a final pass darkened the
dome band and the silver and filled two seam wedges
(178). Measured on capture 177: original 547x502 px,
aspect 1.090; twin 537x494 px, aspect 1.087.

## Proof

Emulator captures in app-captures/captures:

- `172-hero-twin-idle.png`: the twin in the real
  workspace hero slot on the App workspace home.
- `178-twin-side-by-side.png`: his original artwork
  over the twin, same size, for the fidelity call.
- `179-twin-working.png`: a frame of the motion
  recording during the working phase (a timed still
  of that phase landed on an identical idle frame,
  so the frame stands in its place; it has no XML
  sidecar for that reason).
- `180-twin-voice-peak.png`: the proof surface during
  the voice sweep, pieces spread at a high detent.
- `hero-motion-0.30.0.mp4`: a 16 second screen
  recording of the proof surface cycling idle,
  working, and a voice sweep. Frame differences
  between phases run 20 to 24 percent of the emblem
  region's sampled pixels, and the pieces visibly
  separate by different amounts: the rim and silver
  travel further than the plates, the center least.
  The emblem does not move as one block.

The proof surface was a temporary activity
(TwinProofActivity) that held the original artwork
over a hero view and cycled the states; it was
removed before the release build, and the release
APK was checked to contain no trace of it.

## Fidelity, stated plainly

The outline, proportions, color story, and piece
placement are his emblem: wide armored triangle,
teal left edge shading to deep teal at the corner,
blue right edge, dark honeycomb plates, muted steel
chevrons with one pair centered at the bottom. What
a flat vector cannot carry is the render's depth:
the original has beveled, shaded metal with soft
glow at the edges; the twin has flat fills and
simple gradients, chunkier seams, and silver bars
that read more angular than the artwork's beveled
inlays. It is recognizably the same emblem at a
glance, and it is a flat drawing next to a shaded
render up close. Both halves of that sentence are
the record.

## Untouched, by the order

The launcher icon, the onboarding mark, and every
other use of the original artwork still use his
picture, byte for byte. The source JPG was only read
(measured), never written.
