package net.itak.phoneagent;

import android.app.ActivityManager;
import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * Loads the model catalog the Rust core offers this phone. The
 * catalog, the fit verdicts, and the recommended flag are computed
 * in Rust and arrive as JSON; this class only asks for the phone's
 * total RAM (an Android-side fact) and parses the answer into
 * ModelEntry holders for rendering. Shared by the chat home and
 * the onboarding flow.
 */
public final class ModelCatalog {
    private ModelCatalog() {}

    public static long totalRamBytes(Context ctx) {
        ActivityManager am =
            (ActivityManager) ctx.getSystemService(Context.ACTIVITY_SERVICE);
        ActivityManager.MemoryInfo mi = new ActivityManager.MemoryInfo();
        am.getMemoryInfo(mi);
        return mi.totalMem;
    }

    public static List<ModelEntry> load(Context ctx) {
        List<ModelEntry> models = new ArrayList<>();
        try {
            String json = Core.nativeChooserJson(totalRamBytes(ctx));
            if (json == null || json.trim().isEmpty()) return models;
            JSONArray arr = null;
            String trimmed = json.trim();
            if (trimmed.startsWith("[")) {
                arr = new JSONArray(trimmed);
            } else {
                JSONObject obj = new JSONObject(trimmed);
                arr = obj.optJSONArray("models");
                if (arr == null) arr = obj.optJSONArray("entries");
                if (arr == null) arr = obj.optJSONArray("chooser");
            }
            if (arr == null) return models;
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                models.add(new ModelEntry(
                    o.optString("id", ""),
                    o.optString("title", ""),
                    o.optString("blurb", ""),
                    o.optString("speedLine", ""),
                    o.optString("url", ""),
                    o.optString("fileName", ""),
                    o.optLong("bytes", 0),
                    o.optString("sizeText", ""),
                    o.optString("fit", ""),
                    o.optBoolean("recommended", false)));
            }
        } catch (Exception e) {
            Core.nativeDiag("chooser parse failed: " + e);
        }
        return models;
    }
}
