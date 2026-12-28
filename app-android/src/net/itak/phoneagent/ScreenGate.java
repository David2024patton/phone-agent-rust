package net.itak.phoneagent;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.PowerManager;

/**
 * The screen state seam (Phase 13 part one). An approval ask
 * must never be answered by voice while the screen is off:
 * spoken approval is not approval. MainActivity holds a tool
 * ask when the screen is off and shows it when the screen
 * comes back on, and this class is the whole mechanism: ask
 * whether the screen is interactive now, or run something
 * once when it turns on.
 */
public final class ScreenGate {
    private ScreenGate() {}

    /** True when the screen is on and interactive. A missing
     *  power service reads as not interactive, so an ask is
     *  held rather than shown blind. */
    public static boolean isInteractive(Context ctx) {
        try {
            PowerManager pm = (PowerManager)
                ctx.getSystemService(Context.POWER_SERVICE);
            return pm != null && pm.isInteractive();
        } catch (Throwable t) {
            Core.nativeDiag("screen gate: power state read failed: "
                + t.getClass().getSimpleName());
            return false;
        }
    }

    /**
     * Runs the action now when the screen is interactive.
     * Otherwise registers a one-shot receiver for the screen
     * coming on: the action runs once, on the main thread,
     * and the receiver unregisters itself. If registration
     * itself fails the action is dropped with a diag line;
     * the caller keeps its own state, so a dropped hold never
     * turns into an answer.
     */
    public static void whenScreenOn(final Context ctx,
                                    final Runnable action) {
        if (action == null) return;
        if (isInteractive(ctx)) {
            action.run();
            return;
        }
        final Context app = ctx.getApplicationContext();
        final BroadcastReceiver[] holder = new BroadcastReceiver[1];
        BroadcastReceiver receiver = new BroadcastReceiver() {
            @Override public void onReceive(Context c, Intent intent) {
                try {
                    app.unregisterReceiver(holder[0]);
                } catch (Throwable ignored) {}
                action.run();
            }
        };
        holder[0] = receiver;
        try {
            app.registerReceiver(receiver,
                new IntentFilter(Intent.ACTION_SCREEN_ON));
            Core.nativeDiag("screen gate: action held until the"
                + " screen turns on");
        } catch (Throwable t) {
            Core.nativeDiag("screen gate: hold registration failed: "
                + t.getClass().getSimpleName());
        }
    }
}
