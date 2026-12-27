package net.itak.phoneagent;

import android.content.Context;

/**
 * The settings surface text for the privilege bridge
 * (0.36.59): the measured level line, the transport
 * line, and the honest limit lines, built in one place
 * so the Hands settings surface (and any later surface)
 * shows the same words. The level is measured live
 * through Alpha83PrivilegeClient every time this is
 * built; nothing is cached or assumed.
 */
public final class PrivilegeStatus {
    private PrivilegeStatus() {}

    /** The full status block as one string with newlines,
     *  for surfaces that show plain text lines. */
    public static String statusText(Context ctx) {
        int uid = -1;
        boolean granted = false;
        try {
            uid = Alpha83PrivilegeClient.serverUid(ctx);
            granted = uid >= 0
                && Alpha83PrivilegeClient.checkPermission(ctx);
        } catch (Throwable ignored) {}
        PrivilegeLevel level = uid < 0
            ? PrivilegeLevel.NONE
            : PrivilegeLevel.fromUid(uid);
        StringBuilder sb = new StringBuilder();
        sb.append(level.userLine);
        if (uid >= 0) {
            sb.append("\nServer uid: ").append(uid)
                .append(granted
                    ? ". Alpha83 has permission for this server."
                    : ". Alpha83 does not have permission for"
                        + " this server.");
        }
        try {
            Core.nativeDiag("privilege bridge: status shown,"
                + " level " + level.name() + " uid " + uid
                + " permission " + granted);
        } catch (Throwable ignored) {}
        sb.append("\n").append(
            Alpha83PrivilegeStarter.REBOOT_LIMIT_LINE);
        sb.append("\n").append(
            Alpha83PrivilegeStarter.START_ROAD_LINE);
        return sb.toString();
    }

    /** Starts the local binder carriage so the seam can
     *  be exercised at app level, and returns the status
     *  text. The privileged road stays the app_process
     *  start; this never claims more than app level for
     *  the local carriage. */
    public static String ensureLocalCarriage(Context ctx) {
        try {
            android.content.Intent intent =
                new android.content.Intent(ctx,
                    Alpha83PrivilegeService.class);
            ctx.startService(intent);
        } catch (Throwable t) {
            try {
                Core.nativeDiag("privilege bridge: the local"
                    + " carriage could not start ("
                    + t.getClass().getSimpleName() + ")");
            } catch (Throwable ignored) {}
        }
        return statusText(ctx);
    }
}
