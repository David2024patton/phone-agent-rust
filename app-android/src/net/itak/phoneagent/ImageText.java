package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

import java.io.File;
import java.util.ArrayList;
import java.util.List;

/**
 * Read text in images (KG28, core/33-image-text): the
 * shell half of the images-as-text path.
 *
 * When the loaded model cannot see images and the Read
 * text in images switch is on, a picture's text is read
 * on this phone (the documents module's OCR engine,
 * through Core.nativeImageTextReadJson) and the message
 * goes out carrying that text instead of the picture.
 * Nothing leaves the device for the read itself, and a
 * picture is read once: the Rust side keeps the text in
 * a cache beside the image.
 *
 * The switch and the read both live in Rust
 * (pa-image-text); this class only gathers the paths
 * and parses the answers. Recognized text is never
 * logged here; the Rust diag lines carry counts only.
 */
public final class ImageText {
    private ImageText() {}

    /** True when the Read text in images switch is on. */
    public static boolean isEnabled() {
        try {
            String json = Core.nativeImageTextSettingsJson();
            if (json == null || json.isEmpty()) return false;
            return new JSONObject(json).optBoolean("enabled", false);
        } catch (Throwable t) {
            return false;
        }
    }

    /** Save the Read text in images switch. */
    public static boolean saveEnabled(boolean on) {
        try {
            JSONObject doc = new JSONObject();
            doc.put("enabled", on);
            return Core.nativeImageTextSaveSettingsJson(doc.toString());
        } catch (Throwable t) {
            return false;
        }
    }

    /**
     * The model-facing block for one image file, or null
     * when the read could not run (switch off, models not
     * on the phone yet, image gone). The block wording is
     * the Rust crate's, the original's word for word.
     */
    public static String blockForImage(Context ctx, String name,
                                       String caption, String path) {
        if (ctx == null || path == null || path.isEmpty()) return null;
        File file = new File(path);
        File parent = file.getParentFile();
        if (parent == null) return null;
        try {
            JSONObject doc = new JSONObject();
            doc.put("name", name == null || name.isEmpty()
                ? file.getName() : name);
            doc.put("caption", caption == null ? "" : caption);
            doc.put("imagePath", path);
            doc.put("imagesDir", parent.getAbsolutePath());
            doc.put("modelsDir",
                OcrModels.dir(ctx).getAbsolutePath());
            String answer = Core.nativeImageTextReadJson(doc.toString());
            if (answer == null || answer.isEmpty()) return null;
            JSONObject out = new JSONObject(answer);
            if (!out.optBoolean("ok", false)) {
                Core.nativeDiag("image text: chat read did not run: "
                    + out.optString("reason", "unknown reason"));
                return null;
            }
            Core.nativePulse("image_text_substituted");
            return out.optString("block", "");
        } catch (Throwable t) {
            return null;
        }
    }

    /**
     * The substituted text for one media message: the
     * user's text plus one block per image attachment,
     * or null when any image could not be read (the
     * caller then keeps its plain refusal). Non-image
     * attachments are not this path's business.
     */
    public static String substituteForMedia(Context ctx, String userText,
                                            String mediaJson) {
        List<String> blocks = new ArrayList<>();
        for (MediaItems.Item item : MediaItems.parse(mediaJson)) {
            if (!MediaItems.KIND_IMAGE.equals(item.kind)) continue;
            String block = blockForImage(ctx, item.name, "", item.path);
            if (block == null || block.isEmpty()) return null;
            blocks.add(block);
        }
        if (blocks.isEmpty()) return null;
        StringBuilder out = new StringBuilder();
        if (userText != null && !userText.trim().isEmpty()) {
            out.append(userText).append("\n\n");
        }
        for (int i = 0; i < blocks.size(); i++) {
            if (i > 0) out.append("\n\n");
            out.append(blocks.get(i));
        }
        return out.toString();
    }
}
