package net.itak.phoneagent;

import android.os.Binder;
import android.os.Parcel;
import android.os.Process;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.util.concurrent.TimeUnit;

/**
 * The server side of Alpha83's privilege interface
 * (0.36.59): a plain Binder living in the privileged
 * server process. It answers ping, getUid, and
 * checkPermission, and runs exec and input commands as
 * the server process itself, so they carry the server's
 * uid, whatever level that uid turns out to be.
 *
 * Access rule: exec and input run only for a caller
 * whose uid is the app's own uid (handed to the binder
 * at creation, read from the package manager by the
 * server entry), or for shell, system, or root callers
 * during setup. Any other caller gets a refusal code,
 * and the refusal is written to diag by the server
 * entry's diag road where one exists.
 *
 * The numeric limits mirror the named settings
 * privilege_command_timeout_ms and
 * privilege_max_output_chars in core/01-config.
 */
public final class Alpha83PrivilegeBinder extends Binder {

    /** Longest one privileged command may run. */
    public static final long COMMAND_TIMEOUT_MS = 30_000L;

    /** Cap on output one privileged command returns. */
    public static final int MAX_OUTPUT_CHARS = 4000;

    /** Reply code for a caller the binder refuses. */
    public static final int EXIT_REFUSED = -2;

    private final int appUid;
    private final String token;

    /**
     * @param appUid uid of net.itak.phoneagent, or -1 when
     *               it could not be read (then only shell,
     *               system, and root callers may run
     *               commands, and checkPermission answers
     *               not granted)
     * @param token  the start token from the starter, kept
     *               for diag correlation only
     */
    public Alpha83PrivilegeBinder(int appUid, String token) {
        this.appUid = appUid;
        this.token = token == null ? "" : token;
        attachInterface(null, IAlpha83Privilege.DESCRIPTOR);
    }

    /** The start token this server was started with. */
    public String token() {
        return token;
    }

    private boolean callerAllowed() {
        int uid = Binder.getCallingUid();
        if (uid == 0 || uid == 1000 || uid == 2000) return true;
        return appUid >= 0 && uid == appUid;
    }

    @Override
    protected boolean onTransact(int code, Parcel data,
                                 Parcel reply, int flags) {
        try {
            data.enforceInterface(IAlpha83Privilege.DESCRIPTOR);
        } catch (Throwable t) {
            return false;
        }
        try {
            switch (code) {
                case IAlpha83Privilege.TX_PING: {
                    reply.writeNoException();
                    reply.writeInt(1);
                    return true;
                }
                case IAlpha83Privilege.TX_GET_UID: {
                    reply.writeNoException();
                    reply.writeInt(Process.myUid());
                    return true;
                }
                case IAlpha83Privilege.TX_CHECK_PERMISSION: {
                    String pkg = data.readString();
                    boolean granted = callerAllowed()
                        && IAlpha83Privilege.PACKAGE.equals(pkg);
                    reply.writeNoException();
                    reply.writeInt(granted ? 1 : 0);
                    return true;
                }
                case IAlpha83Privilege.TX_EXEC: {
                    String[] command = data.createStringArray();
                    if (!callerAllowed() || command == null
                            || command.length == 0) {
                        reply.writeNoException();
                        reply.writeInt(EXIT_REFUSED);
                        reply.writeString("");
                        return true;
                    }
                    ShellRun run = run(command);
                    reply.writeNoException();
                    reply.writeInt(run.exit);
                    reply.writeString(run.output);
                    return true;
                }
                case IAlpha83Privilege.TX_INPUT: {
                    String[] words = data.createStringArray();
                    if (!callerAllowed() || words == null
                            || words.length == 0) {
                        reply.writeNoException();
                        reply.writeInt(EXIT_REFUSED);
                        return true;
                    }
                    String[] command =
                        new String[words.length + 1];
                    command[0] = "input";
                    System.arraycopy(words, 0, command, 1,
                        words.length);
                    ShellRun run = run(command);
                    reply.writeNoException();
                    reply.writeInt(run.exit);
                    return true;
                }
                default:
                    return super.onTransact(code, data, reply,
                        flags);
            }
        } catch (Throwable t) {
            return false;
        }
    }

    /** Runs one command as this process and captures its
     *  output, capped. A run past the timeout is destroyed
     *  and reported with exit -1 and timedOut set. */
    static ShellRun run(String[] command) {
        java.lang.Process proc = null;
        try {
            proc = new ProcessBuilder(command)
                .redirectErrorStream(true)
                .start();
            ByteArrayOutputStream sink =
                new ByteArrayOutputStream();
            java.lang.Process running = proc;
            Thread drain = new Thread(() -> {
                try (InputStream in = running.getInputStream()) {
                    byte[] buf = new byte[4096];
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        synchronized (sink) {
                            if (sink.size() < MAX_OUTPUT_CHARS) {
                                sink.write(buf, 0, Math.min(n,
                                    MAX_OUTPUT_CHARS
                                        - sink.size()));
                            }
                        }
                    }
                } catch (Throwable ignored) {}
            });
            drain.setDaemon(true);
            drain.start();
            boolean done = proc.waitFor(COMMAND_TIMEOUT_MS,
                TimeUnit.MILLISECONDS);
            if (!done) {
                try { proc.destroy(); } catch (Throwable ignored) {}
                return new ShellRun(-1, true, sink.toString());
            }
            drain.join(1000);
            return new ShellRun(proc.exitValue(), false,
                sink.toString());
        } catch (Throwable t) {
            if (proc != null) {
                try { proc.destroy(); } catch (Throwable ignored) {}
            }
            return ShellRun.notStarted();
        }
    }
}
