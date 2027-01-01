package net.itak.phoneagent.runui;

/**
 * The live write card's reading of a still-streaming tool
 * call (0.36.144): from the partial arguments JSON of a
 * Write, Edit, MultiEdit, or ApplyPatch call, the file
 * path when it has arrived and the count of completed
 * content lines so far. The information shape is the
 * original's LiveCode preview: read string fields out of
 * incomplete JSON without repairing or executing it, count
 * only completed lines (a growing last line is not a
 * finished line), and say "File name arriving..." while
 * the path field has not landed yet.
 *
 * Pure string work, no Android and no JSON library, so the
 * standalone suite can pin the partial shapes.
 */
public final class WritePreview {
    private WritePreview() {}

    /** The wording while the path field has not arrived. */
    public static final String PATH_ARRIVING = "File name arriving...";

    /** Arguments longer than this are not scanned: the
     *  card says its count is partial instead. */
    static final int MAX_ARGUMENTS = 1_000_000;

    /** One call's preview facts. */
    public static final class Draft {
        /** The file path, or null while it has not arrived. */
        public final String path;
        /** Completed content lines so far. */
        public final int lines;
        /** True when the content string is still open (the
         *  call is still streaming). */
        public final boolean writing;
        /** True when the arguments ran past the scan cap. */
        public final boolean limited;
        /** The last completed lines of the content, oldest
         *  first, at most TAIL_LINES of them: the card's
         *  preview tail. */
        public final String[] tail;

        Draft(String path, int lines, boolean writing, boolean limited,
              String[] tail) {
            this.path = path;
            this.lines = lines;
            this.writing = writing;
            this.limited = limited;
            this.tail = tail;
        }

        /** The path line the card shows. */
        public String pathLabel() {
            return path == null || path.isEmpty() ? PATH_ARRIVING : path;
        }
    }

    /** True for the write family the card previews. */
    public static boolean isWriteTool(String name) {
        return "Write".equals(name) || "Edit".equals(name)
            || "MultiEdit".equals(name) || "ApplyPatch".equals(name);
    }

    /**
     * The preview for one call's arguments as they stand,
     * complete or still streaming. Null when the tool is
     * not in the write family.
     */
    public static Draft parse(String toolName, String argumentsJson) {
        if (!isWriteTool(toolName)) return null;
        String args = argumentsJson == null ? "" : argumentsJson;
        boolean limited = args.length() > MAX_ARGUMENTS;
        String scan = limited ? args.substring(0, MAX_ARGUMENTS) : args;
        Fields f = fields(scan);
        String path = firstComplete(f, "file_path");
        if (path == null) path = firstComplete(f, "path");
        String content;
        boolean contentComplete;
        if ("Write".equals(toolName)) {
            Field c = first(f, "content");
            content = c == null ? "" : c.text;
            contentComplete = c != null && c.complete;
        } else if ("ApplyPatch".equals(toolName)) {
            Field c = first(f, "patch");
            content = c == null ? "" : c.text;
            contentComplete = c != null && c.complete;
            if (path == null) path = patchPath(content);
        } else {
            // Edit and MultiEdit: the new text is what is
            // being written; the first new_string field is
            // the preview's content.
            Field c = first(f, "new_string");
            content = c == null ? "" : c.text;
            contentComplete = c != null && c.complete;
        }
        int lines = completedLines(content);
        return new Draft(path, lines, !contentComplete, limited,
            tailLines(content));
    }

    /** How many completed lines the card's tail shows. */
    static final int TAIL_LINES = 6;

    /**
     * The last TAIL_LINES completed lines of a content
     * text: everything up to the final newline counts as
     * completed; the still-growing last line is left out,
     * matching the line count's rule.
     */
    static String[] tailLines(String content) {
        if (content == null) return new String[0];
        int lastNl = content.lastIndexOf('\n');
        if (lastNl < 0) return new String[0];
        String done = content.substring(0, lastNl);
        String[] all = done.split("\n", -1);
        int from = Math.max(0, all.length - TAIL_LINES);
        String[] out = new String[all.length - from];
        System.arraycopy(all, from, out, 0, out.length);
        return out;
    }

    /** Newline count of a text: a line is complete only
     *  when its newline has arrived. */
    static int completedLines(String text) {
        int n = 0;
        for (int i = 0; i < text.length(); i++) {
            if (text.charAt(i) == '\n') n++;
        }
        return n;
    }

    /** The file a patch names first: the "*** Add File:",
     *  "*** Update File:", or "*** Delete File:" header's
     *  path. Null when the patch names none yet. */
    static String patchPath(String patch) {
        if (patch == null) return null;
        String[] markers = {"*** Add File:", "*** Update File:",
            "*** Delete File:"};
        for (String line : patch.split("\n")) {
            String t = line.trim();
            for (String m : markers) {
                if (t.startsWith(m)) {
                    String p = t.substring(m.length()).trim();
                    if (!p.isEmpty()) return p;
                }
            }
        }
        return null;
    }

    // ---- The tolerant field scan ---------------------------

    /** One string field read from partial JSON. */
    static final class Field {
        final String key;
        final String text;
        /** True when the string's closing quote arrived. */
        final boolean complete;

        Field(String key, String text, boolean complete) {
            this.key = key;
            this.text = text;
            this.complete = complete;
        }
    }

    /** The fields of one arguments text, in arrival order. */
    static final class Fields {
        final java.util.List<Field> all = new java.util.ArrayList<Field>();
    }

    private static Field first(Fields f, String key) {
        for (Field field : f.all) {
            if (field.key.equals(key)) return field;
        }
        return null;
    }

    private static String firstComplete(Fields f, String key) {
        Field field = first(f, key);
        return field != null && field.complete ? field.text : null;
    }

    /**
     * Read the string fields out of possibly incomplete
     * JSON: keys at depth 1, plus old_string and
     * new_string at depth 2 (MultiEdit's edits array).
     * Escapes decode; a string cut off mid-escape or
     * mid-text yields what decoded, marked incomplete.
     * This reads, never repairs: malformed input simply
     * yields fewer fields.
     */
    static Fields fields(String json) {
        Fields out = new Fields();
        int i = 0;
        // Depth counts object braces only (the original's
        // convention): the root object is depth 1, and an
        // object inside an array (MultiEdit's edits) is
        // depth 2, which is where old_string and new_string
        // live for that tool.
        int depth = 0;
        int n = json.length();
        while (i < n) {
            char c = json.charAt(i);
            if (c == '{') { depth++; i++; continue; }
            if (c == '}') { depth--; i++; continue; }
            if (c != '"') { i++; continue; }
            // A string: decode it.
            StringBuilder sb = new StringBuilder();
            i++;
            boolean closed = false;
            while (i < n) {
                char ch = json.charAt(i++);
                if (ch == '"') { closed = true; break; }
                if (ch != '\\') { sb.append(ch); continue; }
                if (i >= n) break;
                char esc = json.charAt(i++);
                switch (esc) {
                    case 'n': sb.append('\n'); break;
                    case 'r': sb.append('\r'); break;
                    case 't': sb.append('\t'); break;
                    case 'b': sb.append('\b'); break;
                    case 'f': sb.append('\f'); break;
                    case '"': sb.append('"'); break;
                    case '\\': sb.append('\\'); break;
                    case '/': sb.append('/'); break;
                    case 'u': {
                        if (i + 4 > n) { i = n; break; }
                        try {
                            int v = Integer.parseInt(
                                json.substring(i, i + 4), 16);
                            sb.append((char) v);
                            i += 4;
                        } catch (NumberFormatException e) {
                            i = n;
                        }
                        break;
                    }
                    default:
                        // An escape this reader does not
                        // know: stop decoding this string.
                        i = n;
                        break;
                }
            }
            if (!closed && i >= n && sb.length() == 0) break;
            String key = sb.toString();
            // A field key is followed by a colon; a value
            // string is not (its next token is a comma, a
            // brace, or the end).
            int j = i;
            while (j < n && Character.isWhitespace(json.charAt(j))) j++;
            boolean isKey = j < n && json.charAt(j) == ':';
            if (!isKey) continue;
            boolean wanted = depth == 1
                || (depth == 2 && ("old_string".equals(key)
                    || "new_string".equals(key)));
            if (!wanted) continue;
            // The value: only string values are read, and
            // the value is decoded inline here so its
            // content is never rescanned as keys.
            j++;
            while (j < n && Character.isWhitespace(json.charAt(j))) j++;
            if (j >= n || json.charAt(j) != '"') continue;
            i = j;
            StringBuilder vb = new StringBuilder();
            i++;
            boolean vClosed = false;
            while (i < n) {
                char ch = json.charAt(i++);
                if (ch == '"') { vClosed = true; break; }
                if (ch != '\\') { vb.append(ch); continue; }
                if (i >= n) break;
                char esc = json.charAt(i++);
                switch (esc) {
                    case 'n': vb.append('\n'); break;
                    case 'r': vb.append('\r'); break;
                    case 't': vb.append('\t'); break;
                    case 'b': vb.append('\b'); break;
                    case 'f': vb.append('\f'); break;
                    case '"': vb.append('"'); break;
                    case '\\': vb.append('\\'); break;
                    case '/': vb.append('/'); break;
                    case 'u': {
                        if (i + 4 > n) { i = n; break; }
                        try {
                            int v = Integer.parseInt(
                                json.substring(i, i + 4), 16);
                            vb.append((char) v);
                            i += 4;
                        } catch (NumberFormatException e) {
                            i = n;
                        }
                        break;
                    }
                    default:
                        i = n;
                        break;
                }
            }
            out.all.add(new Field(key, vb.toString(), vClosed));
        }
        return out;
    }
}
