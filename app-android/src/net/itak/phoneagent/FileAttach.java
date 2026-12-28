package net.itak.phoneagent;

import java.util.List;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Chat file attachments: the shape a picked file takes on its
 * way to the model, ported one for one from the original's
 * FileAttachments. A text-like file rides inline in the stored
 * user message as a headed fenced block the model reads
 * directly; the same parsing folds those blocks back out of
 * the bubble text for display, so a user bubble shows the
 * file's chip (from the message's media record) instead of a
 * wall of raw file content.
 *
 * Two deliberate differences from the original, both recorded
 * in DRIFT-0.36.22: the original copies files it cannot read
 * inline into the workspace for its Code mode's shell tools,
 * while ours refuses them in chat (our Code threads refuse
 * attachments today); and a PDF's text comes from the
 * documents module (core/27-documents) rather than a
 * shell-side extractor, so the original extractor's 30 page
 * cap does not apply, while this inline char cap still bounds
 * what rides in a message.
 */
public final class FileAttach {
    private FileAttach() {}

    /** Inline text above this many characters does not ride
     *  in a message. The original's INLINE_CHAR_LIMIT, and the
     *  same per-file cap the Pal knowledge files carry. */
    public static final int INLINE_CHAR_LIMIT = 32_000;

    /** One file ready to ride with a message: its display
     *  name, mime, size label, and the extracted text. */
    public static final class Ready {
        public final String name;
        public final String mime;
        public final String sizeLabel;
        public final String text;

        public Ready(String name, String mime, String sizeLabel,
                     String text) {
            this.name = name;
            this.mime = mime;
            this.sizeLabel = sizeLabel;
            this.text = text;
        }
    }

    private static final Pattern HEADER = Pattern.compile(
        "^\\[Attached file: (.+?) \\((.+?), (.+?)\\)]");

    /** The header line naming one attached file. */
    public static String header(String name, String mime,
                                String sizeLabel) {
        return "[Attached file: " + name + " (" + mime + ", "
            + sizeLabel + ")]";
    }

    /** The full inline block for one file: header plus the
     *  fenced body, the fence tagged with the file's language
     *  when it has one. */
    public static String inlineBlock(Ready f) {
        StringBuilder sb = new StringBuilder();
        sb.append(header(f.name, f.mime, f.sizeLabel)).append('\n');
        sb.append("```").append(langFor(f.name) == null
            ? "" : langFor(f.name)).append('\n');
        String body = f.text;
        while (body.endsWith("\n")) {
            body = body.substring(0, body.length() - 1);
        }
        sb.append(body).append('\n');
        sb.append("```");
        return sb.toString();
    }

    /** Every attachment as model-readable blocks, joined the
     *  way a send lays them out after the user's words. */
    public static String buildMessageSuffix(List<Ready> files) {
        StringBuilder sb = new StringBuilder();
        for (Ready f : files) {
            if (sb.length() > 0) sb.append("\n\n");
            sb.append(inlineBlock(f));
        }
        return sb.toString();
    }

    /**
     * The visible text of a stored user message: the user's
     * words with every attached-file block folded away. The
     * chips under the bubble (from the media record) name the
     * files; the stored text itself is never changed, so the
     * model still reads the full content from history.
     */
    public static String splitForDisplay(String text) {
        if (text == null || text.isEmpty()) return "";
        String[] lines = text.split("\n", -1);
        StringBuilder cleaned = new StringBuilder();
        int i = 0;
        while (i < lines.length) {
            Matcher m = HEADER.matcher(lines[i]);
            if (!m.find()) {
                cleaned.append(lines[i]).append('\n');
                i++;
                continue;
            }
            // Inline blocks carry a fenced body; skip past its
            // closing fence. A header with no fence after it
            // stands alone and only its own line is folded.
            if (i + 1 < lines.length
                    && lines[i + 1].startsWith("```")) {
                int j = i + 2;
                while (j < lines.length && !"```".equals(lines[j])) j++;
                i = j < lines.length ? j + 1 : lines.length;
            } else {
                i++;
            }
        }
        String out = cleaned.toString();
        while (out.endsWith("\n")) {
            out = out.substring(0, out.length() - 1);
        }
        return out;
    }

    /**
     * The folded attached-file blocks of a stored user
     * message, as one suffix string: the counterpart of
     * splitForDisplay for the edit-and-resend path (KG4).
     * The editor shows and edits only the visible words;
     * the resend reattaches these blocks so the resent
     * message carries the same file content the original
     * did, the original's splitForEdit shape.
     */
    public static String foldedBlocks(String text) {
        if (text == null || text.isEmpty()) return "";
        String[] lines = text.split("\n", -1);
        StringBuilder blocks = new StringBuilder();
        int i = 0;
        while (i < lines.length) {
            Matcher m = HEADER.matcher(lines[i]);
            if (!m.find()) { i++; continue; }
            int end = i + 1;
            if (end < lines.length && lines[end].startsWith("```")) {
                int j = end + 1;
                while (j < lines.length && !"```".equals(lines[j])) j++;
                end = j < lines.length ? j + 1 : lines.length;
            }
            for (int k = i; k < end; k++) {
                if (blocks.length() > 0) blocks.append('\n');
                blocks.append(lines[k]);
            }
            i = end;
        }
        return blocks.toString();
    }

    // ---- Text detection (the original's sets, verbatim) ------

    private static final String[] TEXT_MIMES = {
        "application/json", "application/xml",
        "application/javascript", "application/x-yaml",
        "application/yaml", "application/toml",
        "application/sql", "application/x-sh", "image/svg+xml",
    };

    private static final String[] TEXT_EXTENSIONS = {
        "kt", "kts", "java", "py", "js", "ts", "jsx", "tsx",
        "json", "md", "markdown", "txt", "csv", "tsv", "log",
        "xml", "yml", "yaml", "sh", "bash", "zsh", "gradle",
        "properties", "toml", "ini", "cfg", "conf", "sql",
        "html", "htm", "css", "scss", "rs", "c", "h", "cpp",
        "hpp", "go", "rb", "php", "swift", "dart", "lua", "pl",
        "bat", "ps1", "gitignore", "env", "lock",
    };

    public static boolean isPdf(String name, String mime) {
        if ("application/pdf".equals(mime)) return true;
        return name != null && name.toLowerCase(Locale.US)
            .endsWith(".pdf");
    }

    /**
     * Whether a file reads as text: a text mime, one of the
     * named text mimes, or a known text extension. Media mimes
     * never read as text; an unknown application mime falls
     * through to the extension, exactly as the original rules
     * it.
     */
    public static boolean isTextLike(String name, String mime) {
        if (mime != null) {
            if (mime.startsWith("text/")) return true;
            for (String t : TEXT_MIMES) {
                if (t.equals(mime)) return true;
            }
            if (mime.startsWith("image/")
                    || mime.startsWith("audio/")
                    || mime.startsWith("video/")) {
                return false;
            }
            // application/octet-stream and unknown types fall
            // through to the extension.
        }
        String ext = extensionOf(name);
        for (String t : TEXT_EXTENSIONS) {
            if (t.equals(ext)) return true;
        }
        return false;
    }

    private static String extensionOf(String name) {
        if (name == null) return "";
        int dot = name.lastIndexOf('.');
        if (dot < 0 || dot == name.length() - 1) return "";
        return name.substring(dot + 1).toLowerCase(Locale.US);
    }

    /** The fence language tag for a file name, or null. */
    public static String langFor(String name) {
        String ext = extensionOf(name);
        switch (ext) {
            case "pdf": return "text";
            case "kt": case "kts": return "kotlin";
            case "py": return "python";
            case "js": return "javascript";
            case "ts": return "typescript";
            case "rb": return "ruby";
            case "rs": return "rust";
            case "sh": case "bash": case "zsh": return "bash";
            case "yml": case "yaml": return "yaml";
            case "md": case "markdown": return "markdown";
            case "java": case "json": case "xml": case "html":
            case "css": case "go": case "sql": case "c":
            case "cpp": case "h":
                return ext;
            default: return null;
        }
    }

    /** The original's byte label: decimal units, one decimal
     *  for MB and GB, whole KB. */
    public static String humanBytes(long bytes) {
        if (bytes >= 1_000_000_000L) {
            return String.format(Locale.US, "%.1f GB",
                bytes / 1e9);
        }
        if (bytes >= 1_000_000L) {
            return String.format(Locale.US, "%.1f MB",
                bytes / 1e6);
        }
        if (bytes >= 1_000L) {
            return String.format(Locale.US, "%.0f KB",
                bytes / 1e3);
        }
        return bytes + " B";
    }
}
