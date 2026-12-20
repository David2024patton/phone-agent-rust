package net.itak.phoneagent;

import android.app.ActivityManager;
import android.content.Context;
import android.os.StatFs;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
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

    /**
     * The one provider this build has: the on-device engine. Every
     * catalog entry is served by it, so its name is the provider
     * name on every entry until outside providers land in Phase 1.
     */
    public static final String PROVIDER_NAME = "On-device engine";

    public static long totalRamBytes(Context ctx) {
        ActivityManager am =
            (ActivityManager) ctx.getSystemService(Context.ACTIVITY_SERVICE);
        ActivityManager.MemoryInfo mi = new ActivityManager.MemoryInfo();
        am.getMemoryInfo(mi);
        return mi.totalMem;
    }

    /** Free RAM right now, from the same MemoryInfo read as totalRamBytes. */
    public static long freeRamBytes(Context ctx) {
        ActivityManager am =
            (ActivityManager) ctx.getSystemService(Context.ACTIVITY_SERVICE);
        ActivityManager.MemoryInfo mi = new ActivityManager.MemoryInfo();
        am.getMemoryInfo(mi);
        return mi.availMem;
    }

    /** Free storage on the volume that holds the app's files. */
    public static long freeStorageBytes(Context ctx) {
        StatFs fs = new StatFs(ctx.getFilesDir().getAbsolutePath());
        return fs.getAvailableBytes();
    }

    /** The build device name (Build.DEVICE), the reference's first device fact. */
    public static String deviceBuildName() {
        return android.os.Build.DEVICE;
    }

    /**
     * The same completeness rule the chat model picker uses: a model
     * counts as downloaded only when its file exists and its length
     * equals the catalog byte count exactly.
     */
    public static boolean isDownloaded(Context ctx, ModelEntry e) {
        File f = new File(ctx.getFilesDir(), e.fileName);
        return f.exists() && f.length() == e.bytes;
    }

    /** A partial download file is present for this entry. */
    public static boolean hasPartial(Context ctx, ModelEntry e) {
        File part = new File(ctx.getFilesDir(), e.fileName + ".part");
        return part.exists() && part.length() > 0;
    }

    /**
     * The entry the user last picked, read from the same preference
     * file and key the chat screens write ("model_file" in the
     * MainActivity preferences). Null when nothing was ever picked.
     */
    public static ModelEntry currentEntry(Context ctx, List<ModelEntry> models) {
        String saved = ctx.getSharedPreferences(
                MainActivity.class.getSimpleName(), Context.MODE_PRIVATE)
            .getString("model_file", null);
        if (saved == null) return null;
        for (ModelEntry e : models) {
            if (saved.equals(e.fileName)) return e;
        }
        return null;
    }

    /** Bytes local model files (complete and partial) take on this phone. */
    public static long usedByModelsBytes(Context ctx, List<ModelEntry> models) {
        long used = 0;
        for (ModelEntry e : models) {
            File f = new File(ctx.getFilesDir(), e.fileName);
            if (f.exists()) used += f.length();
            File part = new File(ctx.getFilesDir(), e.fileName + ".part");
            if (part.exists()) used += part.length();
        }
        return used;
    }

    /** How many of the given entries are fully downloaded. */
    public static int downloadedCount(Context ctx, List<ModelEntry> models) {
        int n = 0;
        for (ModelEntry e : models) if (isDownloaded(ctx, e)) n++;
        return n;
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
                // Provider facts come from the real local provider:
                // its display name, and the context window it loads
                // every model with (LocalProvider.CTX_TOKENS). The
                // engine produces hidden thinking for these models
                // and reports it per reply, so the Thinking flag is
                // true; this build wires no tool calling and no
                // image input to them, so those flags stay false.
                // Local models carry no request rate limit, so the
                // rate line stays empty and the picker omits it.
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
                    o.optBoolean("recommended", false),
                    PROVIDER_NAME,
                    LocalProvider.CTX_TOKENS,
                    true, false, false, ""));
            }
        } catch (Exception e) {
            Core.nativeDiag("chooser parse failed: " + e);
        }
        return models;
    }
}
