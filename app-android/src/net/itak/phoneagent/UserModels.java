package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The user's own imported models: the small store behind the
 * Local models screen's "Import file" action.
 *
 * Registration is deliberately just a record (file name plus the
 * byte count measured after the copy) in this class's own
 * preferences file. ModelCatalog.load merges these entries into
 * the one list every consumer reads, so an imported model shows
 * up in the chooser and in the chat model picker, is selected by
 * file name like any catalog model, and loads through the same
 * LocalProvider path. An entry whose file has left the phone is
 * dropped from the store instead of rendering as a dead row.
 *
 * Fit: the Rust catalog computes verdicts only for its own
 * entries, so an imported file gets its verdict here from the
 * same fractions the catalog uses, named below and mirroring
 * core/01-config's fit_comfort and fit_tight. The verdict is a
 * size-versus-RAM check only; the engine still refuses a file
 * it cannot load, and says why through diagnostics.
 */
public final class UserModels {
    private UserModels() {}

    private static final String PREFS = "user_models";
    private static final String KEY_RECORDS = "records";
    /** Id prefix marking an entry as user imported. */
    public static final String ID_PREFIX = "user-";
    /** The senses line a paired imported model carries, in the
     *  same plain words the catalog pair uses. The engine
     *  decides real support at load; this line only names what
     *  the companion file is for. */
    public static final String PAIR_SENSES = "Sees photos, hears audio";
    /** Mirrors core/01-config fit_comfort for files the catalog does not know. */
    private static final double FIT_COMFORT_FRACTION = 0.55;
    /** Mirrors core/01-config fit_tight for files the catalog does not know. */
    private static final double FIT_TIGHT_FRACTION = 0.75;

    // GGUF header facts used by the import validation: the magic
    // word, the header versions this build accepts, the fixed
    // header size (magic, version, tensor count, kv count), and
    // sanity caps on the two counts a real header can carry.
    private static final byte[] GGUF_MAGIC = {'G', 'G', 'U', 'F'};
    private static final int GGUF_HEADER_BYTES = 24;
    private static final long MAX_HEADER_COUNT = 1_000_000L;

    public static boolean isUserModel(ModelEntry e) {
        return e != null && e.id != null && e.id.startsWith(ID_PREFIX);
    }

    /** Records as {fileName, bytes} pairs, oldest first. */
    private static JSONArray records(Context ctx) {
        String raw = prefs(ctx).getString(KEY_RECORDS, "");
        try {
            if (raw != null && !raw.trim().isEmpty()) return new JSONArray(raw);
        } catch (Exception e) {
            Core.nativeDiag("user models store unreadable, starting empty: " + e);
        }
        return new JSONArray();
    }

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    private static void save(Context ctx, JSONArray records) {
        prefs(ctx).edit().putString(KEY_RECORDS, records.toString()).apply();
    }

    /** Register (or re-register) an imported file now on disk. */
    public static void register(Context ctx, String fileName, long bytes) {
        try {
            JSONArray arr = records(ctx);
            JSONArray kept = new JSONArray();
            String companionFor = "";
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                if (!fileName.equals(o.optString("fileName", ""))) {
                    kept.put(o);
                } else {
                    // A re-register keeps the pairing it had.
                    companionFor = o.optString("companionFor", "");
                }
            }
            JSONObject rec = new JSONObject();
            rec.put("fileName", fileName);
            rec.put("bytes", bytes);
            if (!companionFor.isEmpty()) rec.put("companionFor", companionFor);
            kept.put(rec);
            save(ctx, kept);
            Core.nativeDiag("user model registered: " + fileName + " bytes=" + bytes);
        } catch (Exception e) {
            Core.nativeDiag("user model register failed: " + e);
        }
        applyPairing(ctx, fileName);
    }

    /**
     * Pairing after an import (or a link download, which
     * registers the same way). The core's companion rule judges
     * file names: when the new file is a companion (an mmproj
     * file) and its model is already on the phone, the new
     * record is marked as that model's companion; when the new
     * file is a model and a companion for it is already in the
     * store, that companion's record is marked the same way.
     * A companion record never renders as its own model row
     * (see entries), and there is no separate delete for it:
     * deleting the model removes it (see remove).
     */
    private static void applyPairing(Context ctx, String fileName) {
        try {
            List<String> names = localModelFileNames(ctx);
            if (names.isEmpty()) return;
            String[] arr = names.toArray(new String[0]);
            String paired = Core.nativeCompanionFor(fileName, arr);
            if (paired != null && !paired.isEmpty()) {
                setCompanionFor(ctx, fileName, paired);
                return;
            }
            for (String other : names) {
                if (other.equals(fileName)) continue;
                String model = Core.nativeCompanionFor(other, arr);
                if (fileName.equals(model)) {
                    setCompanionFor(ctx, other, fileName);
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("user model pairing failed: " + e);
        }
    }

    /** Every model file name the pairing rule may judge: the
     *  registered records plus the GGUF files in the model folder. */
    private static List<String> localModelFileNames(Context ctx) {
        List<String> names = new ArrayList<>();
        try {
            JSONArray arr = records(ctx);
            for (int i = 0; i < arr.length(); i++) {
                String n = arr.getJSONObject(i).optString("fileName", "");
                if (!n.isEmpty() && !names.contains(n)) names.add(n);
            }
        } catch (Exception ignored) {}
        File[] files = ctx.getFilesDir().listFiles();
        if (files != null) {
            for (File f : files) {
                String n = f.getName();
                if (f.isFile()
                        && n.toLowerCase(Locale.US).endsWith(".gguf")
                        && !names.contains(n)) {
                    names.add(n);
                }
            }
        }
        return names;
    }

    /** Marks one record as the companion of a model file,
     *  registering the file first when it has no record yet
     *  (a companion copied in before its model, for example). */
    private static void setCompanionFor(Context ctx, String companionName,
                                        String modelName) {
        try {
            JSONArray arr = records(ctx);
            boolean found = false;
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                if (companionName.equals(o.optString("fileName", ""))) {
                    o.put("companionFor", modelName);
                    found = true;
                }
            }
            if (!found) {
                File f = new File(ctx.getFilesDir(), companionName);
                if (!f.exists()) return;
                JSONObject rec = new JSONObject();
                rec.put("fileName", companionName);
                rec.put("bytes", f.length());
                rec.put("companionFor", modelName);
                arr.put(rec);
            }
            save(ctx, arr);
            Core.nativeDiag("user model paired: " + companionName
                + " is the companion of " + modelName);
        } catch (Exception e) {
            Core.nativeDiag("user model pairing save failed: " + e);
        }
    }

    /** The companion file registered for a model file, or "". */
    public static String companionOf(Context ctx, String modelFileName) {
        try {
            JSONArray arr = records(ctx);
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                if (modelFileName.equals(o.optString("companionFor", ""))) {
                    return o.optString("fileName", "");
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("user model companion lookup failed: " + e);
        }
        return "";
    }

    /**
     * Drop a registration, for the delete flow. No-op for catalog
     * names. Dropping a model also drops the record of its
     * companion: a companion is never deleted on its own, it
     * goes with its model.
     */
    public static void remove(Context ctx, String fileName) {
        try {
            JSONArray arr = records(ctx);
            JSONArray kept = new JSONArray();
            boolean changed = false;
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                if (fileName.equals(o.optString("fileName", ""))
                        || fileName.equals(
                            o.optString("companionFor", ""))) {
                    changed = true;
                } else {
                    kept.put(o);
                }
            }
            if (changed) {
                save(ctx, kept);
                Core.nativeDiag("user model unregistered: " + fileName);
            }
        } catch (Exception e) {
            Core.nativeDiag("user model remove failed: " + e);
        }
    }

    /**
     * The registered models as picker-ready entries. A record
     * whose file is gone is unregistered on the spot; a record
     * whose file length no longer matches its registered byte
     * count is re-registered at the real length, because for an
     * imported file the completeness rule is the same one the
     * catalog uses: the entry's byte count is the file's exact
     * length, checked by ModelCatalog.isDownloaded.
     */
    public static List<ModelEntry> entries(Context ctx) {
        List<ModelEntry> out = new ArrayList<>();
        long totalRam = ModelCatalog.totalRamBytes(ctx);
        try {
            JSONArray arr = records(ctx);
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                String fileName = o.optString("fileName", "");
                if (fileName.isEmpty()) continue;
                File f = new File(ctx.getFilesDir(), fileName);
                if (!f.exists()) {
                    remove(ctx, fileName);
                    continue;
                }
                // A companion record never renders as its own
                // row: it rides on its model's entry below.
                if (!o.optString("companionFor", "").isEmpty()) continue;
                long bytes = f.length();
                if (bytes != o.optLong("bytes", -1)) register(ctx, fileName, bytes);
                String comp = companionOf(ctx, fileName);
                ModelEntry e = entry(fileName, bytes, totalRam);
                if (!comp.isEmpty()) {
                    File cf = new File(ctx.getFilesDir(), comp);
                    if (cf.exists()) {
                        e = ModelCatalog.withCompanion(e, "", comp,
                            cf.length(), PAIR_SENSES, true);
                    }
                }
                out.add(e);
            }
        } catch (Exception e) {
            Core.nativeDiag("user models list failed: " + e);
        }
        return out;
    }

    private static ModelEntry entry(String fileName, long bytes, long totalRam) {
        String title = fileName;
        if (title.toLowerCase(Locale.US).endsWith(".gguf")) {
            title = title.substring(0, title.length() - ".gguf".length());
        }
        String fit;
        if (totalRam <= 0 || bytes <= FIT_COMFORT_FRACTION * totalRam) fit = "comfort";
        else if (bytes <= FIT_TIGHT_FRACTION * totalRam) fit = "tight";
        else fit = "toobig";
        return new ModelEntry(
            ID_PREFIX + fileName, title,
            "Imported from a file you picked on this phone.",
            "Speed depends on its size",
            "", fileName, bytes, sizeText(bytes), fit, false,
            ModelCatalog.PROVIDER_NAME, LocalProvider.CTX_TOKENS,
            true, false, false, "");
    }

    /** Size text in the same shape ModelCatalog entries carry. */
    private static String sizeText(long bytes) {
        if (bytes < 1_000_000_000L) {
            return Math.round(bytes / 1_000_000.0) + " MB";
        }
        return String.format(Locale.US, "%.2f", bytes / 1_000_000_000.0) + " GB";
    }

    /**
     * The import validation, in the catalog rule's spirit: the
     * file must really be a GGUF (magic bytes, a header version
     * this build accepts, sane header counts) and complete (at
     * least a full header; the copy's exact length becomes the
     * registered byte count, so a truncated copy can only be
     * caught by the header checks here and by the engine at load
     * time, which refuses and reports through diagnostics).
     * Returns an empty string when the file passes, else the
     * plain-words reason it does not.
     */
    public static String validateGguf(File f) {
        if (f == null || !f.exists()) return "the copied file is missing";
        if (f.length() < GGUF_HEADER_BYTES) {
            return "the file is too small to hold a GGUF header";
        }
        try (FileInputStream in = new FileInputStream(f)) {
            byte[] head = new byte[GGUF_HEADER_BYTES];
            int read = 0;
            while (read < head.length) {
                int n = in.read(head, read, head.length - read);
                if (n < 0) break;
                read += n;
            }
            if (read < head.length) return "the file ends inside its GGUF header";
            for (int i = 0; i < GGUF_MAGIC.length; i++) {
                if (head[i] != GGUF_MAGIC[i]) {
                    return "the file does not start with the GGUF magic bytes";
                }
            }
            long version = u32le(head, 4);
            if (version != 2 && version != 3) {
                return "the GGUF header version is " + version
                    + ", which this build does not read";
            }
            long tensors = u64le(head, 8);
            long kv = u64le(head, 16);
            if (tensors <= 0 || tensors > MAX_HEADER_COUNT) {
                return "the GGUF header names an impossible tensor count";
            }
            if (kv > MAX_HEADER_COUNT) {
                return "the GGUF header names an impossible metadata count";
            }
            return "";
        } catch (Exception e) {
            return "the file could not be read: " + e.getMessage();
        }
    }

    private static long u32le(byte[] b, int off) {
        return (b[off] & 0xFFL) | ((b[off + 1] & 0xFFL) << 8)
            | ((b[off + 2] & 0xFFL) << 16) | ((b[off + 3] & 0xFFL) << 24);
    }

    private static long u64le(byte[] b, int off) {
        long v = 0;
        for (int i = 7; i >= 0; i--) v = (v << 8) | (b[off + i] & 0xFFL);
        return v;
    }
}
