package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

/**
 * Named settings for the provider screens: the Show disabled chip,
 * the built-in provider enable switch, the Read text in images
 * switch, and the model values the Models & providers settings
 * screen reads as its live configuration (plan model, execute
 * model, active model, thinking, and the code context window).
 * Every key and default is a named constant here; no UI file
 * carries a raw key or a raw default value.
 */
public final class ProviderSettings {
    private ProviderSettings() {}

    public static final String PREFS_FILE = "provider_settings";

    public static final String KEY_SHOW_DISABLED = "show_disabled";
    public static final String KEY_HARNESS_ENABLED = "harness_enabled";
    public static final String KEY_READ_TEXT_IMAGES = "read_text_images";
    public static final String KEY_PLAN_MODEL = "plan_model";
    public static final String KEY_EXECUTE_MODEL = "execute_model";
    public static final String KEY_ACTIVE_MODEL = "active_model";
    public static final String KEY_THINKING = "thinking";
    public static final String KEY_CONTEXT_CODE = "context_code";

    public static final boolean DEFAULT_SHOW_DISABLED = false;
    public static final boolean DEFAULT_HARNESS_ENABLED = true;
    public static final boolean DEFAULT_READ_TEXT_IMAGES = true;
    public static final String DEFAULT_PLAN_MODEL = "kilo-auto/free";
    public static final String DEFAULT_EXECUTE_MODEL = "kilo-auto/free";
    public static final String DEFAULT_ACTIVE_MODEL = "kilo-auto/free";
    public static final String DEFAULT_THINKING = "Off";
    public static final String DEFAULT_CONTEXT_CODE = "1M";

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE, Context.MODE_PRIVATE);
    }

    private static boolean bool(Context ctx, String key, boolean def) {
        return prefs(ctx).getBoolean(key, def);
    }

    private static void setBool(Context ctx, String key, boolean on) {
        prefs(ctx).edit().putBoolean(key, on).apply();
    }

    private static String str(Context ctx, String key, String def) {
        String v = prefs(ctx).getString(key, def);
        return v == null || v.isEmpty() ? def : v;
    }

    public static boolean showDisabled(Context ctx) {
        return bool(ctx, KEY_SHOW_DISABLED, DEFAULT_SHOW_DISABLED);
    }

    public static void setShowDisabled(Context ctx, boolean on) {
        setBool(ctx, KEY_SHOW_DISABLED, on);
    }

    public static boolean harnessEnabled(Context ctx) {
        return bool(ctx, KEY_HARNESS_ENABLED, DEFAULT_HARNESS_ENABLED);
    }

    public static void setHarnessEnabled(Context ctx, boolean on) {
        setBool(ctx, KEY_HARNESS_ENABLED, on);
    }

    public static boolean readTextImages(Context ctx) {
        return bool(ctx, KEY_READ_TEXT_IMAGES, DEFAULT_READ_TEXT_IMAGES);
    }

    public static void setReadTextImages(Context ctx, boolean on) {
        setBool(ctx, KEY_READ_TEXT_IMAGES, on);
    }

    public static String planModel(Context ctx) {
        return str(ctx, KEY_PLAN_MODEL, DEFAULT_PLAN_MODEL);
    }

    public static String executeModel(Context ctx) {
        return str(ctx, KEY_EXECUTE_MODEL, DEFAULT_EXECUTE_MODEL);
    }

    public static String activeModel(Context ctx) {
        return str(ctx, KEY_ACTIVE_MODEL, DEFAULT_ACTIVE_MODEL);
    }

    public static String thinking(Context ctx) {
        return str(ctx, KEY_THINKING, DEFAULT_THINKING);
    }

    public static String contextCode(Context ctx) {
        return str(ctx, KEY_CONTEXT_CODE, DEFAULT_CONTEXT_CODE);
    }
}
