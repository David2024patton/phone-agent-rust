package net.itak.phoneagent;

import java.math.BigInteger;
import java.security.MessageDigest;
import java.security.SecureRandom;

/**
 * SPAKE2 over edwards25519, the BoringSSL variant
 * the ADB pairing protocol speaks (AOSP
 * pairing_auth, built on BoringSSL SPAKE2).
 *
 * One job: given the pairing password, produce our
 * 32-byte message and, from the phone's message,
 * the shared key bytes the PeerInfo cipher derives
 * from.
 *
 * The shape, from the public protocol record
 * (AOSP pairing_connection and pairing_auth sources
 * and the independent implementations written from
 * them):
 * - The client role name is "adb pair client" and
 *   the server role name is "adb pair server", each
 *   carrying its trailing NUL byte, and the names
 *   enter the key transcript in that form.
 * - The password is the pairing code bytes followed
 *   by the 64 bytes of TLS keying material exported
 *   from the pairing TLS session under the label
 *   "adb-label" (with its NUL). The caller builds
 *   that password; this class only sees bytes.
 * - The password scalar w is SHA-512 of the
 *   password reduced mod l. Our message is
 *   x*B + w*M for a fresh ephemeral scalar x; the
 *   shared point is x*(peer - w*N) times the
 *   cofactor.
 * - The shared key is SHA-512 over the transcript:
 *   for each of (our name, their name, our message,
 *   their message, the shared point's encoding, the
 *   password scalar's bytes), a 4-byte little endian
 *   length then the bytes.
 *
 * The pairing code itself is never stored here past
 * the constructor's password bytes, never printed,
 * and this class has no logging at all.
 */
public final class PrivilegeSpake2 {

    /** Role name bytes, with the trailing NUL the
     *  protocol carries. */
    static final byte[] CLIENT_NAME = nameBytes("adb pair client");
    static final byte[] SERVER_NAME = nameBytes("adb pair server");

    /** The M point (RFC 9382 edwards25519 SPAKE2
     *  seed point, the same point BoringSSL uses). */
    private static final byte[] M_BYTES = PrivilegeEd25519.hex(
        "d048032c6ea0b6d697ddc2e86bda85a33adac920f1bf18e1b0c6d166a5cecdaf");
    /** The N point, same source as M. */
    private static final byte[] N_BYTES = PrivilegeEd25519.hex(
        "d3bfb518f44f3430f29d0c92af503865a1ed3281dc69b35dd868ba85f886c4ab");

    private final BigInteger passwordScalar;
    private final BigInteger ephemeralScalar;
    private final byte[] myMessage;

    private static byte[] nameBytes(String name) {
        byte[] raw = name.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        byte[] out = new byte[raw.length + 1];
        System.arraycopy(raw, 0, out, 0, raw.length);
        return out;
    }

    /**
     * Build the client side of the exchange. The
     * password bytes are the caller-built password
     * (pairing code plus TLS keying material); they
     * are hashed into the scalar here and not kept.
     */
    public PrivilegeSpake2(byte[] password) {
        this.passwordScalar = PrivilegeEd25519.hashToScalar(password);
        byte[] random = new byte[64];
        new SecureRandom().nextBytes(random);
        this.ephemeralScalar = PrivilegeEd25519.hashToScalar(random);
        PrivilegeEd25519.Point m = PrivilegeEd25519.decode(M_BYTES);
        if (m == null) throw new IllegalStateException("M point");
        PrivilegeEd25519.Point msg = PrivilegeEd25519.add(
            PrivilegeEd25519.multiply(
                PrivilegeEd25519.basePoint(), ephemeralScalar),
            PrivilegeEd25519.multiply(m, passwordScalar));
        this.myMessage = PrivilegeEd25519.encode(msg);
    }

    /** Our 32-byte SPAKE2 message. */
    public byte[] outboundMessage() {
        return myMessage.clone();
    }

    /**
     * Process the phone's 32-byte message and return
     * the shared key bytes (the SHA-512 transcript
     * digest), or null when the message names no
     * usable point or the shared point is the
     * identity.
     */
    public byte[] processPeerMessage(byte[] peerMessage) {
        try {
            PrivilegeEd25519.Point peer =
                PrivilegeEd25519.decode(peerMessage);
            if (peer == null) return null;
            PrivilegeEd25519.Point n = PrivilegeEd25519.decode(N_BYTES);
            if (n == null) return null;
            PrivilegeEd25519.Point unmasked = PrivilegeEd25519.add(
                peer,
                PrivilegeEd25519.negate(
                    PrivilegeEd25519.multiply(n, passwordScalar)));
            PrivilegeEd25519.Point shared = PrivilegeEd25519.multiply(
                unmasked, ephemeralScalar.multiply(BigInteger.valueOf(8)));
            byte[] sharedBytes = PrivilegeEd25519.encode(shared);
            if (sharedBytes.equals(
                    PrivilegeEd25519.encode(PrivilegeEd25519.IDENTITY))) {
                return null;
            }
            MessageDigest sha = MessageDigest.getInstance("SHA-512");
            addTranscript(sha, CLIENT_NAME);
            addTranscript(sha, SERVER_NAME);
            addTranscript(sha, myMessage);
            addTranscript(sha, peerMessage);
            addTranscript(sha, sharedBytes);
            addTranscript(sha,
                PrivilegeEd25519.scalarBytes(passwordScalar));
            return sha.digest();
        } catch (Exception e) {
            return null;
        }
    }

    private static void addTranscript(MessageDigest sha, byte[] part) {
        int len = part.length;
        sha.update(new byte[]{
            (byte) len, (byte) (len >> 8),
            (byte) (len >> 16), (byte) (len >> 24)});
        sha.update(part);
    }
}
