package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.HorizontalScrollView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The Manage models sheet (KG10): the draft editor for
 * model visibility, ported from the original's
 * ModelVisibilitySheet. One chip per provider (the
 * on-device list first, then each configured provider),
 * a search field scoped to the current provider, one
 * checkbox row per model, a selected count, and a
 * select-or-clear action over the search results.
 *
 * Editing is a draft: searching and switching providers
 * never discard checks, and nothing is written until Save
 * commits every edited provider through ModelVisibility.
 * Closing without Save changes nothing. The sheet's note
 * states the selection law in the original's words:
 * existing chats keep their model, and new catalog entries
 * stay hidden after a list is customized.
 *
 * The model lists are the ones the caller already holds:
 * the picker's own local list and fetched remote lists
 * when opened from the picker, and the local list plus a
 * fresh fetch per provider when opened from Models and
 * providers (the host starts those fetches and calls
 * addRemoteModels as each lands).
 */
public final class ModelVisibilitySheet {
    private ModelVisibilitySheet() {}

    /** One provider's editable list. */
    public static final class Section {
        public final String providerId;
        public final String label;
        public final List<ModelEntry> entries =
            new ArrayList<ModelEntry>();

        Section(String providerId, String label) {
            this.providerId = providerId;
            this.label = label;
        }
    }

    private static final class State {
        Activity act;
        ModelVisibility.State saved;
        List<Section> sections = new ArrayList<Section>();
        /** Draft visible sets, edited providers only. */
        Map<String, Set<String>> draft =
            new HashMap<String, Set<String>>();
        String providerId;
        String query = "";
        Dialog dialog;
        Runnable onSaved;
        LinearLayout chipsBox;
        LinearLayout listBox;
        TextView countView;
        TextView resultsToggle;
    }

    /**
     * Opens the sheet. localModels is the on-device list;
     * providers and remoteModels carry the configured
     * providers and whatever model lists the caller has
     * already fetched (a provider with no fetched list gets
     * a section holding only its saved ids, so its checks
     * can still be edited honestly). initialProviderId
     * picks the starting chip when it names a section.
     */
    public static void show(Activity act, List<ModelEntry> localModels,
                            List<ProviderStore.Record> providers,
                            Map<String, List<ModelEntry>> remoteModels,
                            String initialProviderId,
                            Runnable onSaved) {
        final State st = new State();
        st.act = act;
        st.onSaved = onSaved;
        st.saved = ModelVisibility.load(act);

        Section local = new Section(st.saved.localProviderId,
            st.saved.localLabel);
        if (localModels != null) local.entries.addAll(localModels);
        st.sections.add(local);
        if (providers != null) {
            for (ProviderStore.Record rec : providers) {
                Section s = new Section(rec.id, rec.name);
                List<ModelEntry> fetched = remoteModels == null
                    ? null : remoteModels.get(rec.id);
                if (fetched != null) s.entries.addAll(fetched);
                st.sections.add(s);
            }
        }
        st.providerId = st.sections.get(0).providerId;
        if (initialProviderId != null) {
            for (Section s : st.sections) {
                if (s.providerId.equals(initialProviderId)) {
                    st.providerId = initialProviderId;
                    break;
                }
            }
        }

        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        LinearLayout header = new LinearLayout(act);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(st.saved.title);
        header.addView(title, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        LinearLayout closeBox = new LinearLayout(act);
        closeBox.setGravity(Gravity.CENTER);
        int btn = UiTheme.dp(act, UiTheme.ICON_BTN);
        closeBox.setLayoutParams(new LinearLayout.LayoutParams(btn, btn));
        closeBox.addView(UiTheme.iconView(act, R.drawable.ic_close,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        closeBox.setContentDescription("Close model management");
        closeBox.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                if (st.dialog != null) st.dialog.dismiss();
            }
        });
        header.addView(closeBox);
        root.addView(header);

        TextView subtitle = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        subtitle.setText(st.saved.subtitle);
        root.addView(subtitle, gapTop(act));

        st.chipsBox = new LinearLayout(act);
        st.chipsBox.setOrientation(LinearLayout.HORIZONTAL);
        HorizontalScrollView chipsScroll = new HorizontalScrollView(act);
        chipsScroll.setHorizontalScrollBarEnabled(false);
        chipsScroll.addView(st.chipsBox);
        root.addView(chipsScroll, gapTop(act));

        EditText search = new EditText(act);
        search.setBackgroundColor(0x00000000);
        search.setTextColor(UiTheme.COLOR_TEXT);
        search.setHintTextColor(UiTheme.COLOR_MUTED);
        search.setHint(st.saved.searchLabel);
        search.setSingleLine(true);
        search.setTextSize(UiTheme.TEXT_BODY);
        search.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void afterTextChanged(Editable s) {
                st.query = s == null ? "" : s.toString();
                rebuildList(st);
            }
        });
        root.addView(search, gapTop(act));

        LinearLayout countRow = new LinearLayout(act);
        countRow.setOrientation(LinearLayout.HORIZONTAL);
        countRow.setGravity(Gravity.CENTER_VERTICAL);
        st.countView = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        countRow.addView(st.countView, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        st.resultsToggle = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        st.resultsToggle.setPadding(UiTheme.dp(act, UiTheme.GAP), 0, 0, 0);
        st.resultsToggle.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                toggleResults(st);
            }
        });
        countRow.addView(st.resultsToggle);
        root.addView(countRow, gapTop(act));

        st.listBox = new LinearLayout(act);
        st.listBox.setOrientation(LinearLayout.VERTICAL);
        ScrollView scroll = new ScrollView(act);
        scroll.addView(st.listBox);
        root.addView(scroll, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText(st.saved.note);
        root.addView(note, gapTop(act));

        Button save = UiTheme.primaryButton(act, st.saved.saveLabel);
        save.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                saveAll(st);
            }
        });
        root.addView(save, gapTop(act));

        st.dialog = SheetUi.bottomSheet(act, root);
        rebuildChips(st);
        rebuildList(st);
        Core.nativeDiag("model visibility: sheet opened with "
            + st.sections.size() + " provider lists");
    }

    private static LinearLayout.LayoutParams gapTop(Activity act) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        return lp;
    }

    private static Section currentSection(State st) {
        for (Section s : st.sections) {
            if (s.providerId.equals(st.providerId)) return s;
        }
        return st.sections.get(0);
    }

    /** The available model ids for a section, in row order:
     *  the entry ids, plus any saved id with no entry (a
     *  temporarily missing model stays listed by id). */
    private static List<String> availableIds(State st, Section s) {
        List<String> ids = new ArrayList<String>();
        for (ModelEntry e : s.entries) {
            String id = ModelVisibility.modelIdFor(e);
            if (!id.isEmpty() && !ids.contains(id)) ids.add(id);
        }
        Set<String> savedSet = st.saved.selected.get(s.providerId);
        if (savedSet != null) {
            for (String id : savedSet) {
                if (!ids.contains(id)) ids.add(id);
            }
        }
        return ids;
    }

    /** The draft visible set for a section: the edited set
     *  when this provider was touched, otherwise the saved
     *  selection against the available ids. */
    private static Set<String> draftSelection(State st, Section s) {
        Set<String> edited = st.draft.get(s.providerId);
        if (edited != null) return edited;
        return new LinkedHashSet<String>(
            st.saved.selection(s.providerId, availableIds(st, s)));
    }

    private static void setDraft(State st, Section s, Set<String> ids) {
        st.draft.put(s.providerId, new LinkedHashSet<String>(ids));
    }

    private static boolean matches(State st, Section s, String id) {
        String q = st.query.trim().toLowerCase();
        if (q.isEmpty()) return true;
        if (id.toLowerCase().contains(q)) return true;
        for (ModelEntry e : s.entries) {
            if (id.equals(ModelVisibility.modelIdFor(e))) {
                return e.title != null
                    && e.title.toLowerCase().contains(q);
            }
        }
        return false;
    }

    private static List<String> results(State st, Section s) {
        List<String> out = new ArrayList<String>();
        for (String id : availableIds(st, s)) {
            if (matches(st, s, id)) out.add(id);
        }
        return out;
    }

    private static void toggleResults(State st) {
        Section s = currentSection(st);
        List<String> hits = results(st, s);
        if (hits.isEmpty()) return;
        Set<String> sel = new LinkedHashSet<String>(draftSelection(st, s));
        boolean allIn = sel.containsAll(hits);
        if (allIn) sel.removeAll(hits); else sel.addAll(hits);
        setDraft(st, s, sel);
        Core.nativeDiag("model visibility: results "
            + (allIn ? "cleared" : "selected") + ", " + hits.size()
            + " models");
        rebuildList(st);
    }

    private static void rebuildChips(final State st) {
        Activity act = st.act;
        st.chipsBox.removeAllViews();
        for (final Section s : st.sections) {
            boolean current = s.providerId.equals(st.providerId);
            TextView chip = UiTheme.segButton(act, s.label, current);
            if (current) {
                chip.setBackground(UiTheme.pill(act,
                    UiTheme.COLOR_SELECT_SLATE));
                chip.setTextColor(UiTheme.COLOR_TEXT);
            } else {
                chip.setTextColor(UiTheme.COLOR_MUTED);
            }
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            lp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
            chip.setLayoutParams(lp);
            chip.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    st.providerId = s.providerId;
                    st.query = "";
                    rebuildChips(st);
                    rebuildList(st);
                }
            });
            st.chipsBox.addView(chip);
        }
    }

    private static void rebuildList(final State st) {
        Activity act = st.act;
        Section s = currentSection(st);
        List<String> available = availableIds(st, s);
        Set<String> sel = draftSelection(st, s);
        List<String> hits = results(st, s);
        int visible = 0;
        for (String id : available) {
            if (sel.contains(id)) visible++;
        }
        st.countView.setText(visible + "/" + available.size()
            + " selected");
        boolean allIn = !hits.isEmpty() && sel.containsAll(hits);
        st.resultsToggle.setText(allIn
            ? "Clear " + hits.size() : "Select " + hits.size());
        st.resultsToggle.setContentDescription(allIn
            ? "Clear results" : "Select results");

        st.listBox.removeAllViews();
        if (hits.isEmpty()) {
            TextView empty = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            empty.setText(st.saved.emptyLabel);
            empty.setPadding(0, UiTheme.dp(act, UiTheme.PAD_CARD), 0, 0);
            st.listBox.addView(empty);
            return;
        }
        Map<String, ModelEntry> byId = new HashMap<String, ModelEntry>();
        for (ModelEntry e : s.entries) {
            byId.put(ModelVisibility.modelIdFor(e), e);
        }
        for (final String id : hits) {
            ModelEntry e = byId.get(id);
            LinearLayout row = new LinearLayout(act);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setPadding(0, UiTheme.dp(act, UiTheme.ROW_PAD_V), 0,
                UiTheme.dp(act, UiTheme.ROW_PAD_V));
            final CheckBox box = new CheckBox(act);
            box.setChecked(sel.contains(id));
            String name = e != null ? e.title : id;
            box.setContentDescription("Show " + name + " in quick selection");
            box.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    Section cur = currentSection(st);
                    Set<String> next = new LinkedHashSet<String>(
                        draftSelection(st, cur));
                    if (box.isChecked()) next.add(id);
                    else next.remove(id);
                    setDraft(st, cur, next);
                    rebuildList(st);
                }
            });
            row.addView(box);
            LinearLayout col = new LinearLayout(act);
            col.setOrientation(LinearLayout.VERTICAL);
            TextView title = UiTheme.text(act, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            title.setText(name);
            col.addView(title);
            if (e != null && !id.equals(e.title)) {
                TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                sub.setText(id);
                col.addView(sub);
            }
            row.addView(col, new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
            st.listBox.addView(row);
        }
    }

    /** Save commits every edited provider, then closes. An
     *  edited provider whose draft equals its whole
     *  available list still saves as a customized list, as
     *  in the original: customization is the act, not the
     *  difference. */
    private static void saveAll(State st) {
        int savedCount = 0;
        for (Section s : st.sections) {
            Set<String> edited = st.draft.get(s.providerId);
            if (edited == null) continue;
            if (ModelVisibility.save(st.act, s.providerId, edited)) {
                savedCount++;
            }
        }
        // The current provider commits even when untouched,
        // matching the original sheet's Save, which writes
        // the open provider's selection either way.
        Section cur = currentSection(st);
        if (!st.draft.containsKey(cur.providerId)) {
            if (ModelVisibility.save(st.act, cur.providerId,
                    draftSelection(st, cur))) {
                savedCount++;
            }
        }
        Core.nativeDiag("model visibility: sheet saved "
            + savedCount + " provider lists");
        if (st.dialog != null) st.dialog.dismiss();
        if (st.onSaved != null) st.onSaved.run();
    }
}
