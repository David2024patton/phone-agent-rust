package net.itak.phoneagent;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.util.concurrent.TimeUnit;

/**
 * The root shell road for privileged installs (NG35): runs one
 * command through `su`, the device's own root grant. Nothing
 * here asks for a grant the device has not already given: the
 * availability probe is `su -c id` and a device with no root,
 * or a root manager that denies this app, answers non-zero or
 * never answers, and both read as unavailable. The updater
 * only dispatches here when the picked install method asks
 * for Root, or when Automatic finds Shizuku not ready and
 * root already authorized.
 *
 * Nothing in this class throws; every failure is a ShellRun
 * or false.
 */
public final class RootShell {
    private RootShell() {}

    /** How long the availability probe may run. A root manager
     *  prompt the user ignores must not hang the updater. */
    private static final long PROBE_TIMEOUT_MS = 10_000L;

    /** True when `su -c id` runs and exits 0 on this device. */
    public static boolean isAvailable() {
        ShellRun r = run(new String[]{"su", "-c", "id"},
            PROBE_TIMEOUT_MS, 256);
        return r.exit == 0 && !r.timedOut;
    }

    /**
     * Runs one command through `su -c` with the joined command
     * line, waits up to timeoutMs, and captures output up to
     * maxOutputChars. A run past the timeout is destroyed and
     * reported timed out.
     */
    public static ShellRun run(String[] command, long timeoutMs,
                               int maxOutputChars) {
        if (command == null || command.length == 0) {
            return ShellRun.notStarted();
        }
        StringBuilder joined = new StringBuilder();
        for (int i = 0; i < command.length; i++) {
            if (i > 0) joined.append(' ');
            joined.append(command[i]);
        }
        Process proc = null;
        try {
            proc = new ProcessBuilder("su", "-c", joined.toString())
                .redirectErrorStream(true)
                .start();
            ByteArrayOutputStream sink = new ByteArrayOutputStream();
            Process running = proc;
            Thread drain = new Thread(() -> {
                try (InputStream in = running.getInputStream()) {
                    byte[] buf = new byte[4096];
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        synchronized (sink) {
                            if (sink.size() < maxOutputChars) {
                                sink.write(buf, 0, Math.min(n,
                                    maxOutputChars - sink.size()));
                            }
                        }
                    }
                } catch (Throwable ignored) {}
            });
            drain.setDaemon(true);
            drain.start();
            boolean done = proc.waitFor(timeoutMs,
                TimeUnit.MILLISECONDS);
            if (!done) {
                try { proc.destroy(); } catch (Throwable ignored) {}
                Core.nativeDiag("root shell: a command ran past "
                    + timeoutMs + " ms and was stopped");
                return new ShellRun(-1, true, sink.toString());
            }
            drain.join(1000);
            return new ShellRun(proc.exitValue(), false,
                sink.toString());
        } catch (Throwable t) {
            Core.nativeDiag("root shell: a command could not run ("
                + t.getClass().getSimpleName() + ")");
            if (proc != null) {
                try { proc.destroy(); } catch (Throwable ignored) {}
            }
            return ShellRun.notStarted();
        }
    }
}
