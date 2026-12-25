package net.itak.phoneagent;

import android.app.ActivityManager;
import android.content.Context;
import android.os.StatFs;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Set;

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
     * The SoC-to-chip-class mapping from core/01-config, carried
     * to the shell in the chooser JSON (the same data path as the
     * catalog itself) and filled in by load(). Keys are the exact
     * Build.SOC_MODEL strings; values are plain-words class
     * phrases like "entry-level chip".
     */
    private static final Map<String, String> CHIP_CLASSES = new HashMap<>();

    /** This phone's SoC name (Build.SOC_MODEL), or null before API 31. */
    public static String socModel() {
        if (android.os.Build.VERSION.SDK_INT < 31) return null;
        return android.os.Build.SOC_MODEL;
    }

    /**
     * The chip class phrase for this phone's SoC, from the config
     * mapping. Empty when the SoC is not in the mapping: the
     * subtitle omits the chip fact rather than guessing a class.
     */
    public static String chipClass(Context ctx) {
        if (CHIP_CLASSES.isEmpty()) load(ctx);
        String soc = socModel();
        if (soc == null) return "";
        String cls = CHIP_CLASSES.get(soc);
        return cls == null ? "" : cls;
    }

    /**
     * The same completeness rule the chat model picker uses: a model
     * counts as downloaded only when its file exists and its length
     * equals the catalog byte count exactly. A paired (multimodal)
     * entry counts as downloaded only when BOTH files are present
     * at their exact byte counts: the pair is one model, and half
     * a pair is not the model the row promises.
     */
    public static boolean isDownloaded(Context ctx, ModelEntry e) {
        if (!isMainDownloaded(ctx, e)) return false;
        if (e.hasCompanion()) return isCompanionDownloaded(ctx, e);
        return true;
    }

    /** The main file alone is present at its exact byte count. */
    public static boolean isMainDownloaded(Context ctx, ModelEntry e) {
        File f = new File(ctx.getFilesDir(), e.fileName);
        return f.exists() && f.length() == e.bytes;
    }

    /** The companion file alone is present at its exact byte count. */
    public static boolean isCompanionDownloaded(Context ctx, ModelEntry e) {
        if (!e.hasCompanion()) return false;
        File f = new File(ctx.getFilesDir(), e.companionFileName);
        return f.exists() && f.length() == e.companionBytes;
    }

    /**
     * A paired entry whose main file is on the phone but whose
     * companion is missing or incomplete: the model loads text
     * only, and its rows must say the senses are missing until
     * the companion arrives.
     */
    public static boolean isCompanionMissing(Context ctx, ModelEntry e) {
        return e.hasCompanion() && isMainDownloaded(ctx, e)
            && !isCompanionDownloaded(ctx, e);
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
            if (e.hasCompanion()) {
                File c = new File(ctx.getFilesDir(), e.companionFileName);
                if (c.exists()) used += c.length();
                File cpart = new File(ctx.getFilesDir(),
                    e.companionFileName + ".part");
                if (cpart.exists()) used += cpart.length();
            }
        }
        return used;
    }

    /** How many of the given entries are fully downloaded. */
    public static int downloadedCount(Context ctx, List<ModelEntry> models) {
        int n = 0;
        for (ModelEntry e : models) if (isDownloaded(ctx, e)) n++;
        return n;
    }

    /**
     * The full model list every consumer shares: the Rust catalog
     * plus the user's own imported models (UserModels), so an
     * imported model appears in the chooser, the chat model
     * picker, and the selection-by-file-name load path exactly
     * like a catalog model.
     */
    /** Fallback timeouts, used only when the core provider config
     *  cannot be read; they mirror the core config defaults. */
    private static final int FALLBACK_CONNECT_TIMEOUT_MS = 20000;
    private static final int FALLBACK_READ_TIMEOUT_MS = 120000;

    /**
     * One remote model offered by a configured provider, built
     * from the provider record and the model id the provider
     * itself reported. The entry id carries both, so favourites
     * and recents can key on it (the file name is empty: there is
     * no file). The context window is resolved the router's way
     * (Router.resolveWindowTokens: the shipped preset default
     * wins, else the models.dev catalog, else 0 for unknown, and
     * renderers omit the label at 0), no capability flags are
     * claimed on the entry itself (the picker reads those from
     * the catalog directly), and the rate line is the preset's
     * own line: the shipped presets carry one only for the free
     * doors, so every other provider gets an empty line and
     * renderers omit it.
     */
    /**
     * Attaches the door-reported NG10 reasoning facts of one
     * /models body to the entries it names, matched by the
     * model id the door knows them by. Entries the body does
     * not name, and every entry when the body reports no
     * facts at all, pass through unchanged. The parse lives
     * in the core (nativeProviderReportedModelsJson); this
     * only matches rows to entries.
     */
    public static List<ModelEntry> attachReported(
            String modelsBody, List<ModelEntry> entries) {
        return attachReported(modelsBody, entries, false);
    }

    /**
     * attachReported for one wire: a Gemini door's /models
     * body parses in the Gemini shape, whose rows carry the
     * `thinking` boolean the ladder resolves against
     * (NG10 R3).
     */
    public static List<ModelEntry> attachReported(
            String modelsBody, List<ModelEntry> entries,
            boolean geminiShape) {
        if (modelsBody == null || entries == null
                || entries.isEmpty()) {
            return entries;
        }
        try {
            String parsed = Core.nativeProviderReportedModelsJson(
                modelsBody, geminiShape);
            if (parsed == null || parsed.trim().isEmpty()) {
                return entries;
            }
            JSONArray rows = new JSONArray(parsed.trim());
            if (rows.length() == 0) return entries;
            Map<String, JSONObject> byId = new HashMap<>();
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row != null) {
                    byId.put(row.optString("id", ""), row);
                }
            }
            List<ModelEntry> out = new ArrayList<>(entries.size());
            for (ModelEntry e : entries) {
                JSONObject row = byId.get(e.remoteModelId);
                if (row == null
                        || (row.isNull("reasoning")
                            && row.isNull("efforts")
                            && row.isNull("defaultEffort"))) {
                    out.add(e);
                    continue;
                }
                Boolean reasoning = row.isNull("reasoning")
                    ? null
                    : Boolean.valueOf(row.optBoolean("reasoning"));
                String[] efforts = null;
                JSONArray rawEfforts = row.optJSONArray("efforts");
                if (rawEfforts != null) {
                    efforts = new String[rawEfforts.length()];
                    for (int i = 0; i < rawEfforts.length(); i++) {
                        efforts[i] = rawEfforts.optString(i, "");
                    }
                }
                String defaultEffort = row.isNull("defaultEffort")
                    ? null : row.optString("defaultEffort", null);
                out.add(e.withReported(reasoning, efforts,
                    defaultEffort));
            }
            return out;
        } catch (Exception e) {
            Core.nativeDiag("remote models: reported reasoning "
                + "facts not attached: " + e);
            return entries;
        }
    }

    public static ModelEntry remoteEntry(android.content.Context ctx,
                                         ProviderStore.Record rec,
                                         String modelId) {
        String rateLine = "";
        ProviderPresets.Preset preset = ProviderPresets.byId(rec.presetId);
        if (preset != null && preset.rateLine != null) {
            rateLine = preset.rateLine;
        }
        return buildRemoteEntry(ctx, rec, modelId, rateLine);
    }

    /**
     * Like remoteEntry, but the entry's rate line is the given
     * note instead of the preset's line. Used for pooled harness
     * models, whose notes are per-model (each pool entry names
     * its own route), so the preset line would be wrong for them.
     */
    public static ModelEntry remoteEntryWithNote(
            android.content.Context ctx, ProviderStore.Record rec,
            String modelId, String note) {
        return buildRemoteEntry(ctx, rec, modelId,
            note == null ? "" : note);
    }

    private static ModelEntry buildRemoteEntry(
            android.content.Context ctx, ProviderStore.Record rec,
            String modelId, String rateLine) {
        int window = 0;
        try {
            window = Router.resolveWindowTokens(ctx, rec, modelId);
        } catch (Exception e) {
            Core.nativeDiag("remote entry window lookup failed for "
                + modelId + ": " + e);
        }
        return new ModelEntry(
            "remote:" + rec.id + ":" + modelId,
            modelId, "", "", "", "", 0, "", "", false,
            rec.name, window, false, false, false, rateLine,
            rec.id, modelId);
    }

    /**
     * Merges a provider's stored custom models (NG11) into a
     * fetched or pooled entry list. Custom entries come first,
     * in stored order. A fetched entry whose model id matches a
     * custom id keeps its fetched data but is replaced by its
     * withCustom copy, so it is marked custom and inherits the
     * stored reasoning flag (fetched entries carry no reasoning
     * of their own, so the stored value always applies). A
     * custom id with no fetched entry is built fresh through
     * remoteEntry and placed in the custom block at the front.
     * A provider with no custom models gets its list back
     * unchanged. Never throws: a store read failure is diagged
     * and the unmerged list is returned.
     */
    public static List<ModelEntry> mergeCustomModels(
            Context ctx, ProviderStore.Record rec,
            List<ModelEntry> fetched) {
        List<ProviderStore.CustomModel> customs;
        try {
            customs = ProviderStore.customModels(ctx, rec.id);
        } catch (Exception e) {
            Core.nativeDiag("custom models read failed for "
                + rec.name + ": " + e);
            return fetched;
        }
        if (customs == null || customs.isEmpty()) return fetched;
        Map<String, ModelEntry> byId = new HashMap<>();
        for (ModelEntry e : fetched) byId.put(e.remoteModelId, e);
        List<ModelEntry> out = new ArrayList<>();
        Set<String> placed = new HashSet<>();
        for (ProviderStore.CustomModel cm : customs) {
            if (cm == null || cm.id == null || cm.id.isEmpty()) {
                continue;
            }
            ModelEntry hit = byId.get(cm.id);
            if (hit != null) {
                out.add(hit.withCustom(cm.reasoning));
            } else {
                out.add(remoteEntry(ctx, rec, cm.id)
                    .withCustom(cm.reasoning));
            }
            placed.add(cm.id);
        }
        for (ModelEntry e : fetched) {
            if (!placed.contains(e.remoteModelId)) out.add(e);
        }
        return out;
    }

    /** Result of a remote model list fetch: exactly one of the
     *  two methods fires, on a background thread. */
    public interface RemoteModelsCallback {
        void onModels(List<ModelEntry> entries);
        void onError(String reason);
    }

    /**
     * Fetches one provider's model list: GET {baseUrl}/models
     * with the stored key as a Bearer token when one exists, on a
     * background thread, with the connect and read timeouts from
     * the core provider config. The reply body goes through the
     * core's model list parser, which hands back a JSON array of
     * model id strings. Any failure (no address, a non-success
     * status, an unreadable reply, a network error) reports one
     * plain-words reason through onError, worded by the core's
     * error classifier where it has an opinion; this method never
     * throws and never blocks the caller.
     */
    public static void fetchRemoteModels(final Context ctx,
            final ProviderStore.Record rec,
            final RemoteModelsCallback cb) {
        if (cb == null) return;
        if (rec != null && "harness".equals(rec.presetId)) {
            fetchHarnessModels(ctx, rec, cb);
            return;
        }
        if (rec == null || rec.baseUrl == null
                || rec.baseUrl.trim().isEmpty()) {
            cb.onError("no address is set for this provider");
            return;
        }
        final Context appCtx = ctx.getApplicationContext();
        Thread t = new Thread(new Runnable() {
            @Override public void run() {
                HttpURLConnection conn = null;
                try {
                    String base = rec.baseUrl.trim();
                    while (base.endsWith("/")) {
                        base = base.substring(0, base.length() - 1);
                    }
                    // The record's wire shapes the list call
                    // too (NG10 R3): the Anthropic wire lists
                    // under its versioned path with its own
                    // key header, the Gemini wire lists at
                    // the same path with its key header, and
                    // the chat and responses wires keep the
                    // bearer shape they have always used.
                    String token = RemoteProvider.wireToken(rec);
                    conn = (HttpURLConnection) new URL(base + "/"
                        + RemoteProvider.modelsPath(token))
                        .openConnection();
                    conn.setRequestMethod("GET");
                    conn.setConnectTimeout(ProviderPresets.configInt(
                        ProviderPresets.CONFIG_CONNECT_TIMEOUT_MS,
                        FALLBACK_CONNECT_TIMEOUT_MS));
                    conn.setReadTimeout(ProviderPresets.configInt(
                        ProviderPresets.CONFIG_READ_TIMEOUT_MS,
                        FALLBACK_READ_TIMEOUT_MS));
                    String key = KeyVault.get(appCtx, rec.id);
                    if (key != null && !key.isEmpty()) {
                        if ("anthropic".equals(token)) {
                            conn.setRequestProperty("x-api-key", key);
                            conn.setRequestProperty(
                                "anthropic-version", "2023-06-01");
                        } else if ("gemini".equals(token)) {
                            conn.setRequestProperty(
                                "x-goog-api-key", key);
                        } else {
                            conn.setRequestProperty("Authorization",
                                "Bearer " + key);
                        }
                    } else if ("anthropic".equals(token)) {
                        conn.setRequestProperty(
                            "anthropic-version", "2023-06-01");
                    }
                    int status = conn.getResponseCode();
                    InputStream in = status >= 200 && status < 300
                        ? conn.getInputStream() : conn.getErrorStream();
                    String body = readBody(in);
                    if (status < 200 || status >= 300) {
                        cb.onError(classifyWording(status, body));
                        return;
                    }
                    List<ModelEntry> out = new ArrayList<>();
                    String parsed = Core.nativeProviderModelsJson(body);
                    if (parsed == null || parsed.trim().isEmpty()) {
                        cb.onError(classifyWording(status, body));
                        return;
                    }
                    JSONArray ids = new JSONArray(parsed.trim());
                    for (int i = 0; i < ids.length(); i++) {
                        String modelId = ids.optString(i, "");
                        if (!modelId.isEmpty()) {
                            out.add(remoteEntry(appCtx, rec, modelId));
                        }
                    }
                    // NG10: the same /models body carries the
                    // door-reported reasoning facts; attach
                    // them after the custom merge, whose copy
                    // step does not carry them.
                    List<ModelEntry> merged =
                        mergeCustomModels(appCtx, rec, out);
                    cb.onModels(attachReported(body, merged,
                        "gemini".equals(token)));
                } catch (Exception e) {
                    Core.nativeDiag("remote models fetch failed for "
                        + rec.name + ": " + e);
                    // The same unreachable wording the provider
                    // layer uses when a door does not answer.
                    cb.onError("Could not reach " + hostOf(rec.baseUrl)
                        + ". Check the address and the network.");
                } finally {
                    if (conn != null) conn.disconnect();
                }
            }
        });
        t.start();
    }

    /**
     * The refresh error that means the free pool is genuinely
     * empty right now: no model survived the wire probing with
     * tool support. Any other refresh failure is transient and
     * the stored pool is served instead.
     */
    private static final String HARNESS_EMPTY_POOL_ERROR =
        "Kilo has no free models with tool support available";

    /**
     * The harness provider's model list (NG9): there is no
     * {baseUrl}/models to GET, because the harness is a pool of
     * free models probed over the wire, stored by HarnessStore.
     * The entries are built from the stored pool JSON, each with
     * its own per-model note as its rate line, and the provider's
     * custom models are merged in exactly as for a fetched list.
     *
     * Answer timing: fetchRemoteModels is already asynchronous
     * and the picker shows its loading state meanwhile, so this
     * path waits for the background HarnessStore.refresh to
     * settle before answering, and the answer is the freshest
     * pool that can honestly be served. On refresh success the
     * entries are rebuilt from the refreshed pool (which also
     * persists, so the next open starts from it). On the
     * empty-survivors error there is nothing better to show, so
     * the error is surfaced through onError instead of serving
     * a stale pool as if it were live. On any other refresh
     * failure the pre-refresh pool is served silently apart from
     * a diag line: a network hiccup must not hide models that
     * were working a moment ago.
     */
    private static void fetchHarnessModels(final Context ctx,
            final ProviderStore.Record rec,
            final RemoteModelsCallback cb) {
        final Context appCtx = ctx.getApplicationContext();
        final List<ModelEntry> prePool = harnessPoolEntries(appCtx, rec);
        try {
            HarnessStore.refresh(appCtx,
                new HarnessStore.RefreshCallback() {
                    @Override public void onRefreshed(int count) {
                        cb.onModels(mergeCustomModels(appCtx, rec,
                            harnessPoolEntries(appCtx, rec)));
                    }
                    @Override public void onError(String reason) {
                        if (HARNESS_EMPTY_POOL_ERROR.equals(reason)) {
                            cb.onError(reason);
                            return;
                        }
                        Core.nativeDiag("harness refresh failed for "
                            + rec.name + ": " + reason
                            + "; serving the stored pool");
                        cb.onModels(mergeCustomModels(appCtx, rec,
                            prePool));
                    }
                });
        } catch (Exception e) {
            Core.nativeDiag("harness refresh start failed for "
                + rec.name + ": " + e + "; serving the stored pool");
            cb.onModels(mergeCustomModels(appCtx, rec, prePool));
        }
    }

    /**
     * Entries from the harness pool JSON HarnessStore stores:
     * one entry per pool row, its note carried as the entry's
     * rate line through remoteEntryWithNote. An unreadable or
     * empty pool gives an empty list, never a throw.
     */
    private static List<ModelEntry> harnessPoolEntries(Context ctx,
            ProviderStore.Record rec) {
        List<ModelEntry> out = new ArrayList<>();
        try {
            String json = HarnessStore.poolJson(ctx);
            if (json == null || json.trim().isEmpty()) return out;
            JSONArray arr = new JSONArray(json.trim());
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.optJSONObject(i);
                if (o == null) continue;
                String modelId = o.optString("id", "");
                if (modelId.isEmpty()) continue;
                out.add(remoteEntryWithNote(ctx, rec, modelId,
                    o.optString("note", "")));
            }
        } catch (Exception e) {
            Core.nativeDiag("harness pool parse failed for "
                + rec.name + ": " + e);
        }
        return out;
    }

    private static String readBody(InputStream in) throws Exception {
        if (in == null) return "";
        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        byte[] chunk = new byte[8192];
        int n;
        while ((n = in.read(chunk)) != -1) buf.write(chunk, 0, n);
        return new String(buf.toByteArray(), StandardCharsets.UTF_8);
    }

    /**
     * The plain-words reason for a failed provider reply, from
     * the core's error classifier (the same call every provider
     * surface uses). The classifier answers JSON; the wording is
     * read from its message-shaped fields, in order. When the
     * classifier has nothing usable, the fallback is the HTTP
     * status, or the raw network note for a request that never
     * got a reply. Never empty, never throws.
     */
    public static String classifyWording(int status, String body) {
        try {
            String json = Core.nativeProviderClassifyJson(status,
                body == null ? "" : body);
            if (json != null && !json.trim().isEmpty()) {
                String trimmed = json.trim();
                if (trimmed.startsWith("{")) {
                    JSONObject o = new JSONObject(trimmed);
                    String[] fields = {
                        "message", "userMessage", "detail", "error",
                        "reason", "summary", "kind",
                    };
                    for (String f : fields) {
                        String v = o.optString(f, "");
                        if (!v.isEmpty()) return v;
                    }
                } else if (!trimmed.startsWith("[")
                        && !trimmed.startsWith("\"")) {
                    return trimmed;
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("provider classify failed: " + e);
        }
        if (status > 0) {
            return "The service returned an error (HTTP "
                + status + ").";
        }
        if (body != null && !body.trim().isEmpty()) return body.trim();
        return "network error";
    }

    private static String hostOf(String baseUrl) {
        try {
            String h = new URL(baseUrl).getHost();
            if (h != null && !h.isEmpty()) return h;
        } catch (Exception ignored) {}
        return baseUrl == null ? "" : baseUrl;
    }

    public static List<ModelEntry> load(Context ctx) {
        List<ModelEntry> models = loadCatalog(ctx);
        mergeUserModels(ctx, models);
        return models;
    }

    /**
     * The model LIBRARY list: the core's library rows (the
     * chooser tiers plus the library-only entries, today the
     * multimodal pair) plus the user's imported models. Library
     * surfaces (the model picker, the models screen, the local
     * models Explore tab) read this list; the first-run chooser
     * keeps reading load(), so it keeps showing exactly the
     * three tiers it shows today.
     */
    public static List<ModelEntry> loadLibrary(Context ctx) {
        List<ModelEntry> models = loadLibraryRows(ctx);
        mergeUserModels(ctx, models);
        return models;
    }

    /** Merges the user's imported models into a row list, and
     *  fills companion facts onto a row whose pair was completed
     *  by an imported companion file (see UserModels pairing). */
    private static void mergeUserModels(Context ctx,
                                        List<ModelEntry> models) {
        for (ModelEntry e : UserModels.entries(ctx)) {
            boolean dup = false;
            for (ModelEntry m : models) {
                if (m.fileName.equals(e.fileName)) { dup = true; break; }
            }
            if (!dup) models.add(e);
        }
        for (int i = 0; i < models.size(); i++) {
            ModelEntry e = models.get(i);
            if (e.isRemote() || e.hasCompanion()) continue;
            String comp = UserModels.companionOf(ctx, e.fileName);
            if (comp.isEmpty()) continue;
            File cf = new File(ctx.getFilesDir(), comp);
            if (!cf.exists()) continue;
            models.set(i, withCompanion(e, "", comp, cf.length(),
                UserModels.PAIR_SENSES, true));
            Core.nativeDiag("catalog: pair filled from import: "
                + e.fileName + " + " + comp);
        }
    }

    /** A copy of an entry with companion facts filled in. */
    static ModelEntry withCompanion(ModelEntry e, String companionUrl,
                                    String companionFileName,
                                    long companionBytes, String senses,
                                    boolean supportsAudio) {
        ModelEntry copy = new ModelEntry(
            e.id, e.title, e.blurb, e.speedLine, e.url, e.fileName,
            e.bytes, e.sizeText, e.fit, e.recommended, e.providerName,
            e.contextTokens, e.supportsThinking, e.supportsTools,
            e.supportsImages || (senses != null && !senses.isEmpty()),
            e.rateLine, e.providerId, e.remoteModelId,
            companionUrl, companionFileName, companionBytes, senses,
            supportsAudio);
        return e.custom ? copy.withCustom(e.reasoning) : copy;
    }

    /**
     * The library rows from the core's library JSON, with the
     * companion facts each row carries. Provider facts come from
     * the real local provider exactly as in loadCatalog; a
     * paired row also claims image input, because the pair is
     * what wires it.
     */
    private static List<ModelEntry> loadLibraryRows(Context ctx) {
        List<ModelEntry> models = new ArrayList<>();
        try {
            String json = Core.nativeLibraryJson(totalRamBytes(ctx));
            if (json == null || json.trim().isEmpty()) return models;
            JSONObject obj = new JSONObject(json.trim());
            JSONArray arr = obj.optJSONArray("models");
            if (arr == null) return models;
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                String senses = o.optString("senses", "");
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
                    true, false, !senses.isEmpty(), "",
                    "", "",
                    o.optString("companionUrl", ""),
                    o.optString("companionFileName", ""),
                    o.optLong("companionBytes", 0),
                    senses,
                    o.optBoolean("supportsAudio", false)));
            }
        } catch (Exception e) {
            Core.nativeDiag("library parse failed: " + e);
        }
        return models;
    }

    private static List<ModelEntry> loadCatalog(Context ctx) {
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
                JSONObject chips = obj.optJSONObject("chipClasses");
                if (chips != null) {
                    CHIP_CLASSES.clear();
                    Iterator<String> keys = chips.keys();
                    while (keys.hasNext()) {
                        String soc = keys.next();
                        CHIP_CLASSES.put(soc, chips.optString(soc, ""));
                    }
                }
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
