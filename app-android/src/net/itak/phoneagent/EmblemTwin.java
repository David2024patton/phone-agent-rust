package net.itak.phoneagent;

import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Shader;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * The vector twin of David's emblem: his triangular
 * armored A, redrawn as named vector pieces so the hero
 * can move every piece on its own.
 *
 * The artwork itself (app-android/icon-source, the
 * launcher foreground PNG cut from it) is a flat picture:
 * the hero could scale it, but no plate, edge, or seam
 * inside it could move, because a flat picture does not
 * know where its pieces are. This class is the piece map
 * David asked for on 2026-12-21 ("turn it into a vector
 * and each little piece is its own little vector"). Every
 * plate, edge run, silver inlay, and the base is one named
 * path here, drawn in list order (painter's order: the
 * backing first, the rim last). The twin serves the
 * workspace hero only; the launcher icon and every other
 * use of the original artwork are untouched, and the
 * source JPG is never edited.
 *
 * Geometry lives in a 1000 by 1000 emblem space whose box
 * is the emblem's own bounding box in the artwork (the
 * hero view insets that box into the hero slot by the
 * same fractions the launcher foreground PNG carries, so
 * the twin sits at the size the flat picture sat at).
 * The outline, the edge runs, and the silver inlays are
 * placed from measurements taken off the artwork itself
 * (its row profile and its teal, blue, and silver pixel
 * extents, recorded in docs/DRIFT-0.30.0.md). Fills are
 * flat colors and straight gradients: the twin is a clean
 * flat redrawing, not a copy of the render's shading,
 * and the drift note says so plainly.
 *
 * Each piece also carries its motion shape: an anchor
 * point (the direction the piece sits from the emblem
 * center), a spread weight (how far the piece travels
 * when the emblem's pieces shift and lock), a voice rate
 * (how strongly the voice level drives this piece; the
 * two edge runs deliberately carry different rates), and
 * a flare flag (whether the voice and pulse light can
 * lift the piece's brightness). HeroEmblemView owns the
 * motion itself; this class owns the drawing.
 *
 * The 83 digits (0.34.0) are pieces of the same kind:
 * David's new artwork (icon-source/10464_12_fvb4.jpg)
 * carries a big silver 83 set into the center plate,
 * and the twin's digit_8 and digit_3 are drawn over the
 * center plates from contours measured off that
 * artwork's pixels (marching squares over the silver
 * mask, simplified, mapped through the silhouette box;
 * the numbers are recorded in docs/DRIFT-0.34.0.md).
 * They ride the center: the center plate's spread
 * weight and voice rate, and no flare.
 */
public final class EmblemTwin {

    /** Emblem space: the twin is drawn in a 1000 square. */
    public static final float SPACE = 1000f;

    /** The emblem center the piece directions radiate from. */
    public static final float CENTER_X = 500f;
    public static final float CENTER_Y = 480f;

    // The twin's colors, named in one place. Plates are
    // near-black blue grays, each a shade apart so the
    // seams between them read; the backing is the darkest
    // value, so the gaps between pieces show as seams.
    private static final int COLOR_BACKING = 0xFF0B0C0F;
    private static final int COLOR_PLATE_APEX = 0xFF282C33;
    private static final int COLOR_PLATE_CENTER = 0xFF23262C;
    private static final int COLOR_PLATE_FLANK = 0xFF202329;
    private static final int COLOR_PLATE_CORNER = 0xFF25282E;
    private static final int COLOR_PLATE_FOOT = 0xFF272B31;

    // Rim top steel gradient stops (dome band).
    private static final int COLOR_STEEL_TOP = 0xFF363B42;
    private static final int COLOR_STEEL_BOTTOM = 0xFF1D2025;

    // Left edge run: teal, bright at the tip, deep at the
    // bottom corner, the artwork's color story.
    private static final int COLOR_TEAL_TOP = 0xFF45DDBB;
    private static final int COLOR_TEAL_MID = 0xFF13A37F;
    private static final int COLOR_TEAL_DEEP = 0xFF086B52;

    // Right edge run: blue, bright at the tip, deep at
    // the bottom corner.
    private static final int COLOR_BLUE_TOP = 0xFF4FB2F2;
    private static final int COLOR_BLUE_MID = 0xFF1778CC;
    private static final int COLOR_BLUE_DEEP = 0xFF0C4488;

    // Silver inlays: muted steel, lit from the top.
    private static final int COLOR_SILVER_TOP = 0xFFB4BBC3;
    private static final int COLOR_SILVER_MID = 0xFF868E97;
    private static final int COLOR_SILVER_DEEP = 0xFF646C75;

    // Base plate gradient stops.
    private static final int COLOR_BASE_TOP = 0xFF2C3036;
    private static final int COLOR_BASE_BOTTOM = 0xFF191C20;

    /** One named piece of the twin. */
    public static final class Piece {
        /** The piece's name, as listed in DRIFT-0.30.0. */
        public final String name;
        /** The piece's outline, in emblem space. */
        public final Path path;
        /** The piece's fill paint (color or gradient). */
        public final Paint fill;
        /** Anchor point: where the piece sits, emblem space. */
        public final float anchorX;
        public final float anchorY;
        /** How far the piece travels when the pieces spread. */
        public final float spreadWeight;
        /** How strongly the voice level drives this piece. */
        public final float voiceRate;
        /** Whether voice and pulse light can lift this piece. */
        public final boolean flare;

        Piece(String name, Path path, Paint fill, float anchorX,
                float anchorY, float spreadWeight, float voiceRate,
                boolean flare) {
            this.name = name;
            this.path = path;
            this.fill = fill;
            this.anchorX = anchorX;
            this.anchorY = anchorY;
            this.spreadWeight = spreadWeight;
            this.voiceRate = voiceRate;
            this.flare = flare;
        }
    }

    private static List<Piece> pieces;

    /** The piece map, in draw order. Built once. */
    public static synchronized List<Piece> pieces() {
        if (pieces == null) pieces = build();
        return pieces;
    }

    private static Paint solid(int color) {
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setStyle(Paint.Style.FILL);
        p.setColor(color);
        return p;
    }

    private static Paint gradient(float x0, float y0, float x1, float y1,
            int[] colors, float[] stops) {
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setStyle(Paint.Style.FILL);
        p.setShader(new LinearGradient(x0, y0, x1, y1, colors, stops,
            Shader.TileMode.CLAMP));
        return p;
    }

    private static Paint silver() {
        return gradient(500f, 240f, 500f, 940f,
            new int[]{COLOR_SILVER_TOP, COLOR_SILVER_MID,
                COLOR_SILVER_DEEP},
            new float[]{0f, 0.55f, 1f});
    }

    // The digits' silver: the same steel stops, graded
    // over the digits' own span (emblem y 518 to 708) so
    // each digit is lit at its top and deep at its
    // bottom bevel, as in the artwork.
    private static Paint digitSilver() {
        return gradient(500f, 518f, 500f, 708f,
            new int[]{COLOR_SILVER_TOP, COLOR_SILVER_MID,
                COLOR_SILVER_DEEP},
            new float[]{0f, 0.55f, 1f});
    }

    /** Tiny path builder so the geometry reads as points. */
    private static final class B {
        final Path p = new Path();
        B m(float x, float y) { p.moveTo(x, y); return this; }
        B l(float x, float y) { p.lineTo(x, y); return this; }
        B c(float x1, float y1, float x2, float y2, float x, float y) {
            p.cubicTo(x1, y1, x2, y2, x, y);
            return this;
        }
        Path z() { p.close(); return p; }
    }

    private static List<Piece> build() {
        List<Piece> out = new ArrayList<>();

        // The backing silhouette: the emblem's whole
        // outline in the darkest value, traced from the
        // artwork's row profile (a rounded dome, nearly
        // straight sloping sides, the widest point low,
        // rounded bottom corners). It never moves; the
        // pieces spread over it, and the gaps that open
        // between them show it as the seams.
        out.add(new Piece("backing",
            new B().m(500, 4)
                .c(560, 6, 606, 22, 642, 54)
                .c(690, 100, 716, 150, 738, 210)
                .c(800, 380, 905, 600, 968, 730)
                .c(990, 790, 996, 830, 990, 880)
                .c(984, 928, 950, 962, 890, 978)
                .c(760, 996, 620, 998, 500, 998)
                .c(380, 998, 240, 996, 110, 978)
                .c(50, 962, 16, 928, 10, 880)
                .c(4, 830, 10, 790, 32, 730)
                .c(95, 600, 200, 380, 262, 210)
                .c(284, 150, 310, 100, 358, 54)
                .c(394, 22, 440, 6, 500, 4)
                .z(),
            solid(COLOR_BACKING), CENTER_X, CENTER_Y, 0f, 0f, false));

        // The base plate: the dark trapezoid at the very
        // bottom center, under where the rim ends meet.
        out.add(new Piece("base_plate",
            new B().m(316, 936).l(684, 936).l(652, 992).l(348, 992).z(),
            gradient(500f, 934f, 500f, 994f,
                new int[]{COLOR_BASE_TOP, COLOR_BASE_BOTTOM},
                new float[]{0f, 1f}),
            500f, 962f, 0.7f, 0.5f, false));

        // Apex plates: the pair under the dome, split by
        // the center seam.
        out.add(new Piece("plate_apex_left",
            new B().m(356, 160)
                .c(382, 110, 436, 86, 490, 82)
                .l(490, 292).l(378, 372)
                .c(360, 300, 348, 224, 356, 160)
                .z(),
            solid(COLOR_PLATE_APEX), 420f, 210f, 0.55f, 0.6f, false));
        out.add(new Piece("plate_apex_right",
            new B().m(644, 160)
                .c(618, 110, 564, 86, 510, 82)
                .l(510, 292).l(622, 372)
                .c(640, 300, 652, 224, 644, 160)
                .z(),
            solid(COLOR_PLATE_APEX), 580f, 210f, 0.55f, 0.6f, false));

        // Flank plates: the tall plates along the inner
        // sides, under the silver inlays.
        out.add(new Piece("plate_flank_left",
            new B().m(318, 382).l(366, 386).l(340, 560).l(340, 688)
                .l(304, 756).l(190, 700).l(172, 478).l(232, 390).z(),
            solid(COLOR_PLATE_FLANK), 265f, 560f, 0.55f, 0.6f, false));
        out.add(new Piece("plate_flank_right",
            new B().m(682, 382).l(634, 386).l(660, 560).l(660, 688)
                .l(696, 756).l(810, 700).l(828, 478).l(768, 390).z(),
            solid(COLOR_PLATE_FLANK), 735f, 560f, 0.55f, 0.6f, false));

        // Corner plates: the big plates at the bottom
        // corners, inside the rim.
        out.add(new Piece("plate_corner_left",
            new B().m(120, 700).l(240, 706).l(338, 724).l(428, 774)
                .l(420, 862).l(300, 930).l(160, 868).l(112, 772).z(),
            solid(COLOR_PLATE_CORNER), 265f, 805f, 0.55f, 0.6f, false));
        out.add(new Piece("plate_corner_right",
            new B().m(880, 700).l(760, 706).l(662, 724).l(572, 774)
                .l(580, 862).l(700, 930).l(840, 868).l(888, 772).z(),
            solid(COLOR_PLATE_CORNER), 735f, 805f, 0.55f, 0.6f, false));

        // Foot plates: the small pair under the center
        // plate, split by the center seam, partly under
        // the silver chevron.
        out.add(new Piece("plate_foot_left",
            new B().m(438, 782).l(492, 782).l(492, 884).l(426, 876).z(),
            solid(COLOR_PLATE_FOOT), 460f, 832f, 0.55f, 0.6f, false));
        out.add(new Piece("plate_foot_right",
            new B().m(562, 782).l(508, 782).l(508, 884).l(574, 876).z(),
            solid(COLOR_PLATE_FOOT), 540f, 832f, 0.55f, 0.6f, false));

        // The center plates, drawn last of the plates so
        // their edges sit clean over the flanks, as in the
        // artwork: the hexagonal plate under the apex, and
        // the lower center plate beneath it, the two split
        // by the seam the artwork carries across its
        // middle.
        out.add(new Piece("plate_center",
            new B().m(500, 308).l(628, 380).l(650, 545).l(578, 612)
                .l(422, 612).l(350, 545).l(372, 380).z(),
            solid(COLOR_PLATE_CENTER), 500f, 460f, 0.3f, 0.45f, false));
        out.add(new Piece("plate_lower_center",
            new B().m(434, 628).l(566, 628).l(646, 692).l(574, 766)
                .l(426, 766).l(354, 692).z(),
            solid(COLOR_PLATE_CENTER), 500f, 695f, 0.4f, 0.5f, false));

        // The 83, drawn over the center plates where the
        // new artwork sets it into the plate: the digits
        // span emblem y 522 to 705, crossing the seam
        // between the two center plates, and nearly fill
        // the center plate's width. Contours measured off
        // the artwork's silver mask (DRIFT-0.34.0): the 8
        // is one path of three subpaths (its outline and
        // its two counters) under even-odd fill, the 3 a
        // single outline. Both ride the center: the
        // center plate's spread weight (0.3) and voice
        // rate (0.45), anchors on their measured
        // centroids, and no flare.
        Paint digits = digitSilver();
        B d8 = new B();
        d8.m(378.4f, 521.8f).l(464.2f, 521.4f).l(489.3f, 547.8f)
            .l(489.3f, 597.0f).l(474.0f, 613.7f).l(489.3f, 629.5f)
            .l(489.3f, 678.7f).l(465.0f, 705.2f).l(378.8f, 705.2f)
            .l(353.7f, 678.7f).l(353.7f, 629.5f).l(368.2f, 614.7f)
            .l(353.7f, 596.1f).l(353.7f, 549.7f);
        d8.p.close();
        d8.m(393.8f, 554.3f).l(449.7f, 553.9f).l(456.9f, 562.7f)
            .l(456.1f, 590.5f).l(449.7f, 597.5f).l(394.2f, 597.5f)
            .l(386.1f, 588.7f).l(386.1f, 562.7f);
        d8.p.close();
        d8.m(394.6f, 628.6f).l(449.7f, 629.1f).l(456.9f, 637.9f)
            .l(456.9f, 664.8f).l(448.8f, 673.6f).l(394.2f, 673.6f)
            .l(386.1f, 664.8f).l(386.1f, 637.9f);
        d8.p.close();
        d8.p.setFillType(Path.FillType.EVEN_ODD);
        out.add(new Piece("digit_8", d8.p, digits,
            421.5f, 613.1f, 0.3f, 0.45f, false));
        out.add(new Piece("digit_3",
            new B().m(534.6f, 521.8f).l(620.3f, 521.4f)
                .l(645.5f, 548.7f).l(645.5f, 596.1f)
                .l(630.1f, 613.7f).l(645.5f, 629.5f)
                .l(645.5f, 678.7f).l(621.2f, 705.2f)
                .l(535.0f, 705.2f).l(509.8f, 678.7f)
                .l(510.2f, 651.3f).l(541.8f, 651.3f)
                .l(541.4f, 663.9f).l(550.3f, 673.6f)
                .l(604.9f, 673.6f).l(613.1f, 663.9f)
                .l(613.1f, 637.9f).l(606.7f, 630.0f)
                .l(551.6f, 627.7f).l(552.0f, 597.5f)
                .l(604.9f, 597.5f).l(612.2f, 588.7f)
                .l(613.1f, 562.7f).l(605.8f, 553.9f)
                .l(550.3f, 553.9f).l(542.2f, 561.7f)
                .l(541.8f, 575.2f).l(510.2f, 576.1f)
                .l(509.8f, 548.7f).z(),
            digits, 586.0f, 613.2f, 0.3f, 0.45f, false));

        // Silver inlays, placed from the artwork's silver
        // pixel extents: the bent bars flanking the center
        // plate (a near-vertical upper bar, a diagonal
        // lower bar), and the shallow chevron pair at the
        // bottom. They catch the voice light (flare).
        Paint silver = silver();
        out.add(new Piece("silver_flank_left_upper",
            new B().m(304, 250).l(350, 244).l(352, 436).l(398, 508)
                .l(360, 544).l(308, 448).z(),
            silver, 350f, 395f, 0.8f, 0.9f, true));
        out.add(new Piece("silver_flank_right_upper",
            new B().m(696, 250).l(650, 244).l(648, 436).l(602, 508)
                .l(640, 544).l(692, 448).z(),
            silver, 650f, 395f, 0.8f, 0.9f, true));
        out.add(new Piece("silver_flank_left_lower",
            new B().m(148, 588).l(340, 496).l(368, 528).l(180, 622).z(),
            silver, 258f, 559f, 0.8f, 0.9f, true));
        out.add(new Piece("silver_flank_right_lower",
            new B().m(852, 588).l(660, 496).l(632, 528).l(820, 622).z(),
            silver, 742f, 559f, 0.8f, 0.9f, true));
        out.add(new Piece("silver_chevron_left",
            new B().m(258, 900).l(488, 800).l(498, 838).l(292, 932).z(),
            silver, 378f, 866f, 0.8f, 0.9f, true));
        out.add(new Piece("silver_chevron_right",
            new B().m(742, 900).l(512, 800).l(502, 838).l(708, 932).z(),
            silver, 622f, 866f, 0.8f, 0.9f, true));

        // The rim, drawn last so its bands sit over the
        // plate edges, as in the artwork. Its outer edge
        // follows the backing silhouette itself, so the
        // rim IS the emblem's outer edge, with no dark
        // border of backing showing outside it. Top band
        // first, its ends reaching down to where the edge
        // runs begin, then the two runs, whose tips start
        // at the shoulders the artwork's pixel extents
        // give (around ex 306 and 694, ey 195 to 225) and
        // whose bands run about 58 units wide.
        out.add(new Piece("rim_top",
            new B().m(288, 184)
                .c(308, 92, 392, 8, 500, 2)
                .c(608, 8, 692, 92, 712, 184)
                .l(664, 198)
                .c(634, 122, 572, 64, 500, 60)
                .c(428, 64, 366, 122, 336, 198)
                .z(),
            gradient(500f, 0f, 500f, 220f,
                new int[]{COLOR_STEEL_TOP, COLOR_STEEL_BOTTOM},
                new float[]{0f, 1f}),
            500f, 100f, 0.85f, 0.85f, false));
        out.add(new Piece("rim_left",
            new B().m(278, 205)
                .c(200, 380, 95, 600, 32, 730)
                .c(10, 790, 4, 830, 10, 880)
                .c(16, 928, 50, 962, 110, 978)
                .l(302, 984)
                .l(296, 926)
                .c(120, 940, 70, 905, 62, 845)
                .c(55, 780, 70, 720, 105, 640)
                .c(150, 500, 215, 340, 310, 240)
                .z(),
            gradient(0f, 190f, 0f, 990f,
                new int[]{COLOR_TEAL_TOP, COLOR_TEAL_MID,
                    COLOR_TEAL_DEEP},
                new float[]{0f, 0.45f, 1f}),
            170f, 600f, 1.0f, 1.0f, true));
        out.add(new Piece("rim_right",
            new B().m(722, 205)
                .c(800, 380, 905, 600, 968, 730)
                .c(990, 790, 996, 830, 990, 880)
                .c(984, 928, 950, 962, 890, 978)
                .l(698, 984)
                .l(704, 926)
                .c(880, 940, 930, 905, 938, 845)
                .c(945, 780, 930, 720, 895, 640)
                .c(850, 500, 785, 340, 690, 240)
                .z(),
            gradient(0f, 190f, 0f, 990f,
                new int[]{COLOR_BLUE_TOP, COLOR_BLUE_MID,
                    COLOR_BLUE_DEEP},
                new float[]{0f, 0.45f, 1f}),
            830f, 600f, 1.0f, 0.7f, true));

        return Collections.unmodifiableList(out);
    }

    private EmblemTwin() {}
}
