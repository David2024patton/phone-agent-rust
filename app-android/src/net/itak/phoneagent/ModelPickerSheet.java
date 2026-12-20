package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.drawable.GradientDrawable;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;

/**
 * The model picker bottom sheet: header with the all-chats scope
 * chip, a search field, the switch-provider row, the All models /
 * Recent / Favourites tabs, the model rows, and a footer naming
 * the current model. One rebuild() re-renders the tabs, the count
 * line, and the rows whenever the tab, the search text, or a
 * favourite changes, so the three never drift apart.
 *
 * The scope chip is decorative in this build: every chat uses the
 * one on-device model, so "All chats" is the only scope there is.
 * The reference sheet's thinking-only filter and edit-list icons
 * are deliberately absent: the catalog carries no per-model
 * thinking flag, and there is no editable list to edit.
 */
public final class ModelPickerSheet {
    private ModelPickerSheet() {}

    public interface Callback {
        void onPick(ModelEntry e);
        void onDownload(ModelEntry e);
    }

    private static final int TAB_ALL = 0;
    private static final int TAB_RECENT = 1;
    private static final int TAB_FAVS = 2;
    private static final String[] TAB_LABELS = {
        "All models", "Recent", "Favourites",
    };

    private static final int TRANSPARENT = 0x00000000;
    private static final int TILE_RADIUS = 12;
    private static final int CHEV_SIZE = 16;
    private static final int SEARCH_GLYPH = 20;
    private static final int BRANCH_GLYPH = 18;
    private static final int CHECK_BADGE = 30;
    private static final int CHECK_GLYPH = 18;
    private static final int STAR_BOX = 40;
    private static final int FOOTER_BTN_H = 52;
    private static final int ROW_GAP = 4;
    private static final int DIVIDER_H = 1;

    /** Everything rebuild() needs, gathered once by show(). */
    private static final class State {
        Activity act;
        List<ModelEntry> models;
        String currentFile;
        Callback cb;
        Dialog dialog;
        LinearLayout tabsBox;
        LinearLayout listBox;
        TextView countView;
        String query = "";
        int tab = TAB_ALL;
    }

    public static void show(Activity act, List<ModelEntry> models,
                            String currentFile, Callback cb) {
        final State st = new State();
        st.act = act;
        st.models = models;
        st.currentFile = currentFile == null ? "" : currentFile;
        st.cb = cb;

        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        root.addView(headerRow(st));
        root.addView(searchRow(st), gapTop(act));
        root.addView(providerRow(st), gapTop(act));
        st.tabsBox = new LinearLayout(act);
        st.tabsBox.setOrientation(LinearLayout.HORIZONTAL);
        root.addView(st.tabsBox, gapTop(act));
        st.countView = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        root.addView(st.countView, gapTop(act));
        st.listBox = new LinearLayout(act);
        st.listBox.setOrientation(LinearLayout.VERTICAL);
        ScrollView scroll = new ScrollView(act);
        scroll.addView(st.listBox);
        root.addView(scroll, gapTop(act));
        root.addView(footer(st), gapTop(act));

        st.dialog = SheetUi.bottomSheet(act, root);
        rebuild(st);
    }

    private static LinearLayout.LayoutParams gapTop(Activity act) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        return lp;
    }

    // Header: title, the decorative all-chats scope chip, close.
    private static View headerRow(final State st) {
        Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);

        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Choose a model");
        row.addView(title, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        // Decorative only: this build has the one all-chats scope,
        // so the chip names it and takes no tap.
        LinearLayout scope = new LinearLayout(act);
        scope.setOrientation(LinearLayout.HORIZONTAL);
        scope.setGravity(Gravity.CENTER_VERTICAL);
        TextView scopeText = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_BADGE_TEXT, false);
        scopeText.setText("All chats");
        scope.addView(scopeText);
        LinearLayout.LayoutParams chevLp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, CHEV_SIZE), UiTheme.dp(act, CHEV_SIZE));
        chevLp.leftMargin = UiTheme.dp(act, ROW_GAP);
        scope.addView(UiTheme.iconView(act, R.drawable.ic_chev_down,
            CHEV_SIZE, UiTheme.COLOR_BADGE_TEXT), chevLp);
        row.addView(scope);

        LinearLayout closeBox = new LinearLayout(act);
        closeBox.setGravity(Gravity.CENTER);
        int btn = UiTheme.dp(act, UiTheme.ICON_BTN);
        closeBox.setLayoutParams(
            new LinearLayout.LayoutParams(btn, btn));
        closeBox.addView(UiTheme.iconView(act, R.drawable.ic_close,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        closeBox.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (st.dialog != null) st.dialog.dismiss();
            }
        });
        row.addView(closeBox);
        return row;
    }

    // Search pill: filters the visible rows by title as you type.
    private static View searchRow(final State st) {
        Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setBackground(UiTheme.roundedEdge(act, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_INPUT, false));
        int h = UiTheme.dp(act, UiTheme.PAD_CARD);
        int v = UiTheme.dp(act, UiTheme.GAP);
        row.setPadding(h, v, h, v);

        row.addView(UiTheme.iconView(act, R.drawable.ic_search,
            SEARCH_GLYPH, UiTheme.COLOR_MUTED));

        EditText input = new EditText(act);
        input.setBackgroundColor(TRANSPARENT);
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint("Search models or providers");
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setPadding(0, 0, 0, 0);
        LinearLayout.LayoutParams inLp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        inLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        input.setLayoutParams(inLp);
        input.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int a,
                                          int b, int c) {}
            @Override
            public void onTextChanged(CharSequence s, int a,
                                      int b, int c) {}
            @Override
            public void afterTextChanged(Editable s) {
                st.query = s == null ? "" : s.toString();
                rebuild(st);
            }
        });
        row.addView(input);
        return row;
    }

    // Switch provider: outside providers land in Phase 1, so the
    // pill explains that on a slot page; this build is on-device.
    private static View providerRow(final State st) {
        final Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);

        LinearLayout pillBtn = new LinearLayout(act);
        pillBtn.setOrientation(LinearLayout.HORIZONTAL);
        pillBtn.setGravity(Gravity.CENTER_VERTICAL);
        pillBtn.setBackground(UiTheme.roundedEdge(act, TRANSPARENT,
            UiTheme.COLOR_EDGE, 999, false));
        int h = UiTheme.dp(act, UiTheme.PAD_CARD);
        int v = UiTheme.dp(act, UiTheme.GAP);
        pillBtn.setPadding(h, v, h, v);
        pillBtn.addView(UiTheme.iconView(act, R.drawable.ic_branch,
            BRANCH_GLYPH, UiTheme.COLOR_TEXT));
        TextView label = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        label.setText("Switch provider");
        LinearLayout.LayoutParams labelLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        labelLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        label.setLayoutParams(labelLp);
        pillBtn.addView(label);
        pillBtn.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (st.dialog != null) st.dialog.dismiss();
                SlotActivity.open(act, "Providers", "Phase 1",
                    "This build runs the on-device model only. Outside "
                    + "providers, your server door, OpenAI-style services "
                    + "and free models, arrive in Phase 1, and this is "
                    + "where they will be picked.");
            }
        });
        row.addView(pillBtn);

        TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText("On-device");
        LinearLayout.LayoutParams noteLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        noteLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        note.setLayoutParams(noteLp);
        row.addView(note);
        return row;
    }

    // Footer: divider, the current model for all chats, and the
    // state-display button (it reports, it does not act).
    private static View footer(State st) {
        Activity act = st.act;
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);

        View divider = new View(act);
        divider.setBackgroundColor(UiTheme.COLOR_EDGE);
        divider.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(act, DIVIDER_H)));
        col.addView(divider);

        ModelEntry current = currentEntry(st);
        TextView scope = UiTheme.text(act, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        scope.setText("For all chats");
        col.addView(scope, gapTop(act));

        TextView name = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(current == null ? "No model" : current.title);
        col.addView(name);

        TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText("On-device model");
        col.addView(sub);

        LinearLayout btn = new LinearLayout(act);
        btn.setOrientation(LinearLayout.HORIZONTAL);
        btn.setGravity(Gravity.CENTER);
        btn.setBackground(UiTheme.roundedEdge(act, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, false));
        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(act, FOOTER_BTN_H));
        btnLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        btn.setLayoutParams(btnLp);
        TextView btnText = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        btnText.setText(current == null
            ? "No model selected" : "Current model");
        btn.addView(btnText);
        if (current != null) {
            LinearLayout.LayoutParams chkLp =
                new LinearLayout.LayoutParams(
                    UiTheme.dp(act, CHECK_GLYPH),
                    UiTheme.dp(act, CHECK_GLYPH));
            chkLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
            btn.addView(UiTheme.iconView(act, R.drawable.ic_check,
                CHECK_GLYPH, UiTheme.COLOR_ACCENT), chkLp);
        }
        col.addView(btn);
        return col;
    }

    /**
     * The one re-render path: tabs, count line, and rows all come
     * from the same filtered list, so a tab switch, a search edit,
     * and a star toggle each just call this.
     */
    private static void rebuild(State st) {
        rebuildTabs(st);
        List<ModelEntry> visible = visibleModels(st);
        st.countView.setText(visible.size() + " models");
        st.listBox.removeAllViews();
        if (visible.isEmpty()) {
            TextView empty = UiTheme.text(st.act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            empty.setText("Nothing here yet.");
            st.listBox.addView(empty);
        }
        for (ModelEntry e : visible) {
            st.listBox.addView(modelRow(st, e));
        }
    }

    private static void rebuildTabs(final State st) {
        Activity act = st.act;
        st.tabsBox.removeAllViews();
        for (int i = 0; i < TAB_LABELS.length; i++) {
            final int tab = i;
            TextView t = UiTheme.segButton(act, TAB_LABELS[i],
                tab == st.tab);
            if (tab != st.tab) {
                // segButton already styled the selected pill; an
                // inactive tab is plain muted text, same padding.
                t.setTextColor(UiTheme.COLOR_MUTED);
            }
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            if (i > 0) lp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
            t.setLayoutParams(lp);
            t.setOnClickListener(new View.OnClickListener() {
                @Override
                public void onClick(View v) {
                    st.tab = tab;
                    rebuild(st);
                }
            });
            st.tabsBox.addView(t);
        }
    }

    /** Tab order first, then the case-insensitive title filter. */
    private static List<ModelEntry> visibleModels(State st) {
        List<ModelEntry> base = new ArrayList<>();
        if (st.tab == TAB_RECENT) {
            for (String fileName : UiSettings.recents(st.act)) {
                ModelEntry e = byFile(st.models, fileName);
                if (e != null) base.add(e);
            }
        } else if (st.tab == TAB_FAVS) {
            Set<String> favs = UiSettings.favourites(st.act);
            for (ModelEntry e : st.models) {
                if (favs.contains(e.fileName)) base.add(e);
            }
        } else {
            base.addAll(st.models);
        }
        String q = st.query.trim().toLowerCase();
        if (q.isEmpty()) return base;
        List<ModelEntry> out = new ArrayList<>();
        for (ModelEntry e : base) {
            if (e.title != null
                && e.title.toLowerCase().contains(q)) out.add(e);
        }
        return out;
    }

    private static View modelRow(final State st, final ModelEntry e) {
        final Activity act = st.act;
        final boolean isCurrent = e.fileName != null
            && e.fileName.equals(st.currentFile);
        final boolean onPhone = downloaded(act, e);
        final boolean fav = UiSettings.isFavourite(act, e.fileName);

        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        int hp = UiTheme.dp(act, UiTheme.PAD_CARD);
        int vp = UiTheme.dp(act, UiTheme.ROW_PAD_V);
        row.setPadding(hp, vp, hp, vp);
        if (isCurrent) {
            row.setBackground(UiTheme.rounded(act,
                UiTheme.COLOR_USER_BUBBLE, UiTheme.RADIUS_CARD));
        }
        LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rowLp.topMargin = UiTheme.dp(act, ROW_GAP);
        rowLp.bottomMargin = UiTheme.dp(act, ROW_GAP);
        row.setLayoutParams(rowLp);

        LinearLayout tile = new LinearLayout(act);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(act, isCurrent
            ? UiTheme.COLOR_BADGE_BG : UiTheme.COLOR_SURFACE,
            TILE_RADIUS));
        int tileSize = UiTheme.dp(act, UiTheme.ICON_TILE);
        tile.setLayoutParams(
            new LinearLayout.LayoutParams(tileSize, tileSize));
        TextView letter = UiTheme.text(act, UiTheme.TEXT_GLYPH,
            UiTheme.COLOR_TEXT, true);
        letter.setText(firstLetter(e.title));
        tile.addView(letter);
        row.addView(tile);

        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams colLp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        colLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        col.setLayoutParams(colLp);
        TextView title = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText(e.title);
        col.addView(title);
        TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            isCurrent ? UiTheme.COLOR_BADGE_TEXT : UiTheme.COLOR_MUTED,
            false);
        if (onPhone) {
            sub.setText("On this phone" + (isCurrent ? " - Current" : ""));
        } else {
            sub.setText(e.sizeText + " - not downloaded");
        }
        col.addView(sub);
        row.addView(col);

        if (isCurrent) row.addView(checkBadge(act));

        LinearLayout starBox = new LinearLayout(act);
        starBox.setGravity(Gravity.CENTER);
        int starSize = UiTheme.dp(act, STAR_BOX);
        starBox.setLayoutParams(
            new LinearLayout.LayoutParams(starSize, starSize));
        starBox.addView(UiTheme.iconView(act, fav
                ? R.drawable.ic_star_fill : R.drawable.ic_star,
            UiTheme.ICON_GLYPH,
            fav ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_MUTED));
        starBox.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                boolean on = UiSettings.toggleFavourite(act, e.fileName);
                Core.nativeDiag("favourite " + (on ? "added: " : "removed: ")
                    + e.fileName);
                rebuild(st);
            }
        });
        row.addView(starBox);

        row.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (st.dialog != null) st.dialog.dismiss();
                if (st.cb == null) return;
                if (onPhone) st.cb.onPick(e);
                else st.cb.onDownload(e);
            }
        });
        return row;
    }

    /** The current model's check: line icon inside a circle ring. */
    private static View checkBadge(Activity act) {
        LinearLayout box = new LinearLayout(act);
        box.setGravity(Gravity.CENTER);
        GradientDrawable ring = new GradientDrawable();
        ring.setShape(GradientDrawable.OVAL);
        ring.setColor(TRANSPARENT);
        ring.setStroke(UiTheme.dp(act, 1), UiTheme.COLOR_ON_ACCENT);
        box.setBackground(ring);
        int size = UiTheme.dp(act, CHECK_BADGE);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            size, size);
        lp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        box.setLayoutParams(lp);
        box.addView(UiTheme.iconView(act, R.drawable.ic_check,
            CHECK_GLYPH, UiTheme.COLOR_ON_ACCENT));
        return box;
    }

    private static ModelEntry currentEntry(State st) {
        if (st.currentFile.isEmpty()) return null;
        return byFile(st.models, st.currentFile);
    }

    private static ModelEntry byFile(List<ModelEntry> models,
                                     String fileName) {
        if (fileName == null) return null;
        for (ModelEntry e : models) {
            if (fileName.equals(e.fileName)) return e;
        }
        return null;
    }

    private static boolean downloaded(Activity act, ModelEntry e) {
        if (e.fileName == null) return false;
        File f = new File(act.getFilesDir(), e.fileName);
        return f.exists() && f.length() == e.bytes;
    }

    private static String firstLetter(String title) {
        if (title == null || title.isEmpty()) return "?";
        return title.substring(0, 1).toUpperCase();
    }
}
