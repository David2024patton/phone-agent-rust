package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;

import org.json.JSONObject;

/**
 * The restore step's door into the backup and restore
 * path (KG42's join with KG41, release 0.36.97).
 *
 * This is a door, not a second restore implementation:
 * the restore step records the file the user picked
 * here as a pending restore request (kind, content
 * uri, display name), takes the persistable read grant
 * on the uri at pick time so the file stays reachable,
 * and nothing else. Nothing is read out of the picked
 * file and nothing in the app changes until the restore
 * engine consumes the pending request.
 *
 * THE JOIN, for the 0.36.97 landing finisher: when the
 * backup and restore release lands, its restore entry
 * reads pendingJson (kinds "chats" and "settings"),
 * applies each pending pick through its real restore
 * path, and calls clearPending for the kind it applied.
 * The restore step's cards then flip from the pending
 * wording to the real restore sheets, and the summary
 * chip switches from the picked wording to the restored
 * counts. Until that wiring lands, the step says
 * plainly that the file is being kept as the pending
 * restore, and no card shows a done check for a
 * restore that has not happened.
 */
public final class RestoreDoor {
    private RestoreDoor() {}

    public static final String KIND_CHATS = "chats";
    public static final String KIND_SETTINGS = "settings";

    private static final String PREFS = "restore_door";
    private static final String KEY_PREFIX = "pending_";

    private static void diag(String msg) {
        try { Core.nativeDiag("first-run: restore door: " + msg); }
        catch (Throwable ignored) {}
    }

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    /** Record one picked backup file as the pending
     *  restore for its kind, holding the persistable
     *  read grant so the engine can still open it when
     *  it lands. */
    public static void recordPick(Context ctx, String kind, Uri uri,
                                  String displayName) {
        try {
            ctx.getContentResolver().takePersistableUriPermission(uri,
                android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION);
        } catch (Throwable t) {
            diag("persistable grant failed for the " + kind
                + " pick (" + t + "); the pick is still recorded");
        }
        JSONObject o = new JSONObject();
        try {
            o.put("kind", kind);
            o.put("uri", uri.toString());
            o.put("name", displayName == null ? "" : displayName);
            o.put("pickedAtMs", System.currentTimeMillis());
        } catch (Throwable t) {
            diag("pending record build failed (" + t + ")");
            return;
        }
        prefs(ctx).edit().putString(KEY_PREFIX + kind, o.toString()).apply();
        diag("pending " + kind + " restore recorded");
        try { Core.nativePulse("first_run_restore_picked"); }
        catch (Throwable ignored) {}
    }

    /** The pending restore for one kind, or null when
     *  none was picked. */
    public static JSONObject pending(Context ctx, String kind) {
        String raw = prefs(ctx).getString(KEY_PREFIX + kind, null);
        if (raw == null || raw.isEmpty()) return null;
        try { return new JSONObject(raw); }
        catch (Throwable t) {
            diag("pending " + kind + " record could not be read (" + t + ")");
            return null;
        }
    }

    /** Both pending restores in one document, the shape
     *  the 0.36.97 restore entry consumes:
     *  {chats:{...}|null, settings:{...}|null}. */
    public static String pendingJson(Context ctx) {
        JSONObject o = new JSONObject();
        try {
            JSONObject chats = pending(ctx, KIND_CHATS);
            JSONObject settings = pending(ctx, KIND_SETTINGS);
            o.put("chats", chats == null ? JSONObject.NULL : chats);
            o.put("settings", settings == null ? JSONObject.NULL : settings);
        } catch (Throwable t) {
            diag("pending document build failed (" + t + ")");
            return "{}";
        }
        return o.toString();
    }

    /** Drop the pending restore for one kind. The
     *  restore engine calls this for each kind it has
     *  applied; the flow itself never clears a pick. */
    public static void clearPending(Context ctx, String kind) {
        prefs(ctx).edit().remove(KEY_PREFIX + kind).apply();
        diag("pending " + kind + " restore cleared");
    }

    /** The display name of the pending pick for a kind,
     *  or null when none. */
    public static String pendingName(Context ctx, String kind) {
        JSONObject o = pending(ctx, kind);
        if (o == null) return null;
        String name = o.optString("name", "");
        return name.isEmpty() ? null : name;
    }
}
