package net.itak.phoneagent;

import java.math.BigInteger;
import java.security.MessageDigest;

/**
 * Edwards25519 group arithmetic for the pairing
 * exchange, in plain BigInteger math.
 *
 * One job: the point operations the SPAKE2 exchange
 * in PrivilegeSpake2 needs (add, multiply by a
 * scalar, encode, decode). Pairing is a one-shot
 * handshake, so this code favors being plainly right
 * over being fast; it is not constant time and must
 * never be used for anything but this handshake.
 *
 * The curve is edwards25519 as every public source
 * defines it: p = 2^255 - 19, d = -121665/121666
 * mod p, base point the standard one, group order
 * l = 2^252 + 27742317777372353535851937790883648493,
 * cofactor 8. Points travel as the 32-byte little
 * endian y encoding with the x sign in the top bit.
 */
public final class PrivilegeEd25519 {

    static final BigInteger P =
        BigInteger.ONE.shiftLeft(255).subtract(BigInteger.valueOf(19));
    static final BigInteger L =
        BigInteger.ONE.shiftLeft(252).add(
            new BigInteger("27742317777372353535851937790883648493"));
    private static final BigInteger D = new BigInteger(
        "37095705934669439343138083508754565189542113879843219016388785533085940283555");
    private static final BigInteger I = new BigInteger(
        "19681161376707505956807079304988542015446066515923890162744021073123829784752");
    private static final BigInteger TWO_D = D.shiftLeft(1).mod(P);

    /** A point in extended coordinates (X, Y, Z, T). */
    static final class Point {
        final BigInteger x, y, z, t;
        Point(BigInteger x, BigInteger y, BigInteger z, BigInteger t) {
            this.x = x; this.y = y; this.z = z; this.t = t;
        }
    }

    static final Point IDENTITY =
        new Point(BigInteger.ZERO, BigInteger.ONE, BigInteger.ONE, BigInteger.ZERO);

    private PrivilegeEd25519() {}

    private static BigInteger mod(BigInteger v) {
        BigInteger r = v.mod(P);
        return r;
    }

    /** Extended-coordinate addition (Hisil et al.),
     *  complete for this curve. */
    static Point add(Point a, Point b) {
        BigInteger aA = mod(a.y.subtract(a.x).multiply(b.y.subtract(b.x)));
        BigInteger aB = mod(a.y.add(a.x).multiply(b.y.add(b.x)));
        BigInteger aC = mod(a.t.multiply(TWO_D).multiply(b.t));
        BigInteger aD = mod(a.z.shiftLeft(1).multiply(b.z));
        BigInteger e = mod(aB.subtract(aA));
        BigInteger f = mod(aD.subtract(aC));
        BigInteger g = mod(aD.add(aC));
        BigInteger h = mod(aB.add(aA));
        return new Point(mod(e.multiply(f)), mod(g.multiply(h)),
            mod(f.multiply(g)), mod(e.multiply(h)));
    }

    static Point dbl(Point a) {
        return add(a, a);
    }

    static Point negate(Point a) {
        return new Point(mod(a.x.negate()), a.y, a.z, mod(a.t.negate()));
    }

    /** Scalar multiplication by double and add over
     *  the scalar's bits, LSB first via repeated
     *  doubling from the top bit. The scalar is
     *  taken as a non-negative integer. */
    static Point multiply(Point base, BigInteger scalar) {
        Point result = IDENTITY;
        Point addend = base;
        BigInteger s = scalar;
        while (s.signum() > 0) {
            if (s.testBit(0)) result = add(result, addend);
            addend = dbl(addend);
            s = s.shiftRight(1);
        }
        return result;
    }

    /** Encode a point to its 32 wire bytes. */
    static byte[] encode(Point point) {
        BigInteger zInv = point.z.modInverse(P);
        BigInteger ax = mod(point.x.multiply(zInv));
        BigInteger ay = mod(point.y.multiply(zInv));
        byte[] out = toLittleEndian32(ay);
        if (ax.testBit(0)) out[31] |= (byte) 0x80;
        return out;
    }

    /** Decode 32 wire bytes to a point, or null when
     *  the bytes name no curve point. */
    static Point decode(byte[] bytes) {
        if (bytes == null || bytes.length != 32) return null;
        byte[] yBytes = bytes.clone();
        boolean xSign = (yBytes[31] & 0x80) != 0;
        yBytes[31] &= 0x7f;
        BigInteger y = fromLittleEndian(yBytes);
        if (y.compareTo(P) >= 0) return null;
        BigInteger y2 = mod(y.multiply(y));
        BigInteger xx = mod(y2.subtract(BigInteger.ONE).multiply(
            mod(D.multiply(y2).add(BigInteger.ONE)).modInverse(P)));
        BigInteger x = xx.modPow(
            P.add(BigInteger.valueOf(3)).shiftRight(3), P);
        if (!mod(x.multiply(x)).equals(xx)) {
            x = mod(x.multiply(I));
        }
        if (!mod(x.multiply(x)).equals(xx)) return null;
        if (x.testBit(0) != xSign) x = mod(x.negate());
        return new Point(x, y, BigInteger.ONE, mod(x.multiply(y)));
    }

    /** The standard base point. */
    static Point basePoint() {
        Point p = decode(hex(
            "5866666666666666666666666666666666666666666666666666666666666666"));
        if (p == null) throw new IllegalStateException("base point");
        return p;
    }

    /** Reduce a byte string to a scalar: SHA-512,
     *  then the little endian value mod l. This is
     *  the password and ephemeral scalar derivation
     *  shape BoringSSL's SPAKE2 uses. */
    static BigInteger hashToScalar(byte[] data) {
        try {
            byte[] hash = MessageDigest.getInstance("SHA-512")
                .digest(data);
            return fromLittleEndian(hash).mod(L);
        } catch (Exception e) {
            throw new IllegalStateException("SHA-512 missing", e);
        }
    }

    /** A scalar as 32 little endian bytes. */
    static byte[] scalarBytes(BigInteger scalar) {
        return toLittleEndian32(scalar.mod(L));
    }

    static BigInteger fromLittleEndian(byte[] bytes) {
        byte[] be = new byte[bytes.length];
        for (int i = 0; i < bytes.length; i++) {
            be[i] = bytes[bytes.length - 1 - i];
        }
        return new BigInteger(1, be);
    }

    static byte[] toLittleEndian32(BigInteger v) {
        byte[] be = v.toByteArray();
        byte[] out = new byte[32];
        for (int i = 0; i < be.length && i < 32; i++) {
            out[i] = be[be.length - 1 - i];
        }
        return out;
    }

    static byte[] hex(String text) {
        byte[] out = new byte[text.length() / 2];
        for (int i = 0; i < out.length; i++) {
            out[i] = (byte) Integer.parseInt(
                text.substring(i * 2, i * 2 + 2), 16);
        }
        return out;
    }
}
