package net.itak.phoneagent;

/**
 * One privileged shell run's outcome (NG35): the exit code,
 * whether the run hit its timeout and was stopped, and the
 * captured output, already capped by the runner. Shared by the
 * Shizuku road in ShizukuShim and the root road in RootShell,
 * so the install policy's success test reads one shape.
 */
public final class ShellRun {
    public final int exit;
    public final boolean timedOut;
    public final String output;

    public ShellRun(int exit, boolean timedOut, String output) {
        this.exit = exit;
        this.timedOut = timedOut;
        this.output = output == null ? "" : output;
    }

    /** A run that never started: exit -1, no output. */
    public static ShellRun notStarted() {
        return new ShellRun(-1, false, "");
    }
}
