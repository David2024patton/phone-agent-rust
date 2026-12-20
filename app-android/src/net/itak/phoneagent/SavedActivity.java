package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.os.Bundle;
import android.text.Editable;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/**
 * The Saved surface: every answer the user bookmarked from a
 * chat's meta row, newest first, in the harness
 * SidebarSavedAnswers row shape (a bookmark line naming the
 * chat it came from and when it was saved, over the answer's
 * opening lines). A search field at the top filters through
 * SavedStore.search. Tapping a row opens its thread the way
 * the home list opens one; long-pressing a row offers removal
 * behind a plain confirmation. All records come from
 * SavedStore; this file only builds and wires views.
 */
public class SavedActivity extends Activity {

    private static final int ROW_ICON_SMALL = 13;
    private static final int ROW_PAD_H = 12;
    private static final int ROW_PAD_V = 10;
    private static final int PREVIEW_LINES = 3;
    private static final int SEARCH_ICON = 20;
    private static final String FALLBACK_TITLE = "Chat";

    private LinearLayout listCol;
    private String query = "";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("saved opened, "
            + SavedStore.list(this).size() + " saved");

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        root.addView(BackBar.build(this, "Saved", UiTheme.COLOR_TEXT));
        root.addView(buildSearch(), wrapLp(UiTheme.GAP));

        ScrollView scroll = new ScrollView(this);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        slp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        scroll.setLayoutParams(slp);
        listCol = new LinearLayout(this);
        listCol.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(listCol);
        root.addView(scroll);

        setContentView(root);
        rebuildList();
    }

    @Override
    protected void onResume() {
        super.onResume();
        // A save or an unsave can land in a chat while this
        // surface sits behind it; rebuild so the list and the
        // counts never show a record that is already gone.
        if (listCol != null) rebuildList();
    }

    private LinearLayout.LayoutParams wrapLp(int topGap) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        if (topGap > 0) lp.topMargin = UiTheme.dp(this, topGap);
        return lp;
    }

    // The search field, in the drawer search bar's shape: a
    // pill holding the search glyph and a bare text field.
    private LinearLayout buildSearch() {
        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setBackground(UiTheme.pill(this, UiTheme.COLOR_SURFACE));
        int p = UiTheme.dp(this, 12);
        bar.setPadding(p, 0, p, 0);
        bar.addView(UiTheme.iconView(this, R.drawable.ic_search,
            SEARCH_ICON, UiTheme.COLOR_MUTED));
        EditText box = new EditText(this);
        box.setHint("Search saved answers");
        box.setSingleLine(true);
        box.setTextColor(UiTheme.COLOR_TEXT);
        box.setHintTextColor(UiTheme.COLOR_MUTED);
        box.setTextSize(UiTheme.TEXT_BODY);
        box.setBackgroundColor(android.graphics.Color.TRANSPARENT);
        LinearLayout.LayoutParams elp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        elp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        box.setLayoutParams(elp);
        box.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { }
            @Override public void afterTextChanged(Editable s) {
                query = s == null ? "" : s.toString();
                rebuildList();
            }
        });
        bar.addView(box);
        return bar;
    }

    private void rebuildList() {
        listCol.removeAllViews();
        String q = query == null ? "" : query.trim();
        List<SavedStore.Record> records = q.isEmpty()
            ? SavedStore.list(this) : SavedStore.search(this, q);
        if (records.isEmpty()) {
            TextView empty = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            // Two different empties, said plainly: nothing has
            // ever been saved, or the search matched nothing.
            empty.setText(q.isEmpty()
                ? "Nothing saved yet. Open a chat and tap the bookmark "
                    + "under a reply to keep it here."
                : "No saved answers match your search.");
            listCol.addView(empty, wrapLp(UiTheme.GAP));
            return;
        }
        for (final SavedStore.Record r : records) {
            listCol.addView(savedRow(r), wrapLp(UiTheme.GAP));
        }
    }

    // One saved answer row, in the harness SavedAnswerListRow
    // shape: a top line with the bookmark glyph, the title of
    // the chat the answer came from, and the saved date, over
    // the answer's opening lines, ellipsized at three lines.
    private LinearLayout savedRow(final SavedStore.Record r) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        int padH = UiTheme.dp(this, ROW_PAD_H);
        int padV = UiTheme.dp(this, ROW_PAD_V);
        row.setPadding(padH, padV, padH, padV);

        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.addView(UiTheme.iconView(this, R.drawable.ic_book,
            ROW_ICON_SMALL, UiTheme.COLOR_ACCENT));
        TextView title = UiTheme.text(this, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        title.setText(r.threadTitle == null || r.threadTitle.isEmpty()
            ? FALLBACK_TITLE : r.threadTitle);
        title.setMaxLines(1);
        title.setEllipsize(TextUtils.TruncateAt.END);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        tlp.leftMargin = UiTheme.dp(this, 6);
        title.setLayoutParams(tlp);
        top.addView(title);
        TextView date = UiTheme.text(this, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        date.setText(dateText(r.savedMs > 0 ? r.savedMs : r.answeredMs));
        top.addView(date);
        row.addView(top);

        TextView preview = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        preview.setText(previewText(r.text));
        preview.setMaxLines(PREVIEW_LINES);
        preview.setEllipsize(TextUtils.TruncateAt.END);
        LinearLayout.LayoutParams plp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        plp.topMargin = UiTheme.dp(this, 4);
        preview.setLayoutParams(plp);
        row.addView(preview);

        row.setOnClickListener(v -> openThread(r));
        row.setOnLongClickListener(v -> {
            confirmRemove(r);
            return true;
        });
        return row;
    }

    // One calm line of prose for the row preview: whitespace
    // collapsed so the opening lines read as flowing text,
    // the way the harness flattens its saved answer previews.
    private static String previewText(String text) {
        if (text == null) return "";
        return text.trim().replaceAll("\\s+", " ");
    }

    private static String dateText(long ms) {
        if (ms <= 0) return "";
        return new SimpleDateFormat("MMM d, yyyy", Locale.US)
            .format(new Date(ms));
    }

    // Open the answer's thread the same way the home list
    // opens one: mark it last opened, then hand its id to
    // MainActivity on the intent.
    private void openThread(final SavedStore.Record r) {
        ChatStore.ThreadData t = r.threadId == null
            ? null : ChatStore.load(this, r.threadId);
        if (t == null) {
            // Deleting a thread elsewhere does NOT delete its
            // saved answers: each record carries its own copy
            // of the answer text and the thread title snapshot
            // taken at save time, so the answer stays readable
            // here after its chat is gone. All that is lost is
            // the way back into the chat, so say that plainly
            // and offer removal instead of opening nothing.
            Core.nativeDiag("saved: thread gone for record " + r.id);
            new AlertDialog.Builder(this)
                .setTitle("This chat is gone")
                .setMessage("The chat this answer came from was "
                    + "deleted. The saved answer stays here, because "
                    + "it keeps its own copy of the text.")
                .setPositiveButton("Remove saved answer", (d, w) -> {
                    SavedStore.remove(SavedActivity.this, r.id);
                    Core.nativeDiag("saved: record removed " + r.id);
                    rebuildList();
                })
                .setNegativeButton("Keep it", null)
                .show();
            return;
        }
        UiSettings.setLastOpenedThread(this, t.id);
        Intent i = new Intent(this, MainActivity.class);
        i.putExtra(MainActivity.EXTRA_THREAD_ID, t.id);
        startActivity(i);
    }

    // Removal is behind a plain confirmation, matching the
    // chat list's long-press delete: say what will go, and
    // remove only on the explicit Remove tap.
    private void confirmRemove(final SavedStore.Record r) {
        new AlertDialog.Builder(this)
            .setTitle("Remove this saved answer?")
            .setMessage(r.threadTitle == null || r.threadTitle.isEmpty()
                ? FALLBACK_TITLE : r.threadTitle)
            .setPositiveButton("Remove", (d, w) -> {
                SavedStore.remove(SavedActivity.this, r.id);
                Core.nativeDiag("saved: record removed " + r.id);
                rebuildList();
            })
            .setNegativeButton("Cancel", null)
            .show();
    }
}
