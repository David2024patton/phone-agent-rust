package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import java.util.ArrayList;
import java.util.List;

/**
 * Named settings for the free shelf router: the master router
 * switch, one enable switch per shelf door, the user's shelf
 * order, and the identity of the door that served the last
 * switched turn (the warm door the next turn tries first). Every
 * key and default is a named constant here; no other file carries
 * a raw key or a raw default value.
 */
public final class RouterSettings {
    private RouterSettings() {}

    public static final String PREFS_FILE = "router_settings";

    public static final String KEY_ROUTER_ENABLED = "router_enabled";
    public static final String KEY_DOOR_ENABLED_PREFIX = "door_enabled_";
    public static final String KEY_SHELF_ORDER = "shelf_order";
    public static final String KEY_SERVING_ID = "serving_id";
    public static final String KEY_SERVING_MODEL = "serving_model";

    public static final boolean DEFAULT_ROUTER_ENABLED = true;
    public static final boolean DEFAULT_DOOR_ENABLED = true;
    public static final String DEFAULT_SERVING_ID = "";
    public static final String DEFAULT_SERVING_MODEL = "";

    /** Separator for the stored shelf order id list. */
    public static final String SHELF_ORDER_SEPARATOR = ",";

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE, Context.MODE_PRIVATE);
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** The master router switch: when off, no turn ever routes. */
    public static boolean routerEnabled(Context ctx) {
        try {
            return prefs(ctx).getBoolean(KEY_ROUTER_ENABLED,
                DEFAULT_ROUTER_ENABLED);
        } catch (Exception e) {
            diag("router settings: enabled read failed ("
                + e.getClass().getSimpleName() + "), using the default");
            return DEFAULT_ROUTER_ENABLED;
        }
    }

    public static void setRouterEnabled(Context ctx, boolean on) {
        try {
            prefs(ctx).edit()
                .putBoolean(KEY_ROUTER_ENABLED, on)
                .apply();
        } catch (Exception e) {
            diag("router settings: enabled save failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    /** One door's enable switch, keyed by provider record id. */
    public static boolean doorEnabled(Context ctx, String recordId) {
        if (recordId == null || recordId.isEmpty()) {
            return DEFAULT_DOOR_ENABLED;
        }
        try {
            return prefs(ctx).getBoolean(
                KEY_DOOR_ENABLED_PREFIX + recordId, DEFAULT_DOOR_ENABLED);
        } catch (Exception e) {
            diag("router settings: door enabled read failed ("
                + e.getClass().getSimpleName() + "), using the default");
            return DEFAULT_DOOR_ENABLED;
        }
    }

    public static void setDoorEnabled(Context ctx, String recordId,
                                      boolean on) {
        if (recordId == null || recordId.isEmpty()) {
            diag("router settings: door enabled save refused, id missing");
            return;
        }
        try {
            prefs(ctx).edit()
                .putBoolean(KEY_DOOR_ENABLED_PREFIX + recordId, on)
                .apply();
        } catch (Exception e) {
            diag("router settings: door enabled save failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    /**
     * The given free records in shelf order: records named in the
     * stored order come first, in that order, and records the
     * stored order does not name follow in store order.
     */
    public static List<ProviderStore.Record> shelfOrder(
            Context ctx, List<ProviderStore.Record> freeRecords) {
        List<ProviderStore.Record> out =
            new ArrayList<ProviderStore.Record>();
        if (freeRecords == null) return out;
        List<String> storedIds = new ArrayList<String>();
        try {
            String raw = prefs(ctx).getString(KEY_SHELF_ORDER, null);
            if (raw != null && !raw.isEmpty()) {
                for (String id : raw.split(SHELF_ORDER_SEPARATOR)) {
                    String trimmed = id.trim();
                    if (!trimmed.isEmpty()) storedIds.add(trimmed);
                }
            }
        } catch (Exception e) {
            diag("router settings: shelf order read failed ("
                + e.getClass().getSimpleName()
                + "), using store order");
            storedIds = new ArrayList<String>();
        }
        for (String id : storedIds) {
            for (ProviderStore.Record r : freeRecords) {
                if (id.equals(r.id) && !out.contains(r)) out.add(r);
            }
        }
        for (ProviderStore.Record r : freeRecords) {
            if (!out.contains(r)) out.add(r);
        }
        return out;
    }

    /** Stores the shelf order as the comma-joined record id list. */
    public static void setShelfOrder(Context ctx, List<String> ids) {
        try {
            StringBuilder sb = new StringBuilder();
            if (ids != null) {
                for (String id : ids) {
                    if (id == null || id.isEmpty()) continue;
                    if (sb.length() > 0) sb.append(SHELF_ORDER_SEPARATOR);
                    sb.append(id);
                }
            }
            prefs(ctx).edit()
                .putString(KEY_SHELF_ORDER, sb.toString())
                .apply();
        } catch (Exception e) {
            diag("router settings: shelf order save failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    /** The provider record id that served the last switched turn,
     *  or an empty string when no door has served yet. */
    public static String servingId(Context ctx) {
        try {
            String v = prefs(ctx).getString(KEY_SERVING_ID, null);
            return v == null ? DEFAULT_SERVING_ID : v;
        } catch (Exception e) {
            diag("router settings: serving id read failed ("
                + e.getClass().getSimpleName() + ")");
            return DEFAULT_SERVING_ID;
        }
    }

    /** The model id that served the last switched turn, or an
     *  empty string when no door has served yet. */
    public static String servingModel(Context ctx) {
        try {
            String v = prefs(ctx).getString(KEY_SERVING_MODEL, null);
            return v == null ? DEFAULT_SERVING_MODEL : v;
        } catch (Exception e) {
            diag("router settings: serving model read failed ("
                + e.getClass().getSimpleName() + ")");
            return DEFAULT_SERVING_MODEL;
        }
    }

    /** Records the door and model that served a switched turn. */
    public static void setServing(Context ctx, String id, String model) {
        try {
            prefs(ctx).edit()
                .putString(KEY_SERVING_ID, id == null ? "" : id)
                .putString(KEY_SERVING_MODEL, model == null ? "" : model)
                .apply();
        } catch (Exception e) {
            diag("router settings: serving save failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }
}
