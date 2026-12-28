package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;

/**
 * The import behind the plus sheet's Any file pick: classify
 * the picked file, read what chat can read, and hand back
 * either a pending attachment or a plain-words refusal for
 * the refusal popup. The routing is the original's
 * importAttachment shape, run on the existing engines:
 *
 * - a photo joins the existing photo path untouched (the
 *   plus sheet's own image gate decides, then MediaFiles
 *   copies and checks it);
 * - a PDF goes through the documents module
 *   (Core.nativeExtractDocumentText, the same call the Pal
 *   knowledge import makes, OCR models riding when they are
 *   on the phone), and its text rides inline;
 * - a text-like file (FileAttach.isTextLike) reads directly
 *   as UTF-8 under the inline char cap;
 * - anything else refuses in plain words: chat reads text
 *   files and PDFs with readable text, and no other kind.
 *
 * A file that attaches is also copied into the draft
 * chat-media folder through MediaFiles, so its pending item
 * has the same shape (kind, name, bytes, path) as a photo or
 * a clip, moves into the thread folder at send time the same
 * way, and shows as the same named chip. Runs off the UI
 * thread; the caller shows the refusal or adds the chip when
 * it returns.
 */
public final class FileImporter {
    private FileImporter() {}

    /** Outcome of one import: exactly one of item / refusal
     *  is set. ready carries the extracted text for a file
     *  attachment; it is null for a photo, whose content rides
     *  the engine media path instead of the message text. */
    public static final class Outcome {
        public final MediaItems.Item item;
        public final FileAttach.Ready ready;
        public final String refusalTitle;
        public final String refusalMessage;

        private Outcome(MediaItems.Item item, FileAttach.Ready ready,
                        String title, String message) {
            this.item = item;
            this.ready = ready;
            this.refusalTitle = title;
            this.refusalMessage = message;
        }

        static Outcome ok(MediaItems.Item item, FileAttach.Ready ready) {
            return new Outcome(item, ready, "", "");
        }

        static Outcome refuse(String title, String message) {
            return new Outcome(null, null, title, message);
        }
    }

    public static Outcome importPicked(Activity act,
                                       PlusSheet.Host host, Uri uri) {
        Context ctx = act.getApplicationContext();
        if (!MediaConfig.get().enabled) {
            return Outcome.refuse("Attachments are off",
                "Attachments are switched off in the multimodal"
                    + " settings. Turn them on in the core settings"
                    + " before attaching a file.");
        }
        String name = displayName(ctx, uri);
        if (name == null || name.trim().isEmpty()) {
            return Outcome.refuse("Could not read that file",
                "The picked file has no name, so it cannot be"
                    + " attached.");
        }
        name = name.trim();
        String mime = null;
        try {
            mime = ctx.getContentResolver().getType(uri);
        } catch (Exception e) {
            Core.nativeDiag("file import: mime read failed: " + e);
        }
        if (mime != null && mime.startsWith("image/")) {
            return importPhoto(act, host, uri);
        }
        if (FileAttach.isPdf(name, mime)) {
            return importPdf(ctx, name, uri);
        }
        if (FileAttach.isTextLike(name, mime)) {
            return importText(ctx, name, mime, uri);
        }
        return Outcome.refuse("That file cannot be attached",
            "Assistant can read text files and PDFs with readable"
                + " text. This file is neither, so it was not"
                + " attached.");
    }

    /** A photo picked through Any file takes the photo path:
     *  the plus sheet's image gate speaks first, then the
     *  established copy and checks run. */
    private static Outcome importPhoto(Activity act,
                                       PlusSheet.Host host, Uri uri) {
        String blocker = PlusSheet.attachBlocker(act, host,
            MediaItems.KIND_IMAGE);
        if (!blocker.isEmpty()) {
            return Outcome.refuse("That photo cannot be attached",
                blocker);
        }
        MediaFiles.Result r = MediaFiles.copyPicked(act, uri,
            MediaItems.KIND_IMAGE, MediaFiles.DRAFT_FOLDER);
        if (r.item == null) {
            return Outcome.refuse(r.refusalTitle, r.refusalMessage);
        }
        return Outcome.ok(r.item, null);
    }

    /** A PDF through the documents module, on the knowledge
     *  import's exact pattern: bytes under the documents
     *  import cap, extraction with the OCR models directory
     *  when the models are on the phone (provisioning kicked
     *  when they are not), the module's plain reason shown
     *  verbatim on a refusal. The extracted text is cut at
     *  the inline char cap, as the original's extractor cut
     *  it. */
    private static Outcome importPdf(Context ctx, String name, Uri uri) {
        long cap = documentsImportCapBytes();
        byte[] bytes = readPickedBytes(ctx, uri, cap);
        if (bytes == null) {
            return Outcome.refuse("That file could not be added",
                "The file is over the import cap of " + cap
                    + " bytes (documents_import_max_bytes), or it"
                    + " could not be read. Nothing was attached.");
        }
        boolean modelsReady = OcrModels.isReady(ctx);
        String modelsDir = modelsReady
            ? OcrModels.readyDirPath(ctx) : null;
        if (!modelsReady) OcrModels.ensureAsync(ctx);
        String answer = Core.nativeExtractDocumentText(bytes, null,
            modelsDir);
        final JSONObject o;
        try {
            o = new JSONObject(answer);
        } catch (Exception e) {
            Core.nativeDiag("file import: PDF answer failed: " + e);
            return Outcome.refuse("That file could not be read",
                "Nothing was attached.");
        }
        if (!o.optBoolean("ok", false)) {
            return Outcome.refuse("That file could not be read",
                o.optString("reason",
                    "The documents module refused it.")
                    + " Nothing was attached.");
        }
        String text = o.optString("text", "");
        if (text.trim().isEmpty()) {
            String cls = o.optString("class", "");
            if (!modelsReady && ("scanned".equals(cls)
                    || "image_based".equals(cls))) {
                return Outcome.refuse("This document is a scan",
                    "Its pages are pictures, and the reading"
                        + " models for scans are still downloading"
                        + " in the background. Attach the file"
                        + " again in a little while. Nothing was"
                        + " attached.");
            }
            return Outcome.refuse("That file has no readable text",
                "No text could be read from this file. Nothing"
                    + " was attached.");
        }
        if (text.length() > FileAttach.INLINE_CHAR_LIMIT) {
            text = text.substring(0, FileAttach.INLINE_CHAR_LIMIT);
            Core.nativeDiag("file import: PDF text cut at the inline"
                + " cap for " + name);
        }
        int pages = o.optInt("pages", 0);
        String sizeLabel = FileAttach.humanBytes(bytes.length);
        if (pages == 1) {
            sizeLabel += ", 1 page";
        } else if (pages > 1) {
            sizeLabel += ", " + pages + " pages";
        }
        MediaFiles.Result r = MediaFiles.copyPicked(ctx, uri,
            MediaItems.KIND_FILE, MediaFiles.DRAFT_FOLDER);
        if (r.item == null) {
            return Outcome.refuse(r.refusalTitle, r.refusalMessage);
        }
        return Outcome.ok(r.item, new FileAttach.Ready(name,
            "application/pdf", sizeLabel, text));
    }

    /** A text-like file read directly as UTF-8, on the
     *  original's rule: the read stops past the inline cap
     *  and refuses as too large, and a NUL byte in the text
     *  marks the file as not text after all. */
    private static Outcome importText(Context ctx, String name,
                                      String mime, Uri uri) {
        byte[] bytes;
        try {
            InputStream in = ctx.getContentResolver()
                .openInputStream(uri);
            if (in == null) {
                return Outcome.refuse("The file could not be read",
                    "Nothing was attached.");
            }
            try {
                ByteArrayOutputStream buf = new ByteArrayOutputStream();
                byte[] chunk = new byte[8192];
                int n;
                while ((n = in.read(chunk)) > 0) {
                    buf.write(chunk, 0, n);
                    if (buf.size() > FileAttach.INLINE_CHAR_LIMIT) {
                        return Outcome.refuse("File is too large",
                            "This text file is too large to read"
                                + " in chat. Attach a smaller file.");
                    }
                }
                bytes = buf.toByteArray();
            } finally {
                in.close();
            }
        } catch (Exception e) {
            Core.nativeDiag("file import: text read failed: " + e);
            return Outcome.refuse("The file could not be read",
                "Nothing was attached.");
        }
        String text = new String(bytes, StandardCharsets.UTF_8);
        if (text.startsWith("\uFEFF")) text = text.substring(1);
        if (text.indexOf('\0') >= 0) {
            return Outcome.refuse("That file cannot be attached",
                "Assistant can read text files and PDFs with readable"
                    + " text. This file is neither, so it was not"
                    + " attached.");
        }
        MediaFiles.Result r = MediaFiles.copyPicked(ctx, uri,
            MediaItems.KIND_FILE, MediaFiles.DRAFT_FOLDER);
        if (r.item == null) {
            return Outcome.refuse(r.refusalTitle, r.refusalMessage);
        }
        return Outcome.ok(r.item, new FileAttach.Ready(name,
            mime == null ? "application/octet-stream" : mime,
            FileAttach.humanBytes(bytes.length), text));
    }

    /** The documents import byte cap from the live settings,
     *  through the documents config wire: the same read the
     *  knowledge import makes, with the same fallback (the
     *  settings default, mirrored only so the read has a
     *  bound when the wire cannot answer; the core enforces
     *  the real cap). */
    private static long documentsImportCapBytes() {
        try {
            JSONObject cfg = new JSONObject(
                Core.nativeDocumentsConfigJson());
            long cap = cfg.optLong("importMaxBytes", 0);
            if (cap > 0) return cap;
        } catch (Throwable ignored) {}
        return 26_214_400L;
    }

    /** Read a picked file's bytes, stopping at the cap.
     *  Returns null when the file is over the cap or cannot
     *  be read; the caller shows the popup. */
    private static byte[] readPickedBytes(Context ctx, Uri uri,
                                            long capBytes) {
        try {
            InputStream in = ctx.getContentResolver()
                .openInputStream(uri);
            if (in == null) return null;
            try {
                ByteArrayOutputStream buf = new ByteArrayOutputStream();
                byte[] chunk = new byte[8192];
                int n;
                while ((n = in.read(chunk)) > 0) {
                    buf.write(chunk, 0, n);
                    if (buf.size() > capBytes) return null;
                }
                return buf.toByteArray();
            } finally {
                in.close();
            }
        } catch (Throwable t) {
            Core.nativeDiag("file import: byte read failed: "
                + t.getClass().getSimpleName());
            return null;
        }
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
            Core.nativeDiag("file import: display name read failed: "
                + e);
        }
        return null;
    }
}
