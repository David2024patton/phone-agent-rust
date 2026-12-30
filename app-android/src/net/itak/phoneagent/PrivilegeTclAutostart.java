package net.itak.phoneagent;

import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The TCL boot-policy protection (0.36.127, adapted
 * from mouldybread/adb-auto-enable's
 * TclAutostartProtection and TclBootPolicy, MIT;
 * David's phone is a TCL, so this is his case).
 *
 * TCL builds carry a boot policy in a config
 * provider (module "AppBootPolicy" under
 * com.tcl.providers.config, or com.tcl.config.
 * ConfigProvider on other builds): a JSON array
 * whose first object holds a foreground-service
 * start whitelist (serviceStartForegroundWhiteList)
 * or blacklist (serviceStartForegroundBlackList),
 * and optionally a process whitelist
 * (procWhiteList). An app outside the policy can be
 * kept from starting at boot, which silently kills
 * the bridge's boot road.
 *
 * apply() reads the policy, puts Alpha83 inside it
 * (added to the whitelists, removed from the
 * blacklist), advances the policy's version marker
 * the way TCL's own writer does, writes it back, and
 * reads it back to verify. On a phone with no TCL
 * provider it answers "unavailable" and changes
 * nothing. The AUTO_START app-op half of TCL's
 * handling rides the ADB road instead
 * (PrivilegeStarter.ensureTclAutoStart); this class
 * is the provider half.
 *
 * Nothing here throws and nothing here logs a value
 * beyond the outcome word.
 */
public final class PrivilegeTclAutostart {

    public static final String APPLIED = "applied";
    public static final String ALREADY = "already_protected";
    public static final String UNAVAILABLE = "unavailable";
    public static final String UNSUPPORTED = "unsupported";
    public static final String FAILED = "failed";

    private static final String MODULE = "AppBootPolicy";
    private static final String[] AUTHORITIES = {
        "com.tcl.providers.config",
        "com.tcl.config.ConfigProvider",
    };
    private static final String[] PROJECTION =
        {"project_id", "config_content"};

    private static final String FOREGROUND_WHITELIST =
        "serviceStartForegroundWhiteList";
    private static final String FOREGROUND_BLACKLIST =
        "serviceStartForegroundBlackList";
    private static final String PROCESS_WHITELIST = "procWhiteList";
    private static final String PACKAGE_NAMES = "packageName";
    private static final int MAX_SUB_VERSION = 0x1ff;

    private PrivilegeTclAutostart() {}

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** True when a TCL policy provider answers on
     *  this phone (the gate for the app-op half). */
    public static boolean providerPresent(Context ctx) {
        try {
            for (String authority : AUTHORITIES) {
                if (readPolicy(ctx.getContentResolver(),
                        uri(authority)) != null) {
                    return true;
                }
            }
        } catch (Throwable ignored) {}
        return false;
    }

    /** Protect Alpha83 in the TCL boot policy.
     *  Returns one of the outcome words above. */
    public static String apply(Context ctx) {
        ContentResolver resolver = ctx.getContentResolver();
        String packageName = ctx.getPackageName();
        for (String authority : AUTHORITIES) {
            Uri uri = uri(authority);
            JSONArray policy = readPolicy(resolver, uri);
            if (policy == null) continue;
            if (!supports(policy)) {
                diag("privilege bridge: TCL boot policy"
                    + " schema unsupported at " + authority);
                return UNSUPPORTED;
            }
            boolean changed = protect(policy, packageName);
            if (changed) {
                ContentValues values = new ContentValues();
                values.put("config_content", policy.toString());
                try {
                    int rows = resolver.update(uri, values,
                        null, null);
                    if (rows <= 0) {
                        diag("privilege bridge: TCL boot"
                            + " policy update changed "
                            + rows + " rows");
                        return FAILED;
                    }
                } catch (Throwable t) {
                    diag("privilege bridge: TCL boot policy"
                        + " update failed at " + authority);
                    return FAILED;
                }
            }
            JSONArray verified = readPolicy(resolver, uri);
            if (verified != null
                    && isProtected(verified, packageName)) {
                diag("privilege bridge: TCL boot policy"
                    + (changed ? " protection applied at "
                        : " already protected at ")
                    + authority);
                return changed ? APPLIED : ALREADY;
            }
            diag("privilege bridge: TCL boot policy"
                + " verification failed at " + authority);
            return FAILED;
        }
        return UNAVAILABLE;
    }

    private static Uri uri(String authority) {
        return Uri.parse("content://" + authority + "/" + MODULE);
    }

    private static JSONArray readPolicy(ContentResolver resolver,
                                        Uri uri) {
        Cursor cursor = null;
        try {
            cursor = resolver.query(uri, PROJECTION,
                null, null, null);
            if (cursor == null || !cursor.moveToFirst()) {
                return null;
            }
            int index = cursor.getColumnIndex("config_content");
            if (index < 0) return null;
            String content = cursor.getString(index);
            return content != null ? new JSONArray(content) : null;
        } catch (Throwable t) {
            return null;
        } finally {
            if (cursor != null) {
                try { cursor.close(); } catch (Throwable ignored) {}
            }
        }
    }

    /** The supported schema: the first object holds
     *  exactly one of the foreground lists. */
    private static boolean supports(JSONArray policy) {
        JSONObject root = policy.optJSONObject(0);
        if (root == null) return false;
        return root.has(FOREGROUND_WHITELIST)
            ^ root.has(FOREGROUND_BLACKLIST);
    }

    /** Put the package inside the policy. True when
     *  anything changed (the version marker advances
     *  only then). */
    private static boolean protect(JSONArray policy,
                                   String packageName) {
        if (!supports(policy)) return false;
        JSONObject root = policy.optJSONObject(0);
        boolean changed;
        if (root.has(FOREGROUND_WHITELIST)) {
            changed = addPackage(root, FOREGROUND_WHITELIST,
                packageName);
        } else {
            changed = removePackage(root, FOREGROUND_BLACKLIST,
                packageName);
        }
        if (root.has(PROCESS_WHITELIST)) {
            changed = addPackage(root, PROCESS_WHITELIST,
                packageName) || changed;
        }
        if (changed) advanceVersion(root);
        return changed;
    }

    private static boolean isProtected(JSONArray policy,
                                       String packageName) {
        if (!supports(policy)) return false;
        JSONObject root = policy.optJSONObject(0);
        boolean foreground;
        if (root.has(FOREGROUND_WHITELIST)) {
            foreground = containsPackage(root,
                FOREGROUND_WHITELIST, packageName);
        } else {
            foreground = !containsPackage(root,
                FOREGROUND_BLACKLIST, packageName);
        }
        return foreground
            && (!root.has(PROCESS_WHITELIST)
                || containsPackage(root, PROCESS_WHITELIST,
                    packageName));
    }

    private static boolean addPackage(JSONObject root, String key,
                                      String packageName) {
        JSONObject section = root.optJSONObject(key);
        if (section == null) return false;
        JSONArray packages = section.optJSONArray(PACKAGE_NAMES);
        if (packages == null) {
            packages = new JSONArray();
            try {
                section.put(PACKAGE_NAMES, packages);
            } catch (Throwable t) {
                return false;
            }
        }
        if (contains(packages, packageName)) return false;
        packages.put(packageName);
        return true;
    }

    private static boolean removePackage(JSONObject root,
                                         String key,
                                         String packageName) {
        JSONObject section = root.optJSONObject(key);
        JSONArray packages = section != null
            ? section.optJSONArray(PACKAGE_NAMES) : null;
        if (packages == null) return false;
        boolean changed = false;
        for (int i = packages.length() - 1; i >= 0; i--) {
            if (packageName.equals(packages.optString(i))) {
                packages.remove(i);
                changed = true;
            }
        }
        return changed;
    }

    private static boolean containsPackage(JSONObject root,
                                           String key,
                                           String packageName) {
        JSONObject section = root.optJSONObject(key);
        JSONArray packages = section != null
            ? section.optJSONArray(PACKAGE_NAMES) : null;
        return packages != null && contains(packages, packageName);
    }

    private static boolean contains(JSONArray values,
                                    String expected) {
        for (int i = 0; i < values.length(); i++) {
            if (expected.equals(values.optString(i))) return true;
        }
        return false;
    }

    /** Advance the policy's version marker the way
     *  TCL's own writer does: subVersion up to its
     *  cap, then version. A marker that cannot move
     *  does not invalidate the update. */
    private static void advanceVersion(JSONObject root) {
        Object version = root.opt("version");
        Object sub = root.opt("subVersion");
        if (!(version instanceof Number)
                || !(sub instanceof Number)) {
            return;
        }
        int v = ((Number) version).intValue();
        int s = ((Number) sub).intValue();
        if (v < 0 || s < 0) return;
        try {
            if (s < MAX_SUB_VERSION) {
                root.put("subVersion", s + 1);
            } else {
                root.put("version", v + 1);
                root.put("subVersion", 0);
            }
        } catch (Throwable ignored) {}
    }
}
