package net.itak.phoneagent;

import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.style.URLSpan;

import java.net.URI;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Link building for the update pop-up's changelog notes
 * (NG36). The original renders the notes with a markdown
 * text view whose link handler opens absolute http(s) URLs
 * in the browser and resolves relative URLs against the
 * releases base. Ours has no markdown view in the shell, so
 * this small builder does the live part of that job over a
 * plain TextView: markdown links ([label](url)) become
 * tappable spans showing the label, and bare http(s) URLs
 * become tappable spans showing the URL. Relative targets
 * resolve against the named update_release_base_url
 * setting. A URLSpan under LinkMovementMethod opens the
 * target through ACTION_VIEW, the same browser handoff.
 *
 * The original's legacy parseLinks pair is deliberately
 * not ported: the prep note records it as dead weight
 * compatibility code, and the live path is the markdown
 * renderer this mirrors.
 */
final class ChangelogLinks {
    private ChangelogLinks() {}

    private static final Pattern MARKDOWN_LINK =
        Pattern.compile("\\[([^\\]]+)\\]\\(([^)\\s]+)\\)");
    private static final Pattern BARE_URL =
        Pattern.compile("https?://[^\\s)]+");

    /** Resolve one link target: absolute http(s) passes
     *  through; anything else resolves against the base. */
    static String resolve(String url, String baseUrl) {
        if (url == null) return "";
        String u = url.trim();
        if (u.startsWith("http://") || u.startsWith("https://")) return u;
        if (baseUrl == null || baseUrl.isEmpty()) return u;
        try {
            return new URI(baseUrl).resolve(u).toString();
        } catch (Exception e) {
            return baseUrl + u;
        }
    }

    /** Build the tappable text for a notes body. */
    static CharSequence linkify(String text, String baseUrl) {
        SpannableStringBuilder out = new SpannableStringBuilder();
        Matcher m = MARKDOWN_LINK.matcher(text);
        int pos = 0;
        while (m.find()) {
            appendBareLinked(out, text.substring(pos, m.start()), baseUrl);
            int start = out.length();
            out.append(m.group(1));
            out.setSpan(new URLSpan(resolve(m.group(2), baseUrl)),
                start, out.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            pos = m.end();
        }
        appendBareLinked(out, text.substring(pos), baseUrl);
        return out;
    }

    private static void appendBareLinked(SpannableStringBuilder out,
                                         String segment, String baseUrl) {
        Matcher m = BARE_URL.matcher(segment);
        int pos = 0;
        while (m.find()) {
            out.append(segment, pos, m.start());
            int start = out.length();
            out.append(m.group());
            out.setSpan(new URLSpan(resolve(m.group(), baseUrl)),
                start, out.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            pos = m.end();
        }
        out.append(segment, pos, segment.length());
    }
}
