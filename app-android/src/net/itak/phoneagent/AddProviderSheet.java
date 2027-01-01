package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * The Add provider bottom sheet, step 1 of 3: a picker over the
 * provider catalog. Chrome comes from SheetUi (scrim tap to
 * close, drag handle, surface), this file adds the Close button,
 * the title block, the catalog search field, and the rows. Rows
 * are data from ProviderCatalog, in three blocks: featured,
 * Popular, and All providers. Rows that map to a core preset, and
 * the named OpenAI compatible services in FUNCTIONAL below, go
 * to step 2 (ProviderForm) with an editable default base URL.
 * The native doors in TYPED below go to step 2 typed with
 * their own request wire (NG10 R3).
 * Every other row opens a slot page saying plainly that its
 * connection flow is not built yet, and that an OpenAI
 * compatible endpoint can be connected today through Custom
 * endpoint. Steps 2 and 3 live in ProviderForm.
 */
public final class AddProviderSheet {
    private AddProviderSheet() {}

    private static final int TRANSPARENT = 0x00000000;
    private static final int TILE_RADIUS = 12;
    private static final int SEARCH_GLYPH = 20;
    private static final int LIST_H = 420;
    private static final int STEP_GAP = 8;

    private static final class State {
        Activity act;
        Dialog dialog;
        LinearLayout listBox;
        Runnable onDone;
        String query = "";
    }

    // Catalog rows with no core preset that still connect today:
    // each becomes a custom style preset with a shipped editable
    // default base URL and a required key. Columns: catalog name,
    // preset id, default base URL.
    private static final String[][] FUNCTIONAL = {
        {"OpenRouter", "openrouter", "https://openrouter.ai/api/v1"},
        {"OpenAI", "openai", "https://api.openai.com/v1"},
        {"Groq", "groq", "https://api.groq.com/openai/v1"},
        {"DeepSeek", "deepseek", "https://api.deepseek.com/v1"},
        {"Together", "together", "https://api.together.xyz/v1"},
        {"Mistral", "mistral", "https://api.mistral.ai/v1"},
    };

    // Catalog rows for the native doors whose wire is not the
    // chat wire (NG10 R3): each becomes a provider record typed
    // with its own wire, its provider's real base URL, a
    // required key, and the original's brand-sheet default
    // model. Columns: catalog name, preset id, base URL, wire
    // pin name, default model.
    private static final String[][] TYPED = {
        {"Anthropic", "anthropic", "https://api.anthropic.com",
            "ANTHROPIC", "claude-sonnet-4-5"},
        {"Gemini", "gemini",
            "https://generativelanguage.googleapis.com/v1beta",
            "GEMINI", "gemini-2.5-flash"},
    };

    // Catalog name to core preset id, for rows the catalog spells
    // differently from the preset list. Kilo and Pollinations are
    // not separate presets any more: since 0.36.12 both free doors
    // live inside the one built-in Harness provider, so both rows
    // resolve to the harness preset and connect through it.
    private static final String[][] PRESET_ROWS = {
        {"Custom endpoint", "custom"},
        {"Ollama", "ollama"},
        {"LM Studio", "lmstudio"},
        {"Kilo", "harness"},
        {"Pollinations", "harness"},
    };

    public static void show(final Activity act) {
        show(act, null);
    }

    public static void show(final Activity act, Runnable onDone) {
        final State st = new State();
        st.act = act;
        st.onDone = onDone;

        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        root.setPadding(pad, 0, pad, pad);

        root.addView(headerRow(st));
        TextView subtitle = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        subtitle.setText("Pick a service or connect your own endpoint");
        root.addView(subtitle);
        root.addView(searchRow(st), gapTop(act));

        st.listBox = new LinearLayout(act);
        st.listBox.setOrientation(LinearLayout.VERTICAL);
        ScrollView scroll = new ScrollView(act);
        scroll.addView(st.listBox);
        LinearLayout.LayoutParams scrollLp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                UiTheme.dp(act, LIST_H));
        scrollLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        root.addView(scroll, scrollLp);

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

    // Title, step indicator on the same line, Close at the right.
    private static View headerRow(final State st) {
        Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);

        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Add provider");
        row.addView(title);

        TextView step = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        step.setText("1 of 3");
        LinearLayout.LayoutParams stepLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        stepLp.leftMargin = UiTheme.dp(act, STEP_GAP);
        step.setLayoutParams(stepLp);
        row.addView(step);

        row.addView(SheetUi.hSpacer(act));

        LinearLayout closeBox = new LinearLayout(act);
        closeBox.setGravity(Gravity.CENTER);
        int btn = UiTheme.dp(act, UiTheme.ICON_BTN);
        closeBox.setLayoutParams(new LinearLayout.LayoutParams(btn, btn));
        closeBox.setContentDescription("Close");
        closeBox.addView(UiTheme.iconView(act, R.drawable.ic_close,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        closeBox.setOnClickListener(v -> {
            if (st.dialog != null) st.dialog.dismiss();
        });
        row.addView(closeBox);
        return row;
    }

    // Search field with a leading icon. The hint count is the live
    // catalog size from ProviderCatalog, never a literal.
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
        input.setHint("Search " + ProviderCatalog.totalCount()
            + " providers");
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setPadding(0, 0, 0, 0);
        LinearLayout.LayoutParams inLp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        inLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        input.setLayoutParams(inLp);
        input.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void afterTextChanged(Editable s) {
                st.query = s == null ? "" : s.toString();
                rebuild(st);
            }
        });
        row.addView(input);
        return row;
    }

    private static void rebuild(State st) {
        st.listBox.removeAllViews();
        String q = st.query.trim().toLowerCase(Locale.US);
        if (!q.isEmpty()) {
            for (ProviderCatalog.Entry e : ProviderCatalog.allEntries()) {
                if (e.name.toLowerCase(Locale.US).contains(q)) {
                    st.listBox.addView(catalogRow(st, e));
                }
            }
            return;
        }
        for (ProviderCatalog.Entry e : ProviderCatalog.featured()) {
            st.listBox.addView(catalogRow(st, e));
        }
        st.listBox.addView(sectionHeader(st.act, "Popular"));
        for (ProviderCatalog.Entry e : ProviderCatalog.popular()) {
            st.listBox.addView(catalogRow(st, e));
        }
        st.listBox.addView(sectionHeader(st.act, "All providers"));
        for (ProviderCatalog.Entry e : ProviderCatalog.allProviders()) {
            st.listBox.addView(catalogRow(st, e));
        }
    }

    private static TextView sectionHeader(Activity act, String label) {
        TextView header = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_BADGE_TEXT, true);
        header.setText(label);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(act, UiTheme.GAP + 6),
            0, UiTheme.dp(act, UiTheme.GAP));
        header.setLayoutParams(lp);
        return header;
    }

    private static View catalogRow(final State st,
                                   final ProviderCatalog.Entry e) {
        final Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        int hp = UiTheme.dp(act, UiTheme.PAD_CARD);
        int vp = UiTheme.dp(act, UiTheme.ROW_PAD_V);
        row.setPadding(hp, vp, hp, vp);

        LinearLayout tile = new LinearLayout(act);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            TILE_RADIUS));
        int tileSize = UiTheme.dp(act, UiTheme.ICON_TILE);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            tileSize, tileSize);
        tlp.setMargins(0, 0, UiTheme.dp(act, UiTheme.GAP), 0);
        tile.setLayoutParams(tlp);
        if (e.kind == ProviderCatalog.KIND_CUSTOM) {
            // Custom endpoint carries an icon tile, not a letter.
            tile.addView(UiTheme.iconView(act, R.drawable.ic_globe,
                UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        } else {
            TextView letter = UiTheme.text(act, UiTheme.TEXT_GLYPH,
                UiTheme.COLOR_TEXT, true);
            letter.setText(e.initials);
            tile.addView(letter);
        }
        row.addView(tile);

        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        LinearLayout nameRow = new LinearLayout(act);
        nameRow.setOrientation(LinearLayout.HORIZONTAL);
        nameRow.setGravity(Gravity.CENTER_VERTICAL);
        TextView name = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        name.setText(e.name);
        nameRow.addView(name);
        if (e.isNew) {
            TextView badge = UiTheme.badge(act, "New");
            LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            blp.leftMargin = UiTheme.dp(act, STEP_GAP);
            badge.setLayoutParams(blp);
            nameRow.addView(badge);
        }
        col.addView(nameRow);
        TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText(e.subline());
        col.addView(sub);
        row.addView(col);

        row.setOnClickListener(v -> {
            if (st.dialog != null) st.dialog.dismiss();
            ProviderForm.Spec spec = specFor(e);
            if (spec != null) {
                ProviderForm.show(act, spec, st.onDone);
            } else {
                SlotActivity.open(act, e.name, "Not built yet",
                    "The connection flow for " + e.name + " is not "
                        + "built yet. If this service offers an "
                        + "OpenAI compatible endpoint, you can "
                        + "connect it today through Custom endpoint "
                        + "using its base URL.");
            }
        });
        return row;
    }

    // The step 2 spec for a catalog row, or null when the row has
    // no working connection flow yet. A core preset wins first,
    // matched by preset row name or by the preset's own name; the
    // FUNCTIONAL table covers the named services with no preset;
    // the TYPED table covers the native doors, checked before
    // both so a typed row can never fall through to the slot
    // page or to a chat-shaped spec.
    /** Every provider name this sheet can actually
     *  connect, as {name, presetId} pairs, in the order
     *  the candidates are tried: the visible catalog
     *  first, then the functional and typed tables, then
     *  the core presets by name. A name is listed only
     *  when specFor resolves it to a real form, so the
     *  Discover catalog (0.36.150) is generated from
     *  this list and can never show a row whose plus
     *  opens a "Not built yet" slot. A name appears
     *  once; two names can share a preset id (Kilo and
     *  Pollinations both ride the harness preset), and
     *  the catalog builder decides what that means. */
    public static List<String[]> connectable() {
        List<String> names = new ArrayList<>();
        for (ProviderCatalog.Entry e : ProviderCatalog.allEntries()) {
            names.add(e.name);
        }
        for (String[] row : FUNCTIONAL) names.add(row[0]);
        for (String[] row : TYPED) names.add(row[0]);
        try {
            for (ProviderPresets.Preset p : ProviderPresets.all()) {
                names.add(p.name);
            }
        } catch (Throwable ignored) { }
        List<String[]> out = new ArrayList<>();
        Set<String> seen = new HashSet<>();
        for (String name : names) {
            if (name == null || !seen.add(name)) continue;
            ProviderForm.Spec spec = specFor(
                new ProviderCatalog.Entry(name, "", 0, 0, false));
            if (spec != null) {
                out.add(new String[]{name, spec.presetId});
            }
        }
        return out;
    }

    /** Open the connect form for one catalog name
     *  directly (the Discover surface's plus). Falls
     *  back to the full sheet when the name does not
     *  resolve, so the door never dead-ends. */
    public static void showForName(final Activity act, String name,
                                   Runnable onDone) {
        ProviderForm.Spec spec = specFor(
            new ProviderCatalog.Entry(name, "", 0, 0, false));
        if (spec == null) {
            show(act, onDone);
            return;
        }
        ProviderForm.show(act, spec, onDone);
    }

    static ProviderForm.Spec specFor(ProviderCatalog.Entry e) {
        for (String[] row : TYPED) {
            if (row[0].equals(e.name)) {
                return new ProviderForm.Spec(row[1], e.name, row[2],
                    "", ProviderPresets.KEY_REQUIRED, row[3], row[4]);
            }
        }
        for (String[] row : PRESET_ROWS) {
            if (row[0].equals(e.name)) {
                ProviderPresets.Preset p = ProviderPresets.byId(row[1]);
                if (p != null) return ProviderForm.fromPreset(p);
                if ("custom".equals(row[1])) {
                    return new ProviderForm.Spec("custom", e.name, "",
                        "", ProviderPresets.KEY_OPTIONAL, "");
                }
                if ("ollama".equals(row[1])) {
                    return new ProviderForm.Spec("ollama", e.name,
                        "http://localhost:11434/v1", "",
                        ProviderPresets.KEY_NONE, "");
                }
                if ("lmstudio".equals(row[1])) {
                    return new ProviderForm.Spec("lmstudio", e.name,
                        "http://localhost:1234/v1", "",
                        ProviderPresets.KEY_NONE, "");
                }
                return null;
            }
        }
        for (ProviderPresets.Preset p : ProviderPresets.all()) {
            if (p.name != null && p.name.equalsIgnoreCase(e.name)) {
                return ProviderForm.fromPreset(p);
            }
        }
        for (String[] row : FUNCTIONAL) {
            if (row[0].equals(e.name)) {
                return new ProviderForm.Spec(row[1], e.name, row[2],
                    "", ProviderPresets.KEY_REQUIRED, "");
            }
        }
        return null;
    }

    /** Edit a saved provider: opens step 2 prefilled, with Delete. */
    public static void showEdit(Activity act, ProviderStore.Record rec) {
        showEdit(act, rec, null);
    }

    /** Edit a saved provider, running onDone after save or delete. */
    public static void showEdit(Activity act, ProviderStore.Record rec,
                                Runnable onDone) {
        ProviderForm.showEdit(act, rec, onDone);
    }
}
