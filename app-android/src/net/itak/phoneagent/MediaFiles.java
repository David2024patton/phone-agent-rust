package net.itak.phoneagent;

import android.content.Context;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.media.MediaMetadataRetriever;
import android.net.Uri;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Locale;

/**
 * The picked-file work behind chat attachments: copying a
 * document the user picked into the app's own chat-media
 * folder, checking it against the MediaConfig limits, and
 * downscaling an oversized photo in the copy.
 *
 * Files live under filesDir/chat-media/<folder>/, where the
 * folder is "draft" before a thread exists and the thread id
 * once the message is sent (MainActivity moves the draft files
 * into the thread folder at send time). Every refusal returns
 * a plain-words reason and leaves no copy behind. The only
 * silent transformation is the photo downscale, and it is
 * logged through diagnostics with the old and new edges.
 */
public final class MediaFiles {
    private MediaFiles() {}

    public static final String MEDIA_DIR = "chat-media";
    public static final String DRAFT_FOLDER = "draft";
    private static final int COPY_BUFFER_BYTES = 1 << 16;

    /** Outcome of a copy: exactly one of item / refusal is set. */
    public static final class Result {
        public final MediaItems.Item item;
        public final String refusalTitle;
        public final String refusalMessage;

        private Result(MediaItems.Item item, String title, String message) {
            this.item = item;
            this.refusalTitle = title;
            this.refusalMessage = message;
        }

        static Result ok(MediaItems.Item item) {
            return new Result(item, "", "");
        }

        static Result refuse(String title, String message) {
            return new Result(null, title, message);
        }
    }

    public static File folder(Context ctx, String folderName) {
        File dir = new File(new File(ctx.getFilesDir(), MEDIA_DIR),
            folderName);
        if (!dir.exists()) dir.mkdirs();
        return dir;
    }

    /**
     * Copies one picked document into the named folder and
     * checks it against the config limits for its kind. Runs on
     * the caller's thread; the caller keeps it off the UI thread
     * because a photo or clip can be large.
     */
    public static Result copyPicked(Context ctx, Uri uri, String kind,
                                    String folderName) {
        MediaConfig cfg = MediaConfig.get();
        if (!cfg.enabled) {
            return Result.refuse("Attachments are off",
                "Photo and audio attachments are switched off in the"
                    + " multimodal settings. Turn them on in the core"
                    + " settings before attaching a file.");
        }
        String display = displayName(ctx, uri);
        if (display == null || display.trim().isEmpty()) {
            return Result.refuse("Could not read that file",
                "The picked file has no name, so it cannot be"
                    + " attached.");
        }
        String name = System.currentTimeMillis() + "-"
            + sanitize(display.trim());
        File dest = new File(folder(ctx, folderName), name);
        try (InputStream in = ctx.getContentResolver().openInputStream(uri);
             OutputStream out = new FileOutputStream(dest)) {
            if (in == null) throw new Exception("the file could not be opened");
            byte[] buf = new byte[COPY_BUFFER_BYTES];
            int n;
            while ((n = in.read(buf)) >= 0) out.write(buf, 0, n);
        } catch (Exception e) {
            dest.delete();
            Core.nativeDiag("media copy failed: " + e);
            return Result.refuse("Could not copy that file",
                "The picked file could not be copied onto this"
                    + " phone, so it was not attached.");
        }
        if (MediaItems.KIND_IMAGE.equals(kind)) {
            if (cfg.maxImageBytes > 0 && dest.length() > cfg.maxImageBytes) {
                long bytes = dest.length();
                dest.delete();
                return Result.refuse("Photo is too large",
                    "This photo is " + ModelEntry.formatBytes(bytes)
                        + ". The largest photo the model can take is "
                        + ModelEntry.formatBytes(cfg.maxImageBytes)
                        + ". Pick a smaller photo.");
            }
            downscaleIfNeeded(dest, cfg.maxImageEdgePx);
        } else if (MediaItems.KIND_AUDIO.equals(kind)) {
            long secs = audioSeconds(dest);
            if (secs < 0) {
                dest.delete();
                return Result.refuse("Could not read that clip",
                    "This phone could not read the length of the"
                        + " picked audio clip, so it was not attached.");
            }
            if (cfg.maxAudioSeconds > 0 && secs > cfg.maxAudioSeconds) {
                dest.delete();
                return Result.refuse("Audio clip is too long",
                    "This clip runs " + secs + " seconds. The longest"
                        + " clip the model can take is "
                        + cfg.maxAudioSeconds + " seconds. Pick a"
                        + " shorter clip.");
            }
        }
        Core.nativeDiag("media copied: kind=" + kind + " name=" + name
            + " bytes=" + dest.length() + " folder=" + folderName);
        return Result.ok(new MediaItems.Item(kind, display.trim(),
            dest.length(), dest.getAbsolutePath()));
    }

    /** The picked file's display name, or null when hidden. */
    private static String displayName(Context ctx, Uri uri) {
        try (Cursor c = ctx.getContentResolver().query(uri,
                new String[]{OpenableColumns.DISPLAY_NAME},
                null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (idx >= 0) return c.getString(idx);
            }
        } catch (Exception e) {
            Core.nativeDiag("media pick: display name read failed: " + e);
        }
        return null;
    }

    /** Keep only file-name-safe characters for the copy on disk. */
    private static String sanitize(String name) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < name.length(); i++) {
            char ch = name.charAt(i);
            boolean safe = (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z')
                || (ch >= '0' && ch <= '9') || ch == '.' || ch == '-'
                || ch == '_';
            sb.append(safe ? ch : '_');
        }
        return sb.toString();
    }

    /** Whole seconds of an audio file, or -1 when unreadable. */
    private static long audioSeconds(File f) {
        MediaMetadataRetriever r = new MediaMetadataRetriever();
        try {
            r.setDataSource(f.getAbsolutePath());
            String dur = r.extractMetadata(
                MediaMetadataRetriever.METADATA_KEY_DURATION);
            if (dur == null) return -1;
            return (Long.parseLong(dur) + 999) / 1000;
        } catch (Exception e) {
            Core.nativeDiag("media duration read failed: " + e);
            return -1;
        } finally {
            try { r.release(); } catch (Exception ignored) {}
        }
    }

    /**
     * Downscales the copied photo in place when either edge
     * exceeds the config edge limit, keeping the same file name
     * and the format its extension names (PNG, else JPEG). The
     * resize is logged; nothing else about the file changes.
     */
    private static void downscaleIfNeeded(File f, int maxEdgePx) {
        if (maxEdgePx <= 0) return;
        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeFile(f.getAbsolutePath(), bounds);
        int w = bounds.outWidth;
        int h = bounds.outHeight;
        if (w <= 0 || h <= 0) return;
        int longest = Math.max(w, h);
        if (longest <= maxEdgePx) return;
        Bitmap bmp = BitmapFactory.decodeFile(f.getAbsolutePath());
        if (bmp == null) {
            Core.nativeDiag("media resize skipped: photo did not decode: "
                + f.getName());
            return;
        }
        float scale = (float) maxEdgePx / (float) longest;
        int nw = Math.max(1, Math.round(w * scale));
        int nh = Math.max(1, Math.round(h * scale));
        Bitmap scaled = Bitmap.createScaledBitmap(bmp, nw, nh, true);
        boolean png = f.getName().toLowerCase(Locale.US).endsWith(".png");
        try (FileOutputStream out = new FileOutputStream(f)) {
            scaled.compress(png ? Bitmap.CompressFormat.PNG
                : Bitmap.CompressFormat.JPEG, 92, out);
            Core.nativeDiag("media resize: " + f.getName() + " from "
                + w + "x" + h + " to " + nw + "x" + nh
                + " (edge limit " + maxEdgePx + " px)");
        } catch (Exception e) {
            Core.nativeDiag("media resize failed: " + e);
        }
    }

    /**
     * Moves one copied file into another chat-media folder,
     * returning the item with its new path. A failed move keeps
     * the original item, with the reason logged.
     */
    public static MediaItems.Item moveTo(Context ctx,
                                         MediaItems.Item item,
                                         String folderName) {
        File src = new File(item.path);
        File dest = new File(folder(ctx, folderName), src.getName());
        if (src.getAbsolutePath().equals(dest.getAbsolutePath())) {
            return item;
        }
        if (src.renameTo(dest)) {
            return new MediaItems.Item(item.kind, item.name,
                dest.length(), dest.getAbsolutePath());
        }
        Core.nativeDiag("media move failed: " + item.path
            + " to folder " + folderName);
        return item;
    }
}
