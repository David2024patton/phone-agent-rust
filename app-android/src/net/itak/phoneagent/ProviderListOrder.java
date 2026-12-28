package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONArray;

import java.util.ArrayList;
import java.util.List;

/**
 * The one persisted order of the Providers list (U4), the
 * shell half of the original's ProviderListPreferences. One
 * order covers every provider the list shows: the built-in
 * provider and the saved provider records. The order itself
 * is a JSON list of provider ids stored under one named key;
 * every decision about it (decode, apply, one move step, and
 * the caps) lives in the Rust core behind the
 * Core.nativeProviderOrder* seam, and this class only
 * persists the string and moves JSON across the seam. The
 * built-in provider's order id is its preset id, "harness".
 * Failures are written to the diagnostics channel in plain
 * words and the incoming order stands, never a throw.
 */
public final class ProviderListOrder {
    private ProviderListOrder() {}

    public static final String PREFS_FILE = "provider_list_order";

    /** The stored order: a JSON list of provider ids. */
    public static final String KEY_ORDER = "provider_order";

    /** The built-in provider's id in the order. */
    public static final String BUILT_IN_ID = "harness";

    /** Move directions, the original's two values. */
    public static final int MOVE_UP = -1;
    public static final int MOVE_DOWN = 1;

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE, Context.MODE_PRIVATE);
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** The stored order JSON, or an empty string when no
     *  order has been stored yet. */
    public static String storedOrderJson(Context ctx) {
        try {
            String v = prefs(ctx).getString(KEY_ORDER, null);
            return v == null ? "" : v;
        } catch (Exception e) {
            diag("provider list order: stored order read failed ("
                + e.getClass().getSimpleName()
                + "), using incoming order");
            return "";
        }
    }

    /**
     * The given provider ids in display order under the
     * stored order. On any seam failure the incoming order
     * stands unchanged.
     */
    public static List<String> orderedIds(Context ctx, List<String> ids) {
        List<String> out = new ArrayList<String>();
        if (ids == null) return out;
        out.addAll(ids);
        try {
            String json = Core.nativeProviderOrderApplyJson(
                idsJson(ids), storedOrderJson(ctx));
            List<String> ordered = parseIds(json);
            if (ordered.size() == out.size()
                    && ordered.containsAll(out)) {
                return ordered;
            }
            diag("provider list order: apply answer did not "
                + "match the id set, using incoming order");
            return out;
        } catch (Throwable t) {
            diag("provider list order: apply failed ("
                + t.getClass().getSimpleName()
                + "), using incoming order");
            return out;
        }
    }

    /**
     * One reorder step: asks the core for the new complete
     * order and persists it. Returns true when the stored
     * order changed. The visible ids are the ones the list
     * currently shows, in incoming order; the core sorts
     * them by the complete order before picking the
     * neighbor, exactly like the original.
     */
    public static boolean move(Context ctx, List<String> availableIds,
                               List<String> visibleIds, String id,
                               int direction) {
        if (id == null || id.isEmpty() || availableIds == null
                || visibleIds == null) {
            diag("provider list order: move refused, an input "
                + "is missing");
            return false;
        }
        try {
            String before = storedOrderJson(ctx);
            String after = Core.nativeProviderOrderMoveJson(
                before, idsJson(availableIds), idsJson(visibleIds),
                id, direction);
            if (after == null || after.isEmpty()
                    || after.equals(before)) {
                return false;
            }
            prefs(ctx).edit().putString(KEY_ORDER, after).apply();
            diag("provider list order: provider moved "
                + (direction == MOVE_UP ? "up" : "down"));
            try {
                Core.nativePulse("provider_order_moved");
            } catch (Throwable ignored) {}
            return true;
        } catch (Throwable t) {
            diag("provider list order: move failed ("
                + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    /** One id list as a JSON array string. */
    private static String idsJson(List<String> ids) {
        JSONArray arr = new JSONArray();
        for (String id : ids) {
            arr.put(id == null ? "" : id);
        }
        return arr.toString();
    }

    /** A JSON array string back into an id list; bad input
     *  reads as an empty list. */
    private static List<String> parseIds(String json) {
        List<String> out = new ArrayList<String>();
        if (json == null || json.isEmpty()) return out;
        try {
            JSONArray arr = new JSONArray(json);
            for (int i = 0; i < arr.length(); i++) {
                out.add(arr.optString(i, ""));
            }
        } catch (Exception e) {
            diag("provider list order: answer parse failed ("
                + e.getClass().getSimpleName() + ")");
            out.clear();
        }
        return out;
    }
}
