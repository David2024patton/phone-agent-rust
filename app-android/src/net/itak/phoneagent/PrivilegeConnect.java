package net.itak.phoneagent;

import java.io.EOFException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;

import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;

/**
 * The connect step's platform half: an ADB wire
 * client to the phone's own wireless debugging,
 * used to run one shell command (the starter) on
 * the shell channel.
 *
 * The exchange, from the public ADB protocol
 * record: a CNXN handshake on the plain socket,
 * the A_STLS upgrade to TLS 1.3 with our ADB key's
 * certificate, a second CNXN inside TLS, the AUTH
 * answer (sign the token with our key; the pairing
 * is what made adbd trust that key), then OPEN a
 * shell stream, run the command, and collect its
 * output until CLSE.
 *
 * The framing constants and checksum are the ones
 * the core's connect module (core/29-privilege-
 * bridge, flow/connect.rs) pins in its tests; this
 * class is the socket that speaks them. Output is
 * capped and never logged here: the caller decides
 * what a line may say, and diagnostics get reason
 * words only.
 */
public final class PrivilegeConnect {

    public static final class Result {
        public final boolean ok;
        public final String outputTail;
        public final String reasonWord;
        Result(boolean ok, String outputTail, String reasonWord) {
            this.ok = ok;
            this.outputTail = outputTail;
            this.reasonWord = reasonWord;
        }
    }

    private static final int A_CNXN = 0x4e584e43;
    private static final int A_STLS = 0x534c5453;
    private static final int A_AUTH = 0x48545541;
    private static final int A_OPEN = 0x4e45504f;
    private static final int A_OKAY = 0x59414b4f;
    private static final int A_WRTE = 0x45545257;
    private static final int A_CLSE = 0x45534c43;

    private static final int ADB_VERSION = 0x01000000;
    private static final int ADB_MAX_DATA = 1024 * 1024;
    private static final int AUTH_TOKEN = 1;
    private static final int AUTH_SIGNATURE = 2;
    private static final int AUTH_RSAPUBLICKEY = 3;
    private static final int OUTPUT_CAP = 8192;

    private PrivilegeConnect() {}

    private static final class Msg {
        int command, arg0, arg1;
        byte[] data = new byte[0];
    }

    /** Run one shell command on the shell channel
     *  and collect what it prints. */
    public static Result runShell(PrivilegeAdbKey key, int port,
                                  String commandLine, int timeoutMs) {
        return runDestination(key, port, "shell:" + commandLine,
            timeoutMs);
    }

    /** Open one named ADB service destination and
     *  collect what it prints (0.36.127: the tcpip
     *  fixed-port switch rides this, destination
     *  "tcpip:NNNN"). The exchange is the shell
     *  channel's own; only the destination differs. */
    public static Result runService(PrivilegeAdbKey key, int port,
                                    String destination,
                                    int timeoutMs) {
        return runDestination(key, port, destination, timeoutMs);
    }

    /** One authenticated session to this phone's
     *  adbd, opening the given destination. */
    public static Result runDestination(PrivilegeAdbKey key, int port,
                                        String destination,
                                        int timeoutMs) {
        StringBuilder output = new StringBuilder();
        try {
            if (key == null) return new Result(false, "", "no_key");
            Socket plain = new Socket();
            try {
                plain.setSoTimeout(timeoutMs);
                plain.connect(new InetSocketAddress("127.0.0.1", port),
                    timeoutMs);
                InputStream in = plain.getInputStream();
                OutputStream out = plain.getOutputStream();
                send(out, A_CNXN, ADB_VERSION, ADB_MAX_DATA,
                    bannerBytes());
                Msg first = read(in);
                if (first == null) {
                    return new Result(false, "", "no_handshake");
                }
                if (first.command == A_STLS) {
                    SSLContext ctx = SSLContext.getInstance("TLS");
                    ctx.init(key.keyManagers(),
                        PrivilegeAdbKey.trustingThisPhone(), null);
                    SSLSocket tls = (SSLSocket) ctx.getSocketFactory()
                        .createSocket(plain, "127.0.0.1", port, false);
                    try {
                        tls.setUseClientMode(true);
                        try {
                            tls.setEnabledProtocols(
                                new String[]{"TLSv1.3"});
                        } catch (Exception ignored) {}
                        tls.startHandshake();
                        in = tls.getInputStream();
                        out = tls.getOutputStream();
                        send(out, A_CNXN, ADB_VERSION, ADB_MAX_DATA,
                            bannerBytes());
                        return session(key, in, out, destination, output);
                    } finally {
                        try { tls.close(); } catch (Exception ignored) {}
                    }
                }
                return sessionWithFirst(key, first, in, out,
                    destination, output);
            } finally {
                try { plain.close(); } catch (Exception ignored) {}
            }
        } catch (Exception e) {
            return new Result(false, tail(output),
                "connect_failed_" + e.getClass().getSimpleName());
        }
    }

    private static Result session(PrivilegeAdbKey key, InputStream in,
                                  OutputStream out, String destination,
                                  StringBuilder output) throws Exception {
        Msg msg = read(in);
        if (msg == null) return new Result(false, "", "no_handshake");
        return sessionWithFirst(key, msg, in, out, destination, output);
    }

    /** From the first post-handshake message: answer
     *  AUTH until the device CNXN lands, then run
     *  the shell stream. */
    private static Result sessionWithFirst(PrivilegeAdbKey key, Msg msg,
                                           InputStream in, OutputStream out,
                                           String destination,
                                           StringBuilder output)
            throws Exception {
        boolean authed = false;
        int guard = 0;
        while (guard++ < 8) {
            if (msg.command == A_AUTH && msg.arg0 == AUTH_TOKEN) {
                byte[] signature = key.signToken(msg.data);
                if (signature != null && !authed) {
                    send(out, A_AUTH, AUTH_SIGNATURE, 0, signature);
                    authed = true;
                } else {
                    // The signature was not accepted:
                    // offer the public key, the
                    // standard fallback. Without a
                    // pairing behind it adbd will not
                    // authorize it, and the loop ends
                    // in the timeout or a close.
                    byte[] pub = key.adbPublicKeyBytes();
                    byte[] withNul = new byte[pub.length + 1];
                    System.arraycopy(pub, 0, withNul, 0, pub.length);
                    send(out, A_AUTH, AUTH_RSAPUBLICKEY, 0, withNul);
                }
            } else if (msg.command == A_CNXN) {
                break;
            } else if (msg.command == A_CLSE) {
                return new Result(false, tail(output), "closed_by_device");
            }
            msg = read(in);
            if (msg == null) return new Result(false, "", "stream_ended");
        }
        if (msg == null || msg.command != A_CNXN) {
            return new Result(false, tail(output), "auth_not_accepted");
        }
        // Open the destination stream.
        int localId = 1;
        byte[] dest = destination.getBytes(
            StandardCharsets.UTF_8);
        byte[] destNul = new byte[dest.length + 1];
        System.arraycopy(dest, 0, destNul, 0, dest.length);
        send(out, A_OPEN, localId, 0, destNul);
        int remoteId = 0;
        guard = 0;
        while (guard++ < 64) {
            Msg m = read(in);
            if (m == null) break;
            if (m.command == A_OKAY) {
                remoteId = m.arg0;
            } else if (m.command == A_WRTE) {
                if (output.length() < OUTPUT_CAP) {
                    output.append(new String(m.data,
                        StandardCharsets.UTF_8));
                }
                send(out, A_OKAY, localId, remoteId, new byte[0]);
            } else if (m.command == A_CLSE) {
                send(out, A_CLSE, localId, remoteId, new byte[0]);
                return new Result(true, tail(output), "ran");
            }
        }
        return new Result(false, tail(output), "stream_ended");
    }

    private static byte[] bannerBytes() {
        return "host::features=shell_v2,cmd\0".getBytes(
            StandardCharsets.UTF_8);
    }

    private static String tail(StringBuilder output) {
        String text = output.toString();
        if (text.length() > 512) {
            return text.substring(text.length() - 512);
        }
        return text;
    }

    private static void send(OutputStream out, int command, int arg0,
                             int arg1, byte[] data) throws Exception {
        byte[] header = new byte[24];
        putLe(header, 0, command);
        putLe(header, 4, arg0);
        putLe(header, 8, arg1);
        putLe(header, 12, data.length);
        int checksum = 0;
        for (byte b : data) checksum += b & 0xff;
        putLe(header, 16, checksum);
        putLe(header, 20, ~command);
        out.write(header);
        if (data.length > 0) out.write(data);
        out.flush();
    }

    private static Msg read(InputStream in) throws Exception {
        byte[] header = readFully(in, 24);
        if (header == null) return null;
        Msg msg = new Msg();
        msg.command = getLe(header, 0);
        msg.arg0 = getLe(header, 4);
        msg.arg1 = getLe(header, 8);
        int len = getLe(header, 12);
        int magic = getLe(header, 20);
        if (magic != ~msg.command) return null;
        if (len < 0 || len > ADB_MAX_DATA * 4) return null;
        msg.data = len == 0 ? new byte[0] : readFully(in, len);
        if (msg.data == null) return null;
        return msg;
    }

    private static byte[] readFully(InputStream in, int len)
            throws Exception {
        byte[] buf = new byte[len];
        int read = 0;
        while (read < len) {
            int n = in.read(buf, read, len - read);
            if (n < 0) {
                if (read == 0) return null;
                throw new EOFException("adb stream closed mid-message");
            }
            read += n;
        }
        return buf;
    }

    private static void putLe(byte[] buf, int off, int v) {
        buf[off] = (byte) v;
        buf[off + 1] = (byte) (v >> 8);
        buf[off + 2] = (byte) (v >> 16);
        buf[off + 3] = (byte) (v >> 24);
    }

    private static int getLe(byte[] buf, int off) {
        return (buf[off] & 0xff) | ((buf[off + 1] & 0xff) << 8)
            | ((buf[off + 2] & 0xff) << 16) | ((buf[off + 3] & 0xff) << 24);
    }
}
