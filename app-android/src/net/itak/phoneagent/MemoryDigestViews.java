package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The NG26 cards on the Memory screen: the memory map
 * (folder-hub graph view data: hubs, node counts, and
 * the links between memories) and the consolidation
 * card (plans ready for review, the review dialog the
 * owner approves a digest in, and the live digests
 * with restore).
 *
 * Everything reads and writes the Rust core's NG26
 * seam, never a local copy. A digest replaces its
 * originals only from the review dialog's Approve
 * button: the dialog shows the built digest text in an
 * editable field, and the core re-checks the plan
 * fingerprint at approval, so approving a stale review
 * refuses in plain words and folds nothing.
 */
final class MemoryDigestViews {

    public static final String MAP_TITLE = "Memory map";
    public static final String MAP_EMPTY_LINE =
        "No memories are saved yet, so there is no map.";
    public static final String MAP_FAILED_LINE =
        "The memory map could not be built. Nothing was "
        + "changed.";

    public static final String CONSOLIDATION_TITLE =
        "Consolidation";
    public static final String CONSOLIDATION_OFF_LINE =
        "Consolidation is switched off in settings.";
    public static final String CONSOLIDATION_NONE_LINE =
        "No cluster of related memories is ready to fold "
        + "into a digest yet.";
    public static final String CONSOLIDATION_DUE_LINE =
        "A consolidation is ready for your review.";
    public static final String CONSOLIDATION_WAIT_LINE =
        "Plans are ready. The next review is due after "
        + "the consolidation period in settings.";

    private MemoryDigestViews() {}

    // ---- The map card -----------------------------------

    static View mapCard(final Activity act) {
        LinearLayout card = card(act);
        card.addView(header(act, MAP_TITLE));
        JSONObject data = parse(callGraph());
        if (data == null || !data.optBoolean("ok", false)) {
            card.addView(body(act, MAP_FAILED_LINE), gapLp(act));
            return card;
        }
        JSONArray hubs = data.optJSONArray("hubs");
        JSONArray nodes = data.optJSONArray("nodes");
        JSONArray links = data.optJSONArray("links");
        if (nodes == null || nodes.length() == 0) {
            card.addView(body(act, MAP_EMPTY_LINE), gapLp(act));
            return card;
        }
        // Node index to memory id, for the link lines.
        long[] idsByNode = new long[nodes.length()];
        for (int i = 0; i < nodes.length(); i++) {
            JSONObject n = nodes.optJSONObject(i);
            idsByNode[i] = n == null ? -1 : n.optLong("memory_id", -1);
        }
        if (hubs != null) {
            for (int i = 0; i < hubs.length(); i++) {
                JSONObject h = hubs.optJSONObject(i);
                if (h == null) continue;
                long size = h.optLong("size", 0);
                card.addView(body(act, "Hub " + h.optString("key", "")
                    + ": " + size + (size == 1 ? " memory" : " memories")),
                    gapLp(act));
            }
        }
        int linkCount = links == null ? 0 : links.length();
        card.addView(body(act, linkCount
            + (linkCount == 1 ? " link" : " links")
            + " between memories"), gapLp(act));
        if (links != null) {
            for (int i = 0; i < links.length(); i++) {
                JSONObject l = links.optJSONObject(i);
                if (l == null) continue;
                int a = l.optInt("a", -1);
                int b = l.optInt("b", -1);
                if (a < 0 || b < 0 || a >= idsByNode.length
                        || b >= idsByNode.length) continue;
                card.addView(body(act, "Memories #" + idsByNode[a]
                    + " and #" + idsByNode[b]
                    + " talk about the same things (strength "
                    + l.optDouble("strength", 0) + ")"), gapLp(act));
            }
        }
        return card;
    }

    // ---- The consolidation card ---------------------------

    static View consolidationCard(final Activity act,
                                  final Runnable onChanged) {
        LinearLayout card = card(act);
        card.addView(header(act, CONSOLIDATION_TITLE));
        JSONObject data = parse(callConsolidation());
        if (data == null || !data.optBoolean("ok", false)) {
            card.addView(body(act, MAP_FAILED_LINE), gapLp(act));
            return card;
        }
        if (!data.optBoolean("enabled", false)) {
            card.addView(body(act, CONSOLIDATION_OFF_LINE), gapLp(act));
            return card;
        }
        JSONArray plans = data.optJSONArray("plans");
        JSONArray digests = data.optJSONArray("digests");
        boolean hasPlans = plans != null && plans.length() > 0;
        boolean hasDigests = digests != null && digests.length() > 0;
        if (!hasPlans && !hasDigests) {
            card.addView(body(act, CONSOLIDATION_NONE_LINE), gapLp(act));
            return card;
        }
        if (hasPlans) {
            card.addView(body(act, data.optBoolean("due", false)
                ? CONSOLIDATION_DUE_LINE : CONSOLIDATION_WAIT_LINE),
                gapLp(act));
            for (int i = 0; i < plans.length(); i++) {
                JSONObject p = plans.optJSONObject(i);
                if (p != null) card.addView(planRow(act, p, onChanged),
                    gapLp(act));
            }
        }
        if (hasDigests) {
            for (int i = 0; i < digests.length(); i++) {
                JSONObject d = digests.optJSONObject(i);
                if (d != null) card.addView(digestRow(act, d, onChanged),
                    gapLp(act));
            }
        }
        return card;
    }

    private static View planRow(final Activity act,
                                final JSONObject plan,
                                final Runnable onChanged) {
        LinearLayout box = new LinearLayout(act);
        box.setOrientation(LinearLayout.VERTICAL);
        JSONArray ids = plan.optJSONArray("original_ids");
        int count = ids == null ? 0 : ids.length();
        TextView line = body(act, count + " related memories can fold "
            + "into one digest:");
        box.addView(line);
        TextView text = body(act, plan.optString("text", ""));
        box.addView(text, gapLp(act));
        TextView review = pill(act, "Review digest");
        review.setOnClickListener(v -> showReviewDialog(act, plan,
            onChanged));
        box.addView(review, gapLp(act));
        return box;
    }

    private static void showReviewDialog(final Activity act,
                                         final JSONObject plan,
                                         final Runnable onChanged) {
        final EditText field = new EditText(act);
        field.setText(plan.optString("text", ""));
        field.setTextColor(UiTheme.COLOR_TEXT);
        field.setHintTextColor(UiTheme.COLOR_MUTED);
        new AlertDialog.Builder(act)
            .setTitle("Review digest")
            .setMessage("Approving replaces the original "
                + "memories with this digest. The originals "
                + "stay saved under the digest and can be "
                + "restored from this screen.")
            .setView(field)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Approve digest", (dialog, which) -> {
                JSONArray ids = plan.optJSONArray("original_ids");
                StringBuilder csv = new StringBuilder();
                if (ids != null) {
                    for (int i = 0; i < ids.length(); i++) {
                        if (i > 0) csv.append(',');
                        csv.append(ids.optLong(i, -1));
                    }
                }
                String out;
                try {
                    out = Core.nativeMemoryConsolidate(
                        csv.toString(),
                        plan.optString("fingerprint", ""),
                        field.getText().toString());
                } catch (Throwable t) {
                    Core.nativeDiag("memory: consolidate from the "
                        + "memory screen failed: "
                        + t.getClass().getSimpleName());
                    showNote(act, MemoryActivity.SAVE_FAILED_LINE);
                    return;
                }
                JSONObject result = parse(out);
                if (result == null || !result.optBoolean("ok", false)) {
                    String error = result == null ? ""
                        : result.optString("error", "");
                    showNote(act, error.isEmpty()
                        ? MemoryActivity.SAVE_FAILED_LINE : error);
                    return;
                }
                Toast.makeText(act, "Digest saved.",
                    Toast.LENGTH_SHORT).show();
                if (onChanged != null) onChanged.run();
            })
            .show();
    }

    private static View digestRow(final Activity act,
                                  final JSONObject digest,
                                  final Runnable onChanged) {
        LinearLayout box = new LinearLayout(act);
        box.setOrientation(LinearLayout.VERTICAL);
        TextView text = body(act, digest.optString("text", ""));
        box.addView(text);
        JSONArray ids = digest.optJSONArray("original_ids");
        int count = ids == null ? 0 : ids.length();
        TextView meta = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        meta.setText("Digest of " + count
            + (count == 1 ? " memory" : " memories") + " \u00B7 "
            + MemoryActivity.dateWord(digest.optLong("created_unix", 0)));
        meta.setLayoutParams(gapLp(act));
        box.addView(meta);
        final long id = digest.optLong("id", -1);
        TextView restore = pill(act, "Restore originals");
        restore.setOnClickListener(v -> new AlertDialog.Builder(act)
            .setMessage("Bring back the " + count
                + " original memories folded into this digest? "
                + "An unedited digest is removed; an edited one "
                + "stays as its own memory.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Restore", (dialog, which) -> {
                String out;
                try {
                    out = Core.nativeMemoryRestoreOriginals(id);
                } catch (Throwable t) {
                    Core.nativeDiag("memory: restore from the "
                        + "memory screen failed: "
                        + t.getClass().getSimpleName());
                    showNote(act, MemoryActivity.SAVE_FAILED_LINE);
                    return;
                }
                JSONObject result = parse(out);
                if (result == null || !result.optBoolean("ok", false)) {
                    String error = result == null ? ""
                        : result.optString("error", "");
                    showNote(act, error.isEmpty()
                        ? MemoryActivity.SAVE_FAILED_LINE : error);
                    return;
                }
                Toast.makeText(act, "Originals restored.",
                    Toast.LENGTH_SHORT).show();
                if (onChanged != null) onChanged.run();
            })
            .show());
        box.addView(restore, gapLp(act));
        return box;
    }

    // ---- Seam reads -------------------------------------

    private static String callGraph() {
        try {
            return Core.nativeMemoryGraphJson();
        } catch (Throwable t) {
            Core.nativeDiag("memory: graph read failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    private static String callConsolidation() {
        try {
            return Core.nativeMemoryConsolidationJson();
        } catch (Throwable t) {
            Core.nativeDiag("memory: consolidation read failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    private static JSONObject parse(String json) {
        if (json == null || json.isEmpty()) return null;
        try {
            return new JSONObject(json);
        } catch (Throwable t) {
            return null;
        }
    }

    // ---- Small building blocks ---------------------------

    private static void showNote(Activity act, String line) {
        new AlertDialog.Builder(act)
            .setMessage(line)
            .setPositiveButton("OK", null)
            .show();
    }

    private static LinearLayout card(Activity act) {
        LinearLayout card = new LinearLayout(act);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(act, UiTheme.PAD_CARD);
        card.setPadding(p, p, p, p);
        return card;
    }

    private static TextView header(Activity act, String title) {
        TextView header = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        header.setText(title);
        return header;
    }

    private static TextView body(Activity act, String text) {
        TextView body = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        body.setText(text);
        body.setLineSpacing(0, 1.3f);
        return body;
    }

    private static TextView pill(Activity act, String label) {
        TextView btn = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        btn.setText(label);
        btn.setContentDescription(label);
        int h = UiTheme.dp(act, UiTheme.GAP);
        btn.setPadding(h, h, h, h);
        return btn;
    }

    private static LinearLayout.LayoutParams gapLp(Activity act) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        return lp;
    }
}
