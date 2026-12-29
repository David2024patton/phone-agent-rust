package net.itak.phoneagent;

import android.content.Context;
import android.util.Base64;

import java.io.ByteArrayOutputStream;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.math.BigInteger;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.MessageDigest;
import java.security.Signature;
import java.security.cert.CertificateException;
import java.security.cert.X509Certificate;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.PKCS8EncodedKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;

import javax.net.ssl.KeyManager;
import javax.net.ssl.TrustManager;
import javax.net.ssl.X509KeyManager;
import javax.net.ssl.X509TrustManager;

/**
 * Alpha83's own ADB identity: one RSA key pair the
 * pairing exchange authorizes and the connect step
 * then authenticates with.
 *
 * One job: own the key. It generates the pair once,
 * stores it in the app's private files (the private
 * key never leaves this class and is never logged),
 * renders the public key in the Android ADB public
 * key format the protocol speaks, builds the
 * self-signed certificate the pairing and connect
 * TLS sessions present, and signs AUTH tokens.
 *
 * The pairing this key completes is what persists
 * across a reboot: adbd keeps the authorized public
 * key, so the restart road needs this key and no
 * new pairing code.
 */
public final class PrivilegeAdbKey {

    private static final String PRIV_FILE = "privilege_adb_key.priv";
    private static final String PUB_FILE = "privilege_adb_key.pub";
    private static final int MODULUS_BYTES = 256; // 2048-bit RSA
    private static final int MODULUS_WORDS = 64;

    private final RSAPrivateKey privateKey;
    private final RSAPublicKey publicKey;

    private PrivilegeAdbKey(RSAPrivateKey priv, RSAPublicKey pub) {
        this.privateKey = priv;
        this.publicKey = pub;
    }

    /** Delete the stored key pair (0.36.127: the
     *  forget-pairing control). The next loadOrCreate
     *  makes a fresh key, which the phone has never
     *  paired with. */
    public static void deleteStored(Context ctx) {
        try { ctx.deleteFile(PRIV_FILE); } catch (Throwable ignored) {}
        try { ctx.deleteFile(PUB_FILE); } catch (Throwable ignored) {}
    }

    /** Load the stored key, or generate and store a
     *  fresh pair on first use. Null on any failure;
     *  callers treat null as "the key road is
     *  closed" and say so plainly. */
    public static PrivilegeAdbKey loadOrCreate(Context ctx) {
        try {
            byte[] priv = readFile(ctx, PRIV_FILE);
            byte[] pub = readFile(ctx, PUB_FILE);
            KeyFactory kf = KeyFactory.getInstance("RSA");
            if (priv != null && pub != null) {
                return new PrivilegeAdbKey(
                    (RSAPrivateKey) kf.generatePrivate(
                        new PKCS8EncodedKeySpec(priv)),
                    (RSAPublicKey) kf.generatePublic(
                        new X509EncodedKeySpec(pub)));
            }
            KeyPairGenerator gen = KeyPairGenerator.getInstance("RSA");
            gen.initialize(2048);
            KeyPair pair = gen.generateKeyPair();
            writeFile(ctx, PRIV_FILE, pair.getPrivate().getEncoded());
            writeFile(ctx, PUB_FILE, pair.getPublic().getEncoded());
            return new PrivilegeAdbKey(
                (RSAPrivateKey) pair.getPrivate(),
                (RSAPublicKey) pair.getPublic());
        } catch (Exception e) {
            return null;
        }
    }

    private static byte[] readFile(Context ctx, String name) {
        try {
            FileInputStream in = ctx.openFileInput(name);
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            in.close();
            return out.toByteArray();
        } catch (Exception e) {
            return null;
        }
    }

    private static void writeFile(Context ctx, String name, byte[] data)
            throws Exception {
        FileOutputStream out = ctx.openFileOutput(name, Context.MODE_PRIVATE);
        out.write(data);
        out.close();
    }

    /**
     * The public key in the Android ADB wire format:
     * the RSAPublicKey struct (word count, n0inv,
     * modulus, rr, exponent, all little endian)
     * base64 encoded. This is the payload the
     * pairing PeerInfo carries and the AUTH public
     * key answer sends.
     */
    public byte[] adbPublicKeyBytes() {
        BigInteger modulus = publicKey.getModulus();
        BigInteger exponent = publicKey.getPublicExponent();
        BigInteger two32 = BigInteger.ONE.shiftLeft(32);
        BigInteger n0 = modulus.mod(two32);
        BigInteger n0inv = n0.modInverse(two32).negate().mod(two32);
        BigInteger r = BigInteger.ONE.shiftLeft(32 * MODULUS_WORDS);
        BigInteger rr = r.multiply(r).mod(modulus);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        putLe32(out, MODULUS_WORDS);
        putLe32(out, n0inv.longValue());
        putLeBytes(out, modulus, MODULUS_BYTES);
        putLeBytes(out, rr, MODULUS_BYTES);
        putLe32(out, exponent.longValue());
        String b64 = Base64.encodeToString(
            out.toByteArray(), Base64.NO_WRAP);
        return b64.getBytes(java.nio.charset.StandardCharsets.UTF_8);
    }

    private static void putLe32(ByteArrayOutputStream out, long v) {
        out.write((int) (v & 0xff));
        out.write((int) ((v >> 8) & 0xff));
        out.write((int) ((v >> 16) & 0xff));
        out.write((int) ((v >> 24) & 0xff));
    }

    private static void putLeBytes(ByteArrayOutputStream out,
                                   BigInteger v, int len) {
        byte[] be = v.toByteArray();
        byte[] le = new byte[len];
        for (int i = 0; i < be.length && i < len; i++) {
            le[i] = be[be.length - 1 - i];
        }
        out.write(le, 0, le.length);
    }

    /** Sign one AUTH token the way adbd expects:
     *  RSASSA PKCS1 v1.5 with SHA-1 over the token. */
    public byte[] signToken(byte[] token) {
        try {
            Signature sig = Signature.getInstance("SHA1withRSA");
            sig.initSign(privateKey);
            sig.update(token);
            return sig.sign();
        } catch (Exception e) {
            return null;
        }
    }

    /** A self-signed certificate for this key, for
     *  the pairing and connect TLS sessions. Trust
     *  on those sessions comes from the pairing
     *  code and the key itself, never from the
     *  certificate chain, so the certificate only
     *  needs to be well formed. */
    public X509Certificate selfSignedCertificate() {
        try {
            byte[] tbs = buildTbsCertificate();
            Signature sig = Signature.getInstance("SHA256withRSA");
            sig.initSign(privateKey);
            sig.update(tbs);
            byte[] signature = sig.sign();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            List<byte[]> parts = new ArrayList<byte[]>();
            parts.add(tbs);
            parts.add(derAlgIdSha256Rsa());
            parts.add(derBitString(signature));
            byte[] body = concat(parts);
            writeDer(out, 0x30, body);
            final byte[] der = out.toByteArray();
            return new X509Certificate() {
                @Override public String toString() {
                    return "Alpha83 self-signed certificate";
                }
                @Override public byte[] getEncoded() { return der.clone(); }
                @Override public void verify(java.security.PublicKey key)
                        throws CertificateException {}
                @Override public void verify(java.security.PublicKey key,
                        String sigProvider) throws CertificateException {}
                @Override public int getVersion() { return 3; }
                @Override public BigInteger getSerialNumber() {
                    return BigInteger.ONE;
                }
                @Override public java.security.Principal getIssuerDN() {
                    return new SimplePrincipal("CN=Alpha83");
                }
                @Override public java.security.Principal getSubjectDN() {
                    return new SimplePrincipal("CN=Alpha83");
                }
                @Override public Date getNotBefore() {
                    return new Date(1577836800000L);
                }
                @Override public Date getNotAfter() {
                    return new Date(2051222400000L);
                }
                @Override public byte[] getTBSCertificate() {
                    return new byte[0];
                }
                @Override public byte[] getSignature() { return new byte[0]; }
                @Override public String getSigAlgName() {
                    return "SHA256withRSA";
                }
                @Override public String getSigAlgOID() {
                    return "1.2.840.113549.1.1.11";
                }
                @Override public byte[] getSigAlgParams() { return null; }
                @Override public boolean[] getIssuerUniqueID() { return null; }
                @Override public boolean[] getSubjectUniqueID() { return null; }
                @Override public boolean[] getKeyUsage() { return null; }
                @Override public int getBasicConstraints() { return -1; }
                @Override public void checkValidity() {}
                @Override public void checkValidity(Date date) {}
                @Override public boolean hasUnsupportedCriticalExtension() {
                    return false;
                }
                @Override public java.util.Set<String>
                        getCriticalExtensionOIDs() { return null; }
                @Override public java.util.Set<String>
                        getNonCriticalExtensionOIDs() { return null; }
                @Override public byte[] getExtensionValue(String oid) {
                    return null;
                }
                @Override public java.security.PublicKey getPublicKey() {
                    return publicKey;
                }
            };
        } catch (Exception e) {
            return null;
        }
    }

    private static final class SimplePrincipal
            implements java.security.Principal {
        private final String name;
        SimplePrincipal(String name) { this.name = name; }
        @Override public String getName() { return name; }
    }

    private byte[] buildTbsCertificate() throws Exception {
        List<byte[]> parts = new ArrayList<byte[]>();
        // Version [0] EXPLICIT 2 (v3).
        ByteArrayOutputStream version = new ByteArrayOutputStream();
        writeDer(version, 0x02, new byte[]{2});
        parts.add(derWrap(0xa0, version.toByteArray()));
        parts.add(derInteger(BigInteger.ONE));
        parts.add(derAlgIdSha256Rsa());
        parts.add(derNameAlpha83());
        // Validity: 2020-01-01 to 2035-01-01, UTCTime.
        List<byte[]> validity = new ArrayList<byte[]>();
        validity.add(derUtcTime("200101000000Z"));
        validity.add(derUtcTime("350101000000Z"));
        parts.add(derWrap(0x30, concat(validity)));
        parts.add(derNameAlpha83());
        parts.add(publicKey.getEncoded()); // SubjectPublicKeyInfo, already DER
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        writeDer(out, 0x30, concat(parts));
        return out.toByteArray();
    }

    private static byte[] derAlgIdSha256Rsa() throws Exception {
        // SEQ { OID 1.2.840.113549.1.1.11, NULL }
        ByteArrayOutputStream body = new ByteArrayOutputStream();
        writeDer(body, 0x06, new byte[]{
            0x2a, (byte) 0x86, 0x48, (byte) 0x86, (byte) 0xf7, 0x0d,
            0x01, 0x01, 0x0b});
        writeDer(body, 0x05, new byte[0]);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        writeDer(out, 0x30, body.toByteArray());
        return out.toByteArray();
    }

    private static byte[] derNameAlpha83() throws Exception {
        // SEQ { SET { SEQ { OID 2.5.4.3, UTF8String "Alpha83" } } }
        ByteArrayOutputStream atv = new ByteArrayOutputStream();
        writeDer(atv, 0x06, new byte[]{0x55, 0x04, 0x03});
        writeDer(atv, 0x0c,
            "Alpha83".getBytes(java.nio.charset.StandardCharsets.UTF_8));
        ByteArrayOutputStream rdn = new ByteArrayOutputStream();
        writeDer(rdn, 0x30, atv.toByteArray());
        ByteArrayOutputStream set = new ByteArrayOutputStream();
        writeDer(set, 0x31, rdn.toByteArray());
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        writeDer(out, 0x30, set.toByteArray());
        return out.toByteArray();
    }

    private static byte[] derInteger(BigInteger v) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        writeDer(out, 0x02, v.toByteArray());
        return out.toByteArray();
    }

    private static byte[] derUtcTime(String text) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        writeDer(out, 0x17,
            text.getBytes(java.nio.charset.StandardCharsets.US_ASCII));
        return out.toByteArray();
    }

    private static byte[] derBitString(byte[] data) throws Exception {
        byte[] body = new byte[data.length + 1];
        body[0] = 0;
        System.arraycopy(data, 0, body, 1, data.length);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        writeDer(out, 0x03, body);
        return out.toByteArray();
    }

    private static byte[] derWrap(int tag, byte[] body) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        writeDer(out, tag, body);
        return out.toByteArray();
    }

    private static byte[] concat(List<byte[]> parts) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (byte[] part : parts) out.write(part, 0, part.length);
        return out.toByteArray();
    }

    private static void writeDer(ByteArrayOutputStream out, int tag,
                                 byte[] body) {
        out.write(tag);
        int len = body.length;
        if (len < 128) {
            out.write(len);
        } else if (len < 256) {
            out.write(0x81);
            out.write(len);
        } else {
            out.write(0x82);
            out.write((len >> 8) & 0xff);
            out.write(len & 0xff);
        }
        out.write(body, 0, body.length);
    }

    /** Key managers presenting this key's
     *  certificate on TLS sessions. */
    public KeyManager[] keyManagers() {
        final X509Certificate cert = selfSignedCertificate();
        X509KeyManager km = new X509KeyManager() {
            @Override public String[] getClientAliases(String keyType,
                    java.security.Principal[] issuers) {
                return new String[]{"alpha83"};
            }
            @Override public String chooseClientAlias(String[] keyType,
                    java.security.Principal[] issuers, java.net.Socket socket) {
                return "alpha83";
            }
            @Override public String[] getServerAliases(String keyType,
                    java.security.Principal[] issuers) {
                return new String[]{"alpha83"};
            }
            @Override public String chooseServerAlias(String keyType,
                    java.security.Principal[] issuers, java.net.Socket socket) {
                return "alpha83";
            }
            @Override public X509Certificate[] getCertificateChain(
                    String alias) {
                return cert == null
                    ? new X509Certificate[0]
                    : new X509Certificate[]{cert};
            }
            @Override public java.security.PrivateKey getPrivateKey(
                    String alias) {
                return privateKey;
            }
        };
        return new KeyManager[]{km};
    }

    /** The trust manager for the pairing and
     *  connect sessions: the phone is this same
     *  device and trust comes from the pairing code
     *  and the authorized key, so certificates are
     *  not chained to any authority. */
    public static TrustManager[] trustingThisPhone() {
        X509TrustManager tm = new X509TrustManager() {
            @Override public void checkClientTrusted(
                    X509Certificate[] chain, String authType)
                    throws CertificateException {}
            @Override public void checkServerTrusted(
                    X509Certificate[] chain, String authType)
                    throws CertificateException {}
            @Override public X509Certificate[] getAcceptedIssuers() {
                return new X509Certificate[0];
            }
        };
        return new TrustManager[]{tm};
    }

    /** A short fingerprint of the public key for
     *  display. Not a secret; the private key never
     *  renders anywhere. */
    public String publicFingerprint() {
        try {
            byte[] hash = MessageDigest.getInstance("SHA-256")
                .digest(publicKey.getEncoded());
            StringBuilder sb = new StringBuilder();
            for (int i = 0; i < 8; i++) {
                if (i > 0) sb.append(':');
                sb.append(String.format("%02x", hash[i] & 0xff));
            }
            return sb.toString();
        } catch (Exception e) {
            return "";
        }
    }
}
