package net.itak.phoneagent;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * One chat attachment and the JSON shapes it travels in. An
 * attachment is a file the app copied into its own chat-media
 * folder, with a kind ("image", "audio", or "file"), the
 * display name, its byte count, and its absolute path. A
 * "file" item's content rides inline in the message text
 * (see FileAttach); it never enters the engine shape, which
 * carries only the kinds the engine media path can take.
 *
 * Two shapes are built from the same items:
 * - the thread shape, stored on the user message in ChatStore:
 *   [{"kind","name","bytes","path"}]
 * - the engine shape, handed to LlamaBridge.nativeGenerateMedia:
 *   [{"kind","path"}]
 * Parsing accepts the thread shape (the engine shape parses too,
 * with empty names). A parse failure logs and yields no items,
 * so a damaged record degrades to a plain text message.
 */
public final class MediaItems {
    private MediaItems() {}

    public static final String KIND_IMAGE = "image";
    public static final String KIND_AUDIO = "audio";
    public static final String KIND_FILE = "file";

    /** One attachment. */
    public static final class Item {
        public final String kind;
        public final String name;
        public final long bytes;
        public final String path;

        public Item(String kind, String name, long bytes, String path) {
            this.kind = kind == null ? "" : kind;
            this.name = name == null ? "" : name;
            this.bytes = bytes;
            this.path = path == null ? "" : path;
        }
    }

    /** The thread-storage JSON for a list of attachments. */
    public static String toThreadJson(List<Item> items) {
        JSONArray arr = new JSONArray();
        if (items != null) {
            for (Item it : items) {
                try {
                    JSONObject o = new JSONObject();
                    o.put("kind", it.kind);
                    o.put("name", it.name);
                    o.put("bytes", it.bytes);
                    o.put("path", it.path);
                    arr.put(o);
                } catch (Exception e) {
                    Core.nativeDiag("media items: build failed: " + e);
                }
            }
        }
        return arr.toString();
    }

    /** The engine media JSON for a list of attachments.
     *  File items are skipped: their content already rides
     *  in the message text, and the engine media path takes
     *  only image and audio kinds. */
    public static String toEngineJson(List<Item> items) {
        JSONArray arr = new JSONArray();
        if (items != null) {
            for (Item it : items) {
                if (KIND_FILE.equals(it.kind)) continue;
                try {
                    JSONObject o = new JSONObject();
                    o.put("kind", it.kind);
                    o.put("path", it.path);
                    arr.put(o);
                } catch (Exception e) {
                    Core.nativeDiag("media items: engine build failed: " + e);
                }
            }
        }
        return arr.toString();
    }

    /** Attachments parsed from a thread-shape JSON string. */
    public static List<Item> parse(String json) {
        List<Item> out = new ArrayList<>();
        if (json == null || json.trim().isEmpty()) return out;
        try {
            JSONArray arr = new JSONArray(json.trim());
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                out.add(new Item(
                    o.optString("kind", ""),
                    o.optString("name", ""),
                    o.optLong("bytes", 0),
                    o.optString("path", "")));
            }
        } catch (Exception e) {
            Core.nativeDiag("media items: parse failed: " + e);
        }
        return out;
    }

    /** The distinct kinds named in an engine-shape media JSON. */
    public static List<String> kindsOf(String mediaJson) {
        List<String> out = new ArrayList<>();
        for (Item it : parse(mediaJson)) {
            if (!it.kind.isEmpty() && !out.contains(it.kind)) {
                out.add(it.kind);
            }
        }
        return out;
    }

    /** Plain-words label for a kind, for chips and rows. */
    public static String kindLabel(String kind) {
        if (KIND_IMAGE.equals(kind)) return "Photo";
        if (KIND_AUDIO.equals(kind)) return "Audio";
        return "File";
    }

    /** Drawn icon resource for a kind, for chips and rows. */
    public static int kindIcon(String kind) {
        if (KIND_AUDIO.equals(kind)) return R.drawable.ic_wave;
        if (KIND_FILE.equals(kind)) return R.drawable.ic_file;
        return R.drawable.ic_image;
    }
}
