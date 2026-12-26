package net.itak.phoneagent;

import java.io.EOFException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.reflect.Method;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.util.Arrays;

import javax.crypto.Cipher;
import javax.crypto.Mac;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.SecretKeySpec;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLParameters;
import javax.net.ssl.SSLSocket;

/**
 * The pairing step's platform half: pair Alpha83's
 * ADB key with the phone's own wireless debugging,
 * from inside Alpha83, following the road the
 * Shizuku manager uses on Android 11 and later.
 *
 * The exchange, from the public AOSP protocol
 * record (pairing_connection and pairing_auth):
 * 1. A TLS 1.3 session to the pairing port the
 *    system's pair screen shows, ALPN "adb", our
 *    self-signed certificate presented. Trust comes
 *    from the pairing code, not the certificate.
 * 2. 64 bytes of TLS keying material exported
 *    under the label "adb-label" (with its NUL);
 *    the SPAKE2 password is the pairing code bytes
 *    followed by that material, so the exchange is
 *    bound to this TLS session.
 * 3. SPAKE2 messages exchanged in 6-byte framed
 *    packets (version 1, type, big endian length):
 *    type 0 carries the 32-byte SPAKE2 message.
 * 4. The shared key seeds HKDF-SHA256 (info
 *    "adb pairing_auth aes-128-gcm key", 16 bytes);
 *    type 1 packets then carry the 8192-byte
 *    PeerInfo, AES-128-GCM encrypted with a nonce
 *    whose first 8 bytes are a little endian
 *    message counter starting at 0. Our PeerInfo
 *    carries our ADB public key; the phone's reply,
 *    decrypted, is what proves the pairing landed.
 *
 * The pairing code is a credential: it arrives as a
 * char array, is used to build the password bytes,
 * and both are wiped before this class returns. It
 * is never logged, never put in a diagnostic line,
 * and the result of a pairing attempt is a plain
 * success flag plus a reason word with no values.
 */
public final class PrivilegePairing {

    /** Why a pairing attempt ended, as a word. The
     *  words carry no values and no code. */
    public static final class Result {
        public final boolean paired;
        public final String reasonWord;
        Result(boolean paired, String reasonWord) {
            this.paired = paired;
            this.reasonWord = reasonWord;
        }
    }

    private static final int PACKET_VERSION = 1;
    private static final int TYPE_SPAKE2_MSG = 0;
    private static final int TYPE_PEER_INFO = 1;
    private static final int PEER_INFO_SIZE = 8192;
    private static final int PEER_TYPE_RSA_KEY = 0;
    private static final int EXPORT_LENGTH = 64;
    private static final String EXPORT_LABEL = "adb-label\u0000";
    private static final byte[] HKDF_INFO =
        "adb pairing_auth aes-128-gcm key".getBytes(
            java.nio.charset.StandardCharsets.US_ASCII);

    private PrivilegePairing() {}

    /**
     * Run one pairing attempt. The code array is
     * wiped before returning, whatever happens.
     */
    public static Result pair(PrivilegeAdbKey key, int pairingPort,
                              char[] code, int timeoutMs) {
        byte[] password = null;
        try {
            if (key == null) return new Result(false, "no_key");
            if (pairingPort <= 0 || pairingPort > 65535) {
                return new Result(false, "bad_port");
            }
            Socket plain = new Socket();
            try {
                plain.setSoTimeout(timeoutMs);
                plain.connect(new InetSocketAddress("127.0.0.1",
                    pairingPort), timeoutMs);
                SSLContext ctx = SSLContext.getInstance("TLS");
                ctx.init(key.keyManagers(),
                    PrivilegeAdbKey.trustingThisPhone(), null);
                SSLSocket tls = (SSLSocket) ctx.getSocketFactory()
                    .createSocket(plain, "127.0.0.1", pairingPort, false);
                try {
                    tls.setUseClientMode(true);
                    try {
                        tls.setEnabledProtocols(
                            new String[]{"TLSv1.3"});
                    } catch (Exception ignored) {}
                    try {
                        SSLParameters params = tls.getSSLParameters();
                        params.setApplicationProtocols(
                            new String[]{"adb"});
                        tls.setSSLParameters(params);
                    } catch (Exception ignored) {}
                    tls.startHandshake();

                    byte[] material = exportKeyingMaterial(tls);
                    if (material == null) {
                        return new Result(false, "exporter_unavailable");
                    }
                    byte[] codeBytes = new String(code).getBytes(
                        java.nio.charset.StandardCharsets.UTF_8);
                    password = new byte[codeBytes.length + material.length];
                    System.arraycopy(codeBytes, 0, password, 0,
                        codeBytes.length);
                    System.arraycopy(material, 0, password,
                        codeBytes.length, material.length);
                    Arrays.fill(codeBytes, (byte) 0);
                    Arrays.fill(material, (byte) 0);

                    PrivilegeSpake2 spake = new PrivilegeSpake2(password);
                    OutputStream out = tls.getOutputStream();
                    InputStream in = tls.getInputStream();
                    writePacket(out, TYPE_SPAKE2_MSG,
                        spake.outboundMessage());
                    Packet peerMsg = readPacket(in);
                    if (peerMsg == null
                            || peerMsg.type != TYPE_SPAKE2_MSG
                            || peerMsg.payload.length != 32) {
                        return new Result(false, "bad_spake_reply");
                    }
                    byte[] shared = spake.processPeerMessage(
                        peerMsg.payload);
                    if (shared == null) {
                        return new Result(false, "spake_failed");
                    }
                    byte[] aesKey = hkdfSha256(shared, HKDF_INFO, 16);
                    Arrays.fill(shared, (byte) 0);

                    byte[] peerInfo = new byte[PEER_INFO_SIZE];
                    peerInfo[0] = (byte) PEER_TYPE_RSA_KEY;
                    byte[] pub = key.adbPublicKeyBytes();
                    System.arraycopy(pub, 0, peerInfo, 1,
                        Math.min(pub.length, PEER_INFO_SIZE - 1));
                    byte[] sealed = aesGcm(aesKey, 0L, peerInfo, true);
                    writePacket(out, TYPE_PEER_INFO, sealed);
                    Packet reply = readPacket(in);
                    if (reply == null || reply.type != TYPE_PEER_INFO) {
                        return new Result(false, "bad_peer_reply");
                    }
                    byte[] opened = aesGcm(aesKey, 0L,
                        reply.payload, false);
                    if (opened == null || opened.length != PEER_INFO_SIZE) {
                        return new Result(false, "peer_reply_unreadable");
                    }
                    return new Result(true, "paired");
                } finally {
                    try { tls.close(); } catch (Exception ignored) {}
                }
            } finally {
                try { plain.close(); } catch (Exception ignored) {}
            }
        } catch (Exception e) {
            return new Result(false,
                "exchange_failed_" + e.getClass().getSimpleName());
        } finally {
            if (password != null) Arrays.fill(password, (byte) 0);
            if (code != null) Arrays.fill(code, '\0');
        }
    }

    /** Export the TLS keying material through
     *  Conscrypt, the platform TLS provider, by
     *  reflection: the public Java API has no
     *  exporter, and Conscrypt's own class carries
     *  it under both its library name and its
     *  platform name. Null when neither answers. */
    private static byte[] exportKeyingMaterial(SSLSocket socket) {
        String[] classNames = {
            "org.conscrypt.Conscrypt",
            "com.android.org.conscrypt.Conscrypt",
        };
        for (String className : classNames) {
            try {
                Class<?> cls = Class.forName(className);
                Method m = cls.getMethod("exportKeyingMaterial",
                    SSLSocket.class, String.class, byte[].class,
                    int.class);
                Object out = m.invoke(null, socket, EXPORT_LABEL,
                    null, EXPORT_LENGTH);
                if (out instanceof byte[]
                        && ((byte[]) out).length == EXPORT_LENGTH) {
                    return (byte[]) out;
                }
            } catch (Exception ignored) {}
        }
        return null;
    }

    private static final class Packet {
        final int type;
        final byte[] payload;
        Packet(int type, byte[] payload) {
            this.type = type;
            this.payload = payload;
        }
    }

    private static void writePacket(OutputStream out, int type,
                                    byte[] payload) throws Exception {
        byte[] header = new byte[6];
        header[0] = (byte) PACKET_VERSION;
        header[1] = (byte) type;
        header[2] = (byte) (payload.length >> 24);
        header[3] = (byte) (payload.length >> 16);
        header[4] = (byte) (payload.length >> 8);
        header[5] = (byte) payload.length;
        out.write(header);
        out.write(payload);
        out.flush();
    }

    private static Packet readPacket(InputStream in) throws Exception {
        byte[] header = readFully(in, 6);
        if (header == null) return null;
        if ((header[0] & 0xff) != PACKET_VERSION) return null;
        int type = header[1] & 0xff;
        int len = ((header[2] & 0xff) << 24) | ((header[3] & 0xff) << 16)
            | ((header[4] & 0xff) << 8) | (header[5] & 0xff);
        if (len < 0 || len > PEER_INFO_SIZE * 2) return null;
        byte[] payload = readFully(in, len);
        if (payload == null) return null;
        return new Packet(type, payload);
    }

    private static byte[] readFully(InputStream in, int len)
            throws Exception {
        byte[] buf = new byte[len];
        int read = 0;
        while (read < len) {
            int n = in.read(buf, read, len - read);
            if (n < 0) throw new EOFException("pairing stream closed");
            read += n;
        }
        return buf;
    }

    /** HKDF-SHA256 with a null salt (a zero salt of
     *  hash length), per RFC 5869. */
    static byte[] hkdfSha256(byte[] ikm, byte[] info, int length)
            throws Exception {
        Mac mac = Mac.getInstance("HmacSHA256");
        byte[] salt = new byte[32];
        mac.init(new SecretKeySpec(salt, "HmacSHA256"));
        byte[] prk = mac.doFinal(ikm);
        ByteSink out = new ByteSink();
        byte[] t = new byte[0];
        int counter = 1;
        while (out.size() < length) {
            mac.init(new SecretKeySpec(prk, "HmacSHA256"));
            mac.update(t);
            mac.update(info);
            mac.update((byte) counter);
            t = mac.doFinal();
            out.write(t);
            counter++;
        }
        byte[] result = out.bytes();
        return Arrays.copyOf(result, length);
    }

    private static final class ByteSink {
        private byte[] buf = new byte[64];
        private int size;
        void write(byte[] data) {
            if (size + data.length > buf.length) {
                buf = Arrays.copyOf(buf, (size + data.length) * 2);
            }
            System.arraycopy(data, 0, buf, size, data.length);
            size += data.length;
        }
        int size() { return size; }
        byte[] bytes() { return Arrays.copyOf(buf, size); }
    }

    /** AES-128-GCM with the protocol nonce: 12
     *  bytes, the first 8 the little endian message
     *  counter. Null on any failure. */
    private static byte[] aesGcm(byte[] key, long counter, byte[] data,
                                 boolean encrypt) {
        try {
            byte[] nonce = new byte[12];
            for (int i = 0; i < 8; i++) {
                nonce[i] = (byte) (counter >> (8 * i));
            }
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(encrypt ? Cipher.ENCRYPT_MODE : Cipher.DECRYPT_MODE,
                new SecretKeySpec(key, "AES"),
                new GCMParameterSpec(128, nonce));
            return cipher.doFinal(data);
        } catch (Exception e) {
            return null;
        }
    }
}
