package net.itak.phoneagent;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The content box family (0.36.139): the pure decisions
 * behind the boxes a conversation renders content in, so
 * nothing lands in a chat as a raw dump. Every kind of
 * content gets its own box type, each box type its own
 * module: this class only decides which box a piece of
 * content belongs in and computes the small pure facts
 * the boxes render (preview lines, a sheet's first rows,
 * a file's kind). The views themselves live in their own
 * classes (CodeBlockView, SiteBoxView, DiagramBoxView,
 * PictureBoxView, PdfBoxView, SheetBoxView, FileBoxView).
 *
 * Pure Java, no Android types, so the decisions can be
 * tested off device.
 */
public final class ContentBoxes {
    private ContentBoxes() {}

    /** The box kinds a piece of content can land in. */
    public enum BoxKind { CODE, SITE, DIAGRAM, PICTURE, PDF, SHEET, FILE }

    // ---- Fenced blocks ------------------------------------

    /**
     * Which box a fenced block lands in. A block tagged
     * html (or whose content plainly is a page) is a
     * site; a block tagged svg, or whose content is an
     * SVG document, is a diagram; everything else is
     * code. Mermaid fences land in the code box on
     * purpose: no mermaid renderer ships in the app, so
     * a diagram box for them would be a fake road. The
     * DRIFT for 0.36.139 names that remainder.
     */
    public static BoxKind boxKindForBlock(String language, String code) {
        String lang = language == null ? ""
            : language.trim().toLowerCase(Locale.US);
        if ("html".equals(lang) || "htm".equals(lang)
                || looksLikePage(code)) {
            return BoxKind.SITE;
        }
        if ("svg".equals(lang) || isSvgContent(code)) {
            return BoxKind.DIAGRAM;
        }
        return BoxKind.CODE;
    }

    /** True when the content plainly is a web page: it
     *  opens with a doctype or an html tag. */
    public static boolean looksLikePage(String code) {
        if (code == null) return false;
        String t = code.trim().toLowerCase(Locale.US);
        return t.startsWith("<!doctype html") || t.startsWith("<html");
    }

    /** True when the content is an SVG document, with or
     *  without an XML prolog in front of it. */
    public static boolean isSvgContent(String code) {
        if (code == null) return false;
        String t = code.trim().toLowerCase(Locale.US);
        if (t.startsWith("<svg")) return true;
        return t.startsWith("<?xml") && t.contains("<svg");
    }

    // ---- Page body facts --------------------------------

    /**
     * True when a page has a body a browser can render
     * something from (0.36.141). The separating case is
     * the cut-off page: a reply that ran out of room
     * mid-head, so the document is a head whose style
     * element never closes and no body ever starts. An
     * HTML parser never leaves an unclosed raw-text
     * element (style, script, title), so the body stays
     * empty and every renderer, the box preview, the
     * in-app full view, and the phone's browser alike,
     * shows a blank white rectangle for a page that is
     * not there. The site box asks this before offering
     * a preview, and says the page arrived cut off
     * instead of presenting the white rectangle as the
     * page.
     *
     * The rule follows the parser: a body tag means a
     * body exists, even when a script is what fills it;
     * content after a closed head is body content; with
     * neither, only text the parser would move out of
     * the head counts, and an unclosed raw-text element
     * swallows everything after it.
     */
    public static boolean hasRenderableBody(String html) {
        if (html == null) return false;
        String t = html.toLowerCase(Locale.US);
        if (t.trim().isEmpty()) return false;
        if (hasTagOpen(t, "body")) return true;
        int headEnd = t.indexOf("</head>");
        if (headEnd >= 0) {
            return !t.substring(headEnd + "</head>".length())
                .trim().isEmpty();
        }
        return headTextRenders(t);
    }

    /** True when the tag opens at a word boundary:
     *  "<body" followed by whitespace, a slash, or the
     *  tag's own close angle, so "<bodytext" does not
     *  count. */
    private static boolean hasTagOpen(String t, String name) {
        String needle = "<" + name;
        int i = t.indexOf(needle);
        while (i >= 0) {
            int after = i + needle.length();
            if (after >= t.length()) return true;
            char c = t.charAt(after);
            if (c == '>' || c == '/' || Character.isWhitespace(c)) {
                return true;
            }
            i = t.indexOf(needle, i + 1);
        }
        return false;
    }

    /**
     * The no-body, no-head-close road of
     * hasRenderableBody: walk the document the way the
     * parser would. Whole elements the head can hold
     * (title, style, script) are stepped over, tags are
     * stepped over, and any real text left over is what
     * the parser would move into the body and render.
     * An unclosed title, style, or script ends the
     * walk: everything after it is that element's raw
     * text and never renders.
     */
    private static boolean headTextRenders(String t) {
        StringBuilder text = new StringBuilder();
        int i = 0;
        int n = t.length();
        while (i < n) {
            if (t.charAt(i) != '<') {
                text.append(t.charAt(i));
                i++;
                continue;
            }
            if (t.startsWith("<!--", i)) {
                int endComment = t.indexOf("-->", i + 4);
                if (endComment < 0) break;
                i = endComment + 3;
                continue;
            }
            String raw = rawTextTagAt(t, i);
            if (raw != null) {
                int close = t.indexOf("</" + raw, i + 1);
                if (close < 0) break;
                int gt = t.indexOf('>', close);
                i = gt < 0 ? n : gt + 1;
                continue;
            }
            int gt = t.indexOf('>', i);
            if (gt < 0) break;
            i = gt + 1;
        }
        return !text.toString().trim().isEmpty();
    }

    /** The raw-text element name (title, style, script)
     *  whose open tag starts at i, or null. */
    private static String rawTextTagAt(String t, int i) {
        String[] names = {"title", "style", "script"};
        for (String name : names) {
            String needle = "<" + name;
            if (t.startsWith(needle, i)) {
                int after = i + needle.length();
                if (after >= t.length()) return name;
                char c = t.charAt(after);
                if (c == '>' || c == '/' || Character.isWhitespace(c)) {
                    return name;
                }
            }
        }
        return null;
    }

    // ---- Code preview facts --------------------------------

    /** The number of lines in a block of code, counting
     *  a trailing newline as ending the last line rather
     *  than starting a new empty one. */
    public static int lineCount(String code) {
        if (code == null || code.isEmpty()) return 0;
        int lines = 1;
        for (int i = 0; i < code.length(); i++) {
            if (code.charAt(i) == '\n') lines++;
        }
        if (code.endsWith("\n")) lines--;
        return lines;
    }

    /** The first maxLines lines of the code, whole. */
    public static String firstLines(String code, int maxLines) {
        if (code == null) return "";
        if (maxLines <= 0) return "";
        int seen = 0;
        for (int i = 0; i < code.length(); i++) {
            if (code.charAt(i) == '\n') {
                seen++;
                if (seen >= maxLines) return code.substring(0, i);
            }
        }
        return code;
    }

    /** True when the code has more lines than a preview
     *  of maxLines would show. */
    public static boolean hasMoreLines(String code, int maxLines) {
        return lineCount(code) > maxLines;
    }

    // ---- Files ----------------------------------------------

    /** Extensions a reply's file reference can name: the
     *  ones a box exists for, plus the common file kinds
     *  the generic file box covers. A word in prose that
     *  merely ends in one of these is still only a
     *  candidate: the renderer checks the file exists
     *  before any box is built, and leaves the text
     *  standing when it does not. */
    private static final String[] KNOWN_EXTENSIONS = {
        "pdf",
        "csv", "tsv",
        "png", "jpg", "jpeg", "gif", "webp", "bmp",
        "svg",
        "txt", "md", "json", "html", "htm", "xml",
        "zip", "apk",
        "mp3", "wav", "m4a", "ogg",
        "mp4", "mov", "webm",
        "doc", "docx", "xls", "xlsx", "ppt", "pptx",
    };

    /** The extension of a file name or path, lower case,
     *  no dot; empty when there is none. */
    public static String extensionOf(String name) {
        if (name == null) return "";
        String base = name;
        int slash = Math.max(base.lastIndexOf('/'),
            base.lastIndexOf('\\'));
        if (slash >= 0) base = base.substring(slash + 1);
        int dot = base.lastIndexOf('.');
        if (dot <= 0 || dot == base.length() - 1) return "";
        return base.substring(dot + 1).toLowerCase(Locale.US);
    }

    /** True when a target names a file kind a box can
     *  cover, by its extension. */
    public static boolean isKnownFileTarget(String target) {
        String ext = extensionOf(target);
        if (ext.isEmpty()) return false;
        for (String known : KNOWN_EXTENSIONS) {
            if (known.equals(ext)) return true;
        }
        return false;
    }

    /** Which box a file lands in, by its name. An html
     *  file is a generic file here, not a site: the site
     *  box is for pages written into a reply, and a file
     *  on disk opens through the file doors. */
    public static BoxKind fileKindFor(String name) {
        String ext = extensionOf(name);
        if ("pdf".equals(ext)) return BoxKind.PDF;
        if ("csv".equals(ext) || "tsv".equals(ext)) {
            return BoxKind.SHEET;
        }
        if ("png".equals(ext) || "jpg".equals(ext)
                || "jpeg".equals(ext) || "gif".equals(ext)
                || "webp".equals(ext) || "bmp".equals(ext)) {
            return BoxKind.PICTURE;
        }
        if ("svg".equals(ext)) return BoxKind.DIAGRAM;
        return BoxKind.FILE;
    }

    /** The file name at the end of a path. */
    public static String baseName(String path) {
        if (path == null) return "";
        int slash = Math.max(path.lastIndexOf('/'),
            path.lastIndexOf('\\'));
        return slash >= 0 ? path.substring(slash + 1) : path;
    }

    // ---- Sheet preview ---------------------------------------

    /** The delimiter a sheet preview reads with: tab for
     *  a .tsv name or a tabbed first line, comma else. */
    public static char delimiterFor(String name, String firstLine) {
        if ("tsv".equals(extensionOf(name))) return '\t';
        if (firstLine != null && firstLine.indexOf('\t') >= 0
                && firstLine.indexOf(',') < 0) {
            return '\t';
        }
        return ',';
    }

    /**
     * The first rows of a delimited sheet, as cell text:
     * at most maxRows rows and maxCols cells per row.
     * Quoted cells keep their commas; a doubled quote
     * inside a quoted cell reads as one quote. Rows are
     * split on newlines outside quotes, so a quoted cell
     * carrying a newline stays in its row.
     */
    public static List<List<String>> sheetPreview(String text,
            int maxRows, int maxCols, char delim) {
        List<List<String>> rows = new ArrayList<>();
        if (text == null || maxRows <= 0 || maxCols <= 0) {
            return rows;
        }
        List<String> row = new ArrayList<>();
        StringBuilder cell = new StringBuilder();
        boolean inQuotes = false;
        int i = 0;
        int n = text.length();
        while (i < n && rows.size() < maxRows) {
            char c = text.charAt(i);
            if (inQuotes) {
                if (c == '"') {
                    if (i + 1 < n && text.charAt(i + 1) == '"') {
                        cell.append('"');
                        i += 2;
                        continue;
                    }
                    inQuotes = false;
                    i++;
                    continue;
                }
                cell.append(c);
                i++;
                continue;
            }
            if (c == '"' && cell.length() == 0) {
                inQuotes = true;
                i++;
                continue;
            }
            if (c == delim) {
                if (row.size() < maxCols) {
                    row.add(cell.toString());
                }
                cell.setLength(0);
                i++;
                continue;
            }
            if (c == '\n' || c == '\r') {
                if (c == '\r' && i + 1 < n
                        && text.charAt(i + 1) == '\n') {
                    i++;
                }
                if (row.size() < maxCols) {
                    row.add(cell.toString());
                }
                cell.setLength(0);
                rows.add(row);
                row = new ArrayList<>();
                i++;
                continue;
            }
            cell.append(c);
            i++;
        }
        if (rows.size() < maxRows
                && (cell.length() > 0 || !row.isEmpty())) {
            if (row.size() < maxCols) {
                row.add(cell.toString());
            }
            rows.add(row);
        }
        return rows;
    }
}
