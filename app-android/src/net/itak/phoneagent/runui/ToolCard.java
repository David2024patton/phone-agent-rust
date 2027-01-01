package net.itak.phoneagent.runui;

import android.app.Activity;
import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.R;
import net.itak.phoneagent.ToolRecordSheet;
import net.itak.phoneagent.UiSettings;
import net.itak.phoneagent.UiTheme;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.Map;

/**
 * One tool call as a card in the chat run flow, in the same
 * visual family as the Work summary and Verification cards: a
 * grey rounded card, a drawn glyph tile at the left of the
 * header, the tool's plain title, and a proof chip on the
 * right carrying what the run ledger says happened, in plain
 * words. The body shows the most telling input in one or two
 * lines, then the result, cut to a few lines. The whole card
 * is tappable and opens the full record sheet.
 *
 * A folded group of consecutive calls of the same tool is one
 * card titled with the count; its tap opens a sheet listing
 * each call's own record.
 *
 * Older records may carry no proof word and no error flag:
 * the chip then stays hidden rather than guessing.
 */
public final class ToolCard {
    private ToolCard() {}

    public static final String PROOF_EXECUTED = "executed";
    public static final String PROOF_DRAFTED = "drafted";
    public static final String PROOF_REFUSED = "refused";
    public static final String PROOF_DENIED = "denied";
    public static final String PROOF_ERROR = "error";

    private static final int INPUT_MAX_LINES = 2;
    private static final int RESULT_MAX_LINES = 3;

    // The argument keys that tell a reader what a call was
    // about, in the order to try them. Anything else falls
    // back to a compact rendering of the whole arguments.
    private static final String[] TELLING_KEYS = {
        "query", "url", "expression", "time", "datetime", "date",
        "title", "label", "text", "message", "path", "command",
        "address", "name", "input",
    };

    /** One card for one tool event. */
    public static View fromEvent(Context ctx, JSONObject event,
                                 Map<String, String> titles) {
        String name = event == null ? "" : event.optString("name", "");
        String title = titleFor(name, titles);
        LinearLayout card = buildCard(ctx, title,
            proofWord(event), proofLabel(proofWord(event)));
        if (event != null) {
            String rung = rungLine(event);
            if (rung != null) {
                card.addView(bodyLine(ctx, rung, INPUT_MAX_LINES,
                    UiTheme.COLOR_MUTED));
            }
            String approval = approvalLine(event);
            if (approval != null) {
                card.addView(bodyLine(ctx, approval, INPUT_MAX_LINES,
                    UiTheme.COLOR_MUTED));
            }
            String input = summaryInput(event);
            if (!input.isEmpty()) {
                card.addView(bodyLine(ctx, input, INPUT_MAX_LINES,
                    UiTheme.COLOR_TEXT));
            }
            String result = event.optString("result", "");
            if (!result.isEmpty()) {
                card.addView(bodyLine(ctx, result, RESULT_MAX_LINES,
                    UiTheme.COLOR_MUTED));
                View thumb = CaptureThumb.build(ctx, result);
                if (thumb != null) card.addView(thumb);
            }
            // The duration stamp (0.36.144): shown only when
            // the event carries a measured duration, which
            // refused and stopped calls never do.
            if (event.has("duration_ms")) {
                String stamp = RunFacts.durationStamp(
                    event.optLong("duration_ms", -1));
                if (!stamp.isEmpty()) {
                    card.addView(bodyLine(ctx, "Took " + stamp,
                        1, UiTheme.COLOR_MUTED));
                }
            }
            // The failure box (0.36.144): a failed call says
            // what failed, the cause in plain words, and
            // what fixes it, in place on its own card. The
            // wording is FailureGuidance's, the same the
            // record sheet shows.
            if (FailureGuidance.isFailure(
                    event.optBoolean("is_error", false),
                    event.optString("proof", ""),
                    event.optString("approval", ""),
                    event.optString("result", ""))) {
                FailureGuidance.Box box = FailureGuidance.box(
                    name, result,
                    event.optString("proof", ""),
                    event.optString("approval", ""));
                LinearLayout boxView = new LinearLayout(ctx);
                boxView.setOrientation(LinearLayout.VERTICAL);
                boxView.setBackground(UiTheme.pill(ctx,
                    UiTheme.COLOR_WARNING_BG));
                int bp = UiTheme.dp(ctx, 8);
                boxView.setPadding(bp, bp, bp, bp);
                boxView.setLayoutParams(RunUi.belowGap(ctx));
                TextView head = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_PALE_RED, true);
                head.setText(box.headline);
                boxView.addView(head);
                if (!box.cause.isEmpty()) {
                    TextView cause = UiTheme.text(ctx,
                        UiTheme.TEXT_SMALL, UiTheme.COLOR_TEXT, false);
                    cause.setText(box.cause);
                    boxView.addView(cause);
                }
                if (!box.guidance.isEmpty()) {
                    TextView guide = UiTheme.text(ctx,
                        UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
                    guide.setText(box.guidance);
                    boxView.addView(guide);
                }
                card.addView(boxView);
            }
            final JSONObject held = event;
            final String heldTitle = title;
            card.setOnClickListener(v -> {
                if (ctx instanceof Activity) {
                    ToolRecordSheet.show((Activity) ctx, held, heldTitle);
                }
            });
            card.setContentDescription(title + " tool record");
        }
        return card;
    }

    /** One folded card for a group of same-tool calls. The
     *  caller passes the events the group covers, in order. */
    public static View fromGroup(Context ctx, String name, int count,
                                 JSONArray events,
                                 Map<String, String> titles) {
        String title = titleFor(name, titles);
        LinearLayout card = buildCard(ctx,
            title + " x" + count, null, null);
        TextView line = bodyLine(ctx,
            count + " calls folded together. Tap to see each call.",
            INPUT_MAX_LINES, UiTheme.COLOR_MUTED);
        card.addView(line);
        final JSONArray heldEvents = events;
        final String heldTitle = title;
        final Map<String, String> heldTitles = titles;
        card.setOnClickListener(v -> {
            if (ctx instanceof Activity) {
                ToolRecordSheet.showGroup((Activity) ctx, heldTitle,
                    heldEvents, heldTitles);
            }
        });
        card.setContentDescription(title + " tool records, "
            + count + " calls");
        return card;
    }

    // The approval words a tool event can carry (Phase 7),
    // each with the plain line the card and the record sheet
    // print for it. "not_asked" prints nothing: no ask
    // happened, so there is nothing to report.
    public static final String APPROVAL_NOT_ASKED = "not_asked";
    public static final String APPROVAL_ALLOWED_ONCE = "allowed_once";
    public static final String APPROVAL_ALWAYS_ALLOW = "always_allow";
    public static final String APPROVAL_STANDING_ANSWER = "standing_answer";
    public static final String APPROVAL_AUTO_CONTINUED = "auto_continued";
    public static final String APPROVAL_DENIED_ONCE = "denied_once";
    public static final String APPROVAL_ALWAYS_DENY = "always_deny";
    public static final String APPROVAL_EXPIRED = "expired_unanswered";
    public static final String APPROVAL_BLOCKED = "blocked";

    /**
     * The rung line for an event ("Rung: Confirm risky
     * actions"), from the event's own "rung" value. Null when
     * the event carries no usable rung (older runs), so the
     * caller prints nothing instead of guessing.
     */
    public static String rungLine(JSONObject event) {
        if (event == null || !event.has("rung")) return null;
        int rung = event.optInt("rung", -1);
        if (rung < 0 || rung >= UiSettings.RUNG_NAMES.length) return null;
        return "Rung: " + UiSettings.RUNG_NAMES[rung];
    }

    /**
     * The approval line for an event, from its "approval"
     * word. Null when the word is absent, is "not_asked", or
     * is not one of the fixed words, so nothing is claimed for
     * records that do not say.
     */
    public static String approvalLine(JSONObject event) {
        if (event == null) return null;
        String word = event.optString("approval", "");
        if (word == null || word.isEmpty()
                || APPROVAL_NOT_ASKED.equals(word)) return null;
        if (APPROVAL_ALLOWED_ONCE.equals(word)) return "You allowed this once";
        if (APPROVAL_ALWAYS_ALLOW.equals(word)) return "You said always allow";
        if (APPROVAL_STANDING_ANSWER.equals(word)) {
            return "A standing answer decided this";
        }
        if (APPROVAL_AUTO_CONTINUED.equals(word)) {
            return "No answer in time; it went ahead under auto-continue";
        }
        if (APPROVAL_DENIED_ONCE.equals(word)) return "You said no";
        if (APPROVAL_ALWAYS_DENY.equals(word)) return "You said always deny";
        if (APPROVAL_EXPIRED.equals(word)) {
            return "No answer in time; it did not run";
        }
        if (APPROVAL_BLOCKED.equals(word)) {
            return "Blocked by the safety floor";
        }
        return null;
    }

    /** The plain title for a tool name: the settings title
     *  when the map carries one, else the raw name. */
    public static String titleFor(String name,
                                  Map<String, String> titles) {
        if (name == null || name.isEmpty()) return "";
        if (titles != null) {
            String t = titles.get(name);
            if (t != null && !t.isEmpty()) return t;
        }
        return name;
    }

    /**
     * The proof word for an event: its own "proof" value when
     * it carries one, "error" when only the error flag is set,
     * and null when the record says neither (older records),
     * so the caller can hide the chip instead of inventing one.
     */
    public static String proofWord(JSONObject event) {
        if (event == null) return null;
        String proof = event.optString("proof", "");
        if (proof != null && !proof.isEmpty()) return proof;
        if (event.optBoolean("is_error", false)) return PROOF_ERROR;
        return null;
    }

    /** The chip wording for a proof word, in plain form. An
     *  unknown word is shown as it stands, first letter upper. */
    public static String proofLabel(String proof) {
        if (proof == null || proof.isEmpty()) return null;
        if (PROOF_EXECUTED.equals(proof)) return "Executed";
        if (PROOF_DRAFTED.equals(proof)) return "Draft opened, not sent";
        if (PROOF_REFUSED.equals(proof)) return "Refused";
        if (PROOF_DENIED.equals(proof)) return "You said no";
        if (PROOF_ERROR.equals(proof)) return "Error";
        return Character.toUpperCase(proof.charAt(0)) + proof.substring(1);
    }

    /**
     * The one telling input line for an event: the first of
     * the telling argument keys that carries a plain value,
     * else a compact rendering of the whole arguments object.
     * An event whose arguments are a plain string shows that
     * string.
     */
    public static String summaryInput(JSONObject event) {
        if (event == null) return "";
        Object args = event.opt("arguments");
        if (args == null || args == JSONObject.NULL) return "";
        if (args instanceof JSONObject) {
            JSONObject obj = (JSONObject) args;
            for (String key : TELLING_KEYS) {
                Object v = obj.opt(key);
                if (v == null || v == JSONObject.NULL) continue;
                if (v instanceof JSONObject || v instanceof JSONArray) {
                    continue;
                }
                String s = String.valueOf(v).trim();
                if (!s.isEmpty()) return s;
            }
            return obj.toString();
        }
        return String.valueOf(args).trim();
    }

    private static LinearLayout buildCard(Context ctx, String title,
                                          String proof, String chipLabel) {
        LinearLayout card = RunUi.card(ctx);

        LinearLayout header = new LinearLayout(ctx);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.addView(RunUi.circle(ctx, RunUi.COLOR_CIRCLE_BLUE_BG,
            UiTheme.iconView(ctx, R.drawable.ic_code, RunUi.GLYPH_DP,
                UiTheme.COLOR_ON_ACCENT)));

        TextView titleView = UiTheme.text(ctx, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        titleView.setText(title);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        tlp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        titleView.setLayoutParams(tlp);
        header.addView(titleView);

        if (chipLabel != null) {
            TextView chip = RunUi.pillLabel(ctx, chipLabel,
                RunUi.COLOR_CIRCLE_GREY, UiTheme.COLOR_TEXT, true);
            LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            clp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
            chip.setLayoutParams(clp);
            header.addView(chip);
        }
        card.addView(header);
        return card;
    }

    private static TextView bodyLine(Context ctx, String text, int maxLines,
                                     int color) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_SMALL, color, false);
        t.setText(text);
        t.setMaxLines(maxLines);
        t.setEllipsize(android.text.TextUtils.TruncateAt.END);
        t.setLineSpacing(0, 1.3f);
        t.setLayoutParams(RunUi.belowGap(ctx));
        return t;
    }
}
