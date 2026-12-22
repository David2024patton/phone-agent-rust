#!/usr/bin/env python3
"""Generate the Alpha83 workspace hero emblem from David's artwork.

Source art: app-android/icon-source/10464_12_fvb4.jpg (2048x2048, the
armored triangular emblem with the silver 83 in the center plate, on
black). The workspace hero shows this actual artwork, not the vector
twin's flat redrawing, so the hero asset is a silhouette cutout of the
artwork itself: the emblem on transparency, at hero resolution.

Method (the established method, the same one
generate_icon_from_art.py uses for the launcher icon; do not replace
it with flood fill, which was tried in 0.19.0 and rejected because it
ate the emblem's black channels):

1. Silhouette cutout: a pixel counts as non-background when its
   brightest channel exceeds BG_THRESHOLD. The emblem is the largest
   connected component of those pixels; every other component is JPEG
   noise in the black surround and is discarded. Holes in the
   component (the emblem's own black channels and the dark center
   plate) are filled, so they keep alpha 1 and their original pixels.
   Interior pixels are never modified.
2. Feathered, decontaminated edge: alpha ramps across FEATHER_PX
   (master pixels) centred on the silhouette boundary, using the
   signed distance to the boundary. Partially transparent edge pixels
   are un-blended from the estimated black background colour, so no
   black fringe survives on a light background.
3. Placement: the emblem is pasted on a square transparent canvas at
   the same fractions as the icon master (measured from the previous
   icon's ic_launcher_foreground.png, 432x432, alpha > 0 bounding
   box: x 84..348, y 95..337): PLACE_FX0, PLACE_FY0, PLACE_FX1,
   PLACE_FY1 below. The canvas is MASTER px (1728, the icon master
   size), so the emblem's long side lands at about 1056 px and the
   hero, drawing the full canvas into its square, shows the emblem
   exactly where it sits today.
4. Cleanup: only the largest alpha component is kept, and RGB is
   zeroed under fully transparent pixels (the 0.20.0 asset rule).

Encoding (the APK has little headroom, so size matters): the master
canvas is encoded four ways and every byte size is printed: PNG,
WebP lossless, WebP lossy quality 95, and WebP lossy quality 90.
PNG is chosen when it is at most PNG_MAX_BYTES. Otherwise the
smallest WebP variant with quality at least 90 that keeps the alpha
channel is chosen. Only the chosen file is written, as
app-android/res/drawable-nodpi/hero_emblem.png or hero_emblem.webp;
the other extension's file, if present from an earlier run, is
removed.

Run:  python3 generate_hero_from_art.py
Needs Pillow (with WebP support), numpy, scipy (all present on the
build VM). Prints the source silhouette bounding box, the placement
fractions, every candidate byte size, the chosen format and size,
and the placed emblem's measured pixel box on the canvas.
"""
import io
import os

import numpy as np
from PIL import Image, features
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
APP = os.path.join(HERE, "..")
SOURCE = os.path.join(APP, "icon-source", "10464_12_fvb4.jpg")
OUT_DIR = os.path.join(APP, "res", "drawable-nodpi")
OUT_BASE = os.path.join(OUT_DIR, "hero_emblem")

BG_THRESHOLD = 8        # brightest-channel level that counts as emblem
FEATHER_PX = 2.0        # alpha ramp half-width, in master pixels
MASTER = 1728           # master canvas px (the icon master size)

PNG_MAX_BYTES = 200000  # choose PNG when it is at most this size

# Placement fractions, the same as the icon master: measured
# 2026-12-21 from the outgoing mipmap-xxxhdpi/ic_launcher_foreground.png
# (432x432): its alpha > 0 bounding box was x 84..347, y 95..336, i.e.
# the box below in fractions of the canvas.
PLACE_FX0 = 84 / 432
PLACE_FY0 = 95 / 432
PLACE_FX1 = 348 / 432
PLACE_FY1 = 337 / 432


def silhouette(rgb):
    """Largest connected component of non-background pixels, holes
    filled. Returns (mask, (x0, y0, x1, y1)) with x1/y1 exclusive."""
    non_bg = rgb.max(axis=2) > BG_THRESHOLD
    labels, count = ndimage.label(non_bg)
    if count == 0:
        raise SystemExit("no non-background pixels found in source art")
    sizes = ndimage.sum(non_bg, labels, range(1, count + 1))
    mask = labels == (int(np.argmax(sizes)) + 1)
    mask = ndimage.binary_fill_holes(mask)
    ys, xs = np.where(mask)
    return mask, (int(xs.min()), int(ys.min()),
                  int(xs.max()) + 1, int(ys.max()) + 1)


def build_master():
    """Cut the emblem out of the source art and place it on a
    transparent MASTER x MASTER canvas at PLACE_* fractions."""
    src = Image.open(SOURCE).convert("RGB")
    rgb = np.asarray(src).astype(np.float64)
    mask, (x0, y0, x1, y1) = silhouette(rgb)
    print("source silhouette bbox: x %d..%d, y %d..%d (source px, "
          "exclusive end)" % (x0, x1, y0, y1))
    print("placement fractions: x %.6f..%.6f, y %.6f..%.6f"
          % (PLACE_FX0, PLACE_FX1, PLACE_FY0, PLACE_FY1))

    # Estimated background colour from the four corners (near black).
    h, w, _ = rgb.shape
    bg = np.median(np.stack([rgb[0, 0], rgb[0, w - 1],
                             rgb[h - 1, 0], rgb[h - 1, w - 1]]), axis=0)

    box_w = int(round((PLACE_FX1 - PLACE_FX0) * MASTER))
    box_h = int(round((PLACE_FY1 - PLACE_FY0) * MASTER))
    box_x = int(round(PLACE_FX0 * MASTER))
    box_y = int(round(PLACE_FY0 * MASTER))
    print("placed emblem box: x %d..%d, y %d..%d (%d x %d px on the "
          "%d px canvas)" % (box_x, box_x + box_w, box_y, box_y + box_h,
                             box_w, box_h, MASTER))

    crop_rgb = Image.fromarray(
        np.asarray(src)[y0:y1, x0:x1]).resize(
        (box_w, box_h), Image.LANCZOS)
    crop_mask = Image.fromarray(
        (mask[y0:y1, x0:x1] * 255).astype(np.uint8)).resize(
        (box_w, box_h), Image.LANCZOS)
    sil = np.asarray(crop_mask).astype(np.float64) / 255.0 > 0.5

    # Feathered alpha from the signed distance to the boundary.
    d_in = ndimage.distance_transform_edt(sil)
    d_out = ndimage.distance_transform_edt(~sil)
    alpha = np.clip(0.5 + (d_in - d_out) / (2.0 * FEATHER_PX), 0.0, 1.0)

    # Decontaminate the feather band: un-blend from the background.
    emb = np.asarray(crop_rgb).astype(np.float64)
    band = (alpha > 0.0) & (alpha < 1.0)
    a = alpha[band][:, None]
    emb[band] = np.clip((emb[band] - (1.0 - a) * bg) / a, 0, 255)

    master = np.zeros((MASTER, MASTER, 4), dtype=np.float64)
    master[box_y:box_y + box_h, box_x:box_x + box_w, :3] = emb
    master[box_y:box_y + box_h, box_x:box_x + box_w, 3] = alpha * 255.0
    return Image.fromarray(np.round(master).astype(np.uint8), "RGBA")


def clean(img):
    """Keep only the largest alpha component (resampling can shed
    one-pixel alpha specks into the transparent surround) and zero
    RGB under fully transparent pixels (the 0.20.0 asset rule).
    Returns the cleaned image."""
    arr = np.array(img)
    labels, count = ndimage.label(arr[:, :, 3] > 0)
    if count > 1:
        sizes = ndimage.sum(arr[:, :, 3] > 0, labels,
                            range(1, count + 1))
        arr[labels != (int(np.argmax(sizes)) + 1)] = 0
    arr[arr[:, :, 3] == 0, :3] = 0
    return Image.fromarray(arr, "RGBA")


def encode(img, fmt, **kwargs):
    """Encode an image to bytes in memory and return the bytes."""
    buf = io.BytesIO()
    img.save(buf, fmt, **kwargs)
    return buf.getvalue()


def has_alpha(data):
    """True when the encoded image decodes with a real alpha channel
    that is not uniformly opaque."""
    img = Image.open(io.BytesIO(data))
    if img.mode not in ("RGBA", "LA"):
        return False
    alpha = np.asarray(img)[:, :, 3]
    return bool(alpha.min() < 255)


def choose(master):
    """Encode every candidate, print every byte size, and return
    (extension, bytes) for the chosen encoding."""
    candidates = []
    png = encode(master, "PNG")
    candidates.append(("PNG", "png", png))
    print("candidate PNG: %d bytes" % len(png))
    if not features.check("webp"):
        raise SystemExit("Pillow has no WebP support on this machine")
    webp_variants = [
        ("WebP lossless", encode(master, "WEBP", lossless=True,
                                 method=6)),
        ("WebP lossy quality 95", encode(master, "WEBP", quality=95,
                                         method=6)),
        ("WebP lossy quality 90", encode(master, "WEBP", quality=90,
                                         method=6)),
    ]
    for name, data in webp_variants:
        candidates.append((name, "webp", data))
        print("candidate %s: %d bytes" % (name, len(data)))

    if len(png) <= PNG_MAX_BYTES:
        print("chosen: PNG (%d bytes, at most the %d byte limit)"
              % (len(png), PNG_MAX_BYTES))
        return "png", png
    webp_ok = [(name, data) for name, ext, data in candidates
               if ext == "webp" and has_alpha(data)]
    if not webp_ok:
        raise SystemExit("no WebP variant kept the alpha channel")
    name, data = min(webp_ok, key=lambda kv: len(kv[1]))
    print("chosen: %s (%d bytes, smallest WebP with quality at "
          "least 90 that keeps alpha)" % (name, len(data)))
    return "webp", data


def main():
    master = clean(build_master())
    ext, data = choose(master)
    os.makedirs(OUT_DIR, exist_ok=True)
    for other in ("png", "webp"):
        path = OUT_BASE + "." + other
        if other != ext and os.path.exists(path):
            os.remove(path)
    out = OUT_BASE + "." + ext
    with open(out, "wb") as f:
        f.write(data)
    print("wrote", os.path.relpath(out, APP), len(data))


if __name__ == "__main__":
    main()
