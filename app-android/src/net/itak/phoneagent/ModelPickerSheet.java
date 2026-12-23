package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.content.Intent;
import android.graphics.drawable.GradientDrawable;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The model picker bottom sheet: a pinned header, one scroll area
 * holding the search field, the switch-provider row, the All
 * models / Recent / Favourites tabs, the count line, and the model
 * rows, then a pinned options row and footer naming the current
 * model. The footer also carries the Thinking switch (since
 * 0.36.4 the picker owns the thinking control): it reads and
 * writes the thinking value for the scope the sheet is setting,
 * through UiSettings. One rebuild() re-renders the tabs, the
 * count line, and the rows whenever the tab, the search text, a
 * favourite, the thinking-only filter, or the show-all state
 * changes, so they never drift apart.
 *
 * The entry point matters, as in the reference captures: opened
 * from chat, the header carries the scope chip and the footer
 * names the scope it is setting; opened from Providers, there
 * is no chip and the footer reads "For this selection".
 *
 * Scope is real when the chat entry hands over an open thread:
 * the chip toggles between "All chats" and "This chat", starting
 * on "This chat" when the thread already carries a model
 * override. An All chats pick writes the global active selection
 * exactly as before; a This chat pick writes only the thread
 * override through ChatStore.setModelScope, in the (providerId,
 * modelId) form ModelScope defines, and leaves the global
 * selection untouched. While the thread has an override, a plain
 * "Use the global model" row clears it. Without a thread (the
 * home entry) the chip stays the decorative All chats label it
 * has always been, and every pick is a global one.
 *
 * Recent and Favourites stay: they are real working features of
 * this app (recents and favourites are stored in UiSettings),
 * even though the reference emulator capture shows one tab.
 *
 * Rows render only real data from ModelEntry: the provider name
 * and context window in the subtitle, capability chips only for
 * capabilities the entry actually carries, and a rate line only
 * when the entry has one. Local models have no rate limit, so no
 * rate line is printed for them.
 */
public final class ModelPickerSheet {
    private ModelPickerSheet() {}

    public interface Callback {
        void onPick(ModelEntry e);
        void onDownload(ModelEntry e);
        /** A pick made under the This chat scope: the sheet has
         *  already written the thread override, and the global
         *  selection was not touched, so the host must not run
         *  its global-selection writes for this pick. Default is
         *  a no-op; only the chat screen, the one host that hands
         *  over a thread, overrides it. */
        default void onPickForChat(ModelEntry e) {}
        /** The "Use the global model" row was tapped and the
         *  sheet has already cleared the thread override: the
         *  host reverts this chat to the global selection. */
        default void onUseGlobalModel() {}
    }

    private static final int TAB_ALL = 0;
    private static final int TAB_RECENT = 1;
    private static final int TAB_FAVS = 2;
    private static final String[] TAB_LABELS = {
        "All models", "Recent", "Favourites",
    };

    private static final int TRANSPARENT = 0x00000000;
    private static final int TILE_RADIUS = 8;
    private static final int PROVIDER_TILE = 26;
    private static final int CHEV_SIZE = 16;
    private static final int SEARCH_GLYPH = 20;
    private static final int SEARCH_H = 52;
    private static final int SWAP_GLYPH = 18;
    private static final int CHECK_BADGE = 16;
    private static final int CHECK_GLYPH = 10;
    private static final int STAR_BOX = 40;
    private static final int CHIP_GLYPH = 14;
    private static final int CHIP_GAP = 12;
    private static final int INFO_RING = 26;
    private static final int INFO_BOX = 44;
    private static final int OPTIONS_BOX = 44;
    private static final int OPTIONS_GLYPH = 22;
    private static final int FOOTER_BTN_H = 52;
    private static final int ROW_GAP = 4;
    private static final int DIVIDER_H = 1;
    /** Rows shown before "Show all" expands the list. */
    private static final int PREVIEW_COUNT = 5;

    /** Everything rebuild() needs, gathered once by show(). */
    private static final class State {
        Activity act;
        List<ModelEntry> models;
        String currentFile;
        /** The current entry itself, when the caller has it: the
         *  only way a remote current model (empty file name) can
         *  be recognised for the check mark and the footer. */
        ModelEntry currentEntry;
        Callback cb;
        Dialog dialog;
        boolean fromProviders;
        /** The open thread, chat entry only; null makes every
         *  pick a global one and the chip decorative. */
        ChatStore.ThreadData thread;
        /** True while the scope chip reads "This chat". Starts
         *  true when the thread already has an override. */
        boolean thisChat;
        /** True while the thread carries an override; drives
         *  the "Use the global model" row. */
        boolean hasOverride;
        /** The entry the global selection names, and the entry
         *  the thread override names (null when it is gone):
         *  the footer and the current check follow whichever
         *  the current scope sets. */
        ModelEntry globalEntry;
        ModelEntry overrideEntry;
        TextView scopeLabel;
        Switch thinkingSwitch;
        TextView thinkingState;
        /** True while refreshThinkingRow is setting the switch
         *  from the stored value, so the flip listener does not
         *  write the same value back. */
        boolean thinkingSync;
        TextView footerScope;
        TextView footerName;
        TextView footerSub;
        TextView footerBtnText;
        LinearLayout tabsBox;
        LinearLayout listBox;
        TextView countView;
        String query = "";
        int tab = TAB_ALL;
        boolean showAll;
        boolean thinkingOnly;
        /** Enabled configured providers, one remote section each. */
        List<ProviderStore.Record> providers =
            new ArrayList<ProviderStore.Record>();
        /** Remote fetch cache for this sheet instance only, keyed
         *  by provider record id. */
        Map<String, List<ModelEntry>> remoteModels =
            new HashMap<String, List<ModelEntry>>();
        Map<String, String> remoteErrors =
            new HashMap<String, String>();
        Set<String> remoteLoading = new HashSet<String>();
        Set<String> remoteDone = new HashSet<String>();
    }

    /** Chat entry point: scope chip shown, footer "For all chats". */
    public static void show(Activity act, List<ModelEntry> models,
                            String currentFile, Callback cb) {
        show(act, models, currentFile, cb, false);
    }

    /**
     * Chat entry point that also hands over the current entry, so
     * a remote current model is recognised by its entry id (its
     * file name is empty and cannot key the check mark).
     */
    public static void show(Activity act, List<ModelEntry> models,
                            String currentFile, ModelEntry currentEntry,
                            Callback cb) {
        show(act, models, currentFile, cb, false, currentEntry);
    }

    /**
     * Chat entry point with the open thread: the scope chip is
     * live, starting on "This chat" when the thread already has
     * a model override, and This chat picks write the thread
     * override instead of the global selection.
     */
    public static void show(Activity act, List<ModelEntry> models,
                            String currentFile, ModelEntry currentEntry,
                            ChatStore.ThreadData thread, Callback cb) {
        show(act, models, currentFile, cb, false, currentEntry, thread);
    }

    /**
     * Full entry point. fromProviders is the Providers entry: no
     * scope chip, the provider row names all providers, and the
     * footer reads "For this selection".
     */
    public static void show(Activity act, List<ModelEntry> models,
                            String currentFile, Callback cb,
                            boolean fromProviders) {
        show(act, models, currentFile, cb, fromProviders, null);
    }

    private static void show(Activity act, List<ModelEntry> models,
                            String currentFile, Callback cb,
                            boolean fromProviders,
                            ModelEntry currentEntry) {
        show(act, models, currentFile, cb, fromProviders,
            currentEntry, null);
    }

    private static void show(Activity act, List<ModelEntry> models,
                            String currentFile, Callback cb,
                            boolean fromProviders,
                            ModelEntry currentEntry,
                            ChatStore.ThreadData thread) {
        final State st = new State();
        st.act = act;
        st.models = models;
        st.currentFile = currentFile == null ? "" : currentFile;
        st.currentEntry = currentEntry;
        st.cb = cb;
        st.fromProviders = fromProviders;
        st.thread = fromProviders ? null : thread;
        st.hasOverride = ModelScope.hasOverride(st.thread);
        st.thisChat = st.hasOverride;
        if (st.thread != null) {
            st.overrideEntry = st.hasOverride
                ? ModelScope.entryFor(act, st.thread, models) : null;
            st.globalEntry = ModelScope.globalEntry(act, models);
            if (!st.hasOverride && currentEntry != null) {
                // No override: the caller's current entry is the
                // global one (it may have been restored through
                // a fetch the stores cannot replay synchronously).
                st.globalEntry = currentEntry;
            }
            if (st.thisChat && st.overrideEntry != null) {
                // The sheet opens on the override: it is the
                // current model for this scope, so the check
                // mark and the footer name it.
                st.currentEntry = st.overrideEntry;
                st.currentFile = st.overrideEntry.isRemote()
                    ? "" : st.overrideEntry.fileName;
            }
        }
        st.thinkingOnly = UiSettings.thinkingOnly(act);
        for (ProviderStore.Record rec : ProviderStore.list(act)) {
            if (rec.enabled) st.providers.add(rec);
        }

        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        root.addView(headerRow(st));

        // One scroll area for search, provider row, tabs, count
        // line, and rows, as in the reference: only the header,
        // the options row, and the footer stay pinned.
        LinearLayout scrollCol = new LinearLayout(act);
        scrollCol.setOrientation(LinearLayout.VERTICAL);
        scrollCol.addView(searchRow(st), gapTop(act));
        scrollCol.addView(providerRow(st), gapTop(act));
        st.tabsBox = new LinearLayout(act);
        st.tabsBox.setOrientation(LinearLayout.HORIZONTAL);
        scrollCol.addView(st.tabsBox, gapTop(act));
        scrollCol.addView(countRow(st), gapTop(act));
        st.listBox = new LinearLayout(act);
        st.listBox.setOrientation(LinearLayout.VERTICAL);
        scrollCol.addView(st.listBox);
        ScrollView scroll = new ScrollView(act);
        scroll.addView(scrollCol);
        LinearLayout.LayoutParams scrollLp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        root.addView(scroll, scrollLp);

        root.addView(optionsRow(st), gapTop(act));
        root.addView(footer(st), gapTop(act));

        st.dialog = SheetUi.bottomSheet(act, root);
        // The catalog cache refreshes in the background when it
        // is stale, so catalog facts and search stay current
        // without blocking the sheet.
        try {
            CatalogStore.refreshIfStale(act);
        } catch (Throwable t) {
            Core.nativeDiag("picker catalog refresh skipped: "
                + t.getClass().getSimpleName());
        }
        rebuild(st);
        // Remote sections fetch on sheet open, once per provider
        // for this sheet instance; the rows fill in as each reply
        // lands, and a failed fetch becomes one muted row in its
        // section instead of an empty section.
        for (ProviderStore.Record rec : st.providers) {
            startRemoteFetch(st, rec);
        }
    }

    /**
     * Starts one provider's model list fetch unless this sheet
     * already has it running or done. The result lands in the
     * per-instance cache and re-renders the sheet on the UI
     * thread; a failure stores its plain-words reason instead.
     */
    private static void startRemoteFetch(final State st,
                                         final ProviderStore.Record rec) {
        if (st.remoteLoading.contains(rec.id)
                || st.remoteDone.contains(rec.id)) {
            return;
        }
        st.remoteLoading.add(rec.id);
        st.remoteErrors.remove(rec.id);
        ModelCatalog.fetchRemoteModels(st.act, rec,
            new ModelCatalog.RemoteModelsCallback() {
                @Override public void onModels(
                        final List<ModelEntry> entries) {
                    st.act.runOnUiThread(new Runnable() {
                        @Override public void run() {
                            st.remoteLoading.remove(rec.id);
                            st.remoteDone.add(rec.id);
                            st.remoteModels.put(rec.id, entries);
                            if (st.dialog != null
                                    && st.dialog.isShowing()) {
                                rebuild(st);
                            }
                        }
                    });
                }
                @Override public void onError(final String reason) {
                    st.act.runOnUiThread(new Runnable() {
                        @Override public void run() {
                            st.remoteLoading.remove(rec.id);
                            st.remoteDone.add(rec.id);
                            st.remoteErrors.put(rec.id, reason);
                            if (st.dialog != null
                                    && st.dialog.isShowing()) {
                                rebuild(st);
                            }
                        }
                    });
                }
            });
    }

    /** Re-arms a provider section after a failed fetch, so its
     *  tap-to-retry row can fetch again. */
    private static void retryRemoteFetch(State st,
                                         ProviderStore.Record rec) {
        st.remoteDone.remove(rec.id);
        st.remoteErrors.remove(rec.id);
        startRemoteFetch(st, rec);
        rebuild(st);
    }

    private static LinearLayout.LayoutParams gapTop(Activity act) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        return lp;
    }

    // Header: title, the all-chats scope chip (chat entry only),
    // and close.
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

        if (!st.fromProviders) {
            // The scope chip: with an open thread it is a real
            // toggle between "All chats" and "This chat"; with
            // no thread it stays the decorative All chats label
            // it has always been and takes no tap. Plain accent
            // text with a chevron, no pill background.
            LinearLayout scope = new LinearLayout(act);
            scope.setOrientation(LinearLayout.HORIZONTAL);
            scope.setGravity(Gravity.CENTER_VERTICAL);
            st.scopeLabel = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_BADGE_TEXT, false);
            st.scopeLabel.setText(st.thisChat
                ? "This chat" : "All chats");
            scope.addView(st.scopeLabel);
            if (st.thread != null) {
                scope.setContentDescription("Model scope");
                scope.setOnClickListener(new View.OnClickListener() {
                    @Override
                    public void onClick(View v) {
                        st.thisChat = !st.thisChat;
                        Core.nativeDiag("picker scope: "
                            + (st.thisChat ? "this chat" : "all chats"));
                        applyScope(st);
                    }
                });
            }
            LinearLayout.LayoutParams chevLp =
                new LinearLayout.LayoutParams(
                    UiTheme.dp(act, CHEV_SIZE),
                    UiTheme.dp(act, CHEV_SIZE));
            chevLp.leftMargin = UiTheme.dp(act, ROW_GAP);
            scope.addView(UiTheme.iconView(act, R.drawable.ic_chev_down,
                CHEV_SIZE, UiTheme.COLOR_BADGE_TEXT), chevLp);
            row.addView(scope);
        }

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

    // Search field: a tall rounded rectangle, outline only with a
    // transparent interior, filtering rows by title or provider.
    private static View searchRow(final State st) {
        Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setBackground(UiTheme.roundedEdge(act, TRANSPARENT,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, false));
        int h = UiTheme.dp(act, UiTheme.PAD_CARD);
        row.setPadding(h, 0, h, 0);
        row.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(act, SEARCH_H)));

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

    // Switch provider: the pill opens the real provider list
    // (ProvidersActivity, the same screen the Settings route
    // reaches through Models and providers), where outside
    // providers are added, signed in to, and picked. The
    // trailing note names all providers from the Providers
    // entry, and the current provider from the chat entry.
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
        pillBtn.addView(UiTheme.iconView(act, R.drawable.ic_swap,
            SWAP_GLYPH, UiTheme.COLOR_TEXT));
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
                Core.nativeDiag("model picker: switch provider");
                act.startActivity(new Intent(act, ProvidersActivity.class));
            }
        });
        row.addView(pillBtn);

        TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText(st.fromProviders
            ? "All providers"
            : (st.currentEntry != null && st.currentEntry.isRemote()
                ? st.currentEntry.providerName
                : ModelCatalog.PROVIDER_NAME));
        LinearLayout.LayoutParams noteLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        noteLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        note.setLayoutParams(noteLp);
        row.addView(note);
        return row;
    }

    // Count line: "<N> models" plus the show-all toggle on the
    // left, the Edit list slot button and the refresh button on
    // the right, as in the reference count row.
    private static View countRow(final State st) {
        final Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);

        st.countView = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        st.countView.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        st.countView.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                st.showAll = !st.showAll;
                rebuild(st);
            }
        });
        row.addView(st.countView);

        // Edit list is an honest slot: this build has no editable
        // model list (order and visibility are the catalog's), so
        // the button opens the slot page naming the phase.
        TextView edit = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        edit.setText("Edit list");
        edit.setContentDescription("Edit list");
        edit.setPadding(UiTheme.dp(act, UiTheme.GAP), 0,
            UiTheme.dp(act, UiTheme.GAP), 0);
        edit.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (st.dialog != null) st.dialog.dismiss();
                SlotActivity.open(act, "Edit list", "Phase 1",
                    "Reordering and hiding models arrives with the "
                    + "provider system in Phase 1. Until then the "
                    + "list is the catalog order, and the star on a "
                    + "row is how you mark the models you use.");
            }
        });
        row.addView(edit);

        // Refresh is real: it re-reads the catalog from the Rust
        // core and re-renders the rows from the fresh list.
        LinearLayout refreshBox = new LinearLayout(act);
        refreshBox.setGravity(Gravity.CENTER);
        int boxSize = UiTheme.dp(act, UiTheme.ICON_BTN);
        refreshBox.setLayoutParams(
            new LinearLayout.LayoutParams(boxSize, boxSize));
        refreshBox.setContentDescription("Refresh models");
        refreshBox.addView(UiTheme.iconView(act, R.drawable.ic_refresh,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        refreshBox.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                st.models = ModelCatalog.loadLibrary(act);
                Core.nativeDiag("picker refresh: models="
                    + st.models.size());
                rebuild(st);
            }
        });
        row.addView(refreshBox);
        return row;
    }

    // Pinned options row: the Thinking only toggle pill on the
    // left (a real filter over the entries' thinking flag), and
    // the Model options slot button on the right.
    private static View optionsRow(final State st) {
        final Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);

        final LinearLayout toggle = new LinearLayout(act);
        toggle.setOrientation(LinearLayout.HORIZONTAL);
        toggle.setGravity(Gravity.CENTER_VERTICAL);
        int h = UiTheme.dp(act, UiTheme.PAD_CARD);
        int v = UiTheme.dp(act, UiTheme.GAP);
        toggle.setPadding(h, v, h, v);
        toggle.setContentDescription("Thinking only");
        toggle.addView(UiTheme.iconView(act, R.drawable.ic_brain,
            SWAP_GLYPH, UiTheme.COLOR_TEXT));
        TextView toggleText = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        toggleText.setText("Thinking only");
        LinearLayout.LayoutParams tLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        tLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        toggleText.setLayoutParams(tLp);
        toggle.addView(toggleText);
        styleThinkingToggle(st, toggle);
        toggle.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                st.thinkingOnly = !st.thinkingOnly;
                UiSettings.setThinkingOnly(act, st.thinkingOnly);
                Core.nativeDiag("picker thinking only: "
                    + st.thinkingOnly);
                styleThinkingToggle(st, toggle);
                rebuild(st);
            }
        });
        row.addView(toggle);
        row.addView(SheetUi.hSpacer(act));

        LinearLayout optionsBox = new LinearLayout(act);
        optionsBox.setGravity(Gravity.CENTER);
        optionsBox.setBackground(UiTheme.roundedEdge(act, TRANSPARENT,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, false));
        int boxSize = UiTheme.dp(act, OPTIONS_BOX);
        optionsBox.setLayoutParams(
            new LinearLayout.LayoutParams(boxSize, boxSize));
        optionsBox.setContentDescription("Model options");
        optionsBox.addView(UiTheme.iconView(act, R.drawable.ic_dots_h,
            OPTIONS_GLYPH, UiTheme.COLOR_TEXT));
        optionsBox.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (st.dialog != null) st.dialog.dismiss();
                SlotActivity.open(act, "Model options", "Phase 1",
                    "Per-model options arrive with the provider "
                    + "system in Phase 1, where each provider reports "
                    + "the options its models carry. The on-device "
                    + "engine exposes none in this build.");
            }
        });
        row.addView(optionsBox);
        return row;
    }

    private static void styleThinkingToggle(State st, View toggle) {
        Activity act = st.act;
        toggle.setSelected(st.thinkingOnly);
        if (st.thinkingOnly) {
            toggle.setBackground(UiTheme.pill(act,
                UiTheme.COLOR_BADGE_BG));
        } else {
            toggle.setBackground(UiTheme.roundedEdge(act, TRANSPARENT,
                UiTheme.COLOR_EDGE, 999, false));
        }
    }

    /**
     * Settles a scope change: the chip label, the display
     * current (the check mark and the footer follow the scope
     * being set), the footer wording, and the rows all re-render
     * from the new scope.
     */
    private static void applyScope(State st) {
        if (st.scopeLabel != null) {
            st.scopeLabel.setText(st.thisChat
                ? "This chat" : "All chats");
        }
        ModelEntry display = st.thisChat
            ? (st.overrideEntry != null
                ? st.overrideEntry : st.globalEntry)
            : (st.globalEntry != null
                ? st.globalEntry : st.overrideEntry);
        if (display != null) {
            st.currentEntry = display;
            st.currentFile = display.isRemote() ? "" : display.fileName;
        }
        refreshFooter(st);
        rebuild(st);
    }

    /** The footer scope line: the scope being set and the model
     *  that scope currently names. The Providers entry keeps its
     *  plain line, exactly as before. */
    private static String footerScopeText(State st, ModelEntry current) {
        if (st.fromProviders) return "For this selection";
        String scope = st.thisChat ? "For this chat" : "For all chats";
        return scope + ": "
            + (current == null ? "No model" : current.title);
    }

    /** The thinking value the sheet's current scope sets: the
     *  thread's override under This chat, else the global
     *  value. */
    private static boolean thinkingValue(State st) {
        if (st.thread != null && st.thisChat) {
            return UiSettings.thinkingEnabled(st.act, st.thread.id);
        }
        return UiSettings.thinkingEnabled(st.act);
    }

    /** Writes a thinking flip at the sheet's current scope. */
    private static void writeThinking(State st, boolean on) {
        if (st.thread != null && st.thisChat) {
            UiSettings.setThinkingForThread(st.act, st.thread.id, on);
            Core.nativeDiag("picker thinking set for this chat: " + on);
        } else {
            UiSettings.setThinkingEnabled(st.act, on);
            Core.nativeDiag("picker thinking set for all chats: " + on);
        }
    }

    /**
     * Re-reads the thinking row from the stored value and the
     * current scope: the switch position and the state line,
     * which names the scope the switch sets and, when the
     * selected model cannot think or runs on the on-device
     * engine, says that plainly.
     */
    private static void refreshThinkingRow(State st) {
        if (st.thinkingSwitch == null) return;
        boolean on = thinkingValue(st);
        st.thinkingSync = true;
        if (st.thinkingSwitch.isChecked() != on) {
            st.thinkingSwitch.setChecked(on);
        }
        st.thinkingSync = false;
        ModelEntry current = st.currentEntry != null
            ? st.currentEntry : currentEntry(st);
        String state;
        if (current != null && !current.supportsThinking) {
            state = "The selected model does not think.";
        } else {
            state = (on ? "On" : "Off")
                + (st.thread != null && st.thisChat
                    ? " for this chat" : " for all chats");
            if (current != null && !current.isRemote()) {
                state += ". The on-device engine manages its"
                    + " own thinking.";
            }
        }
        if (st.thinkingState != null) st.thinkingState.setText(state);
    }

    /**
     * The footer's Thinking row: brain icon, the label and its
     * state line, and the switch. Flipping the switch (or
     * tapping the row) writes the value at the current scope
     * at once; the menu of one control replaces the old header
     * pill and QuickMenu row.
     */
    private static View thinkingRow(final State st) {
        final Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(0, UiTheme.dp(act, UiTheme.ROW_PAD_V),
            0, UiTheme.dp(act, UiTheme.ROW_PAD_V));
        row.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));
        android.widget.ImageView icon = UiTheme.iconView(act,
            R.drawable.ic_brain, UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, UiTheme.ICON_GLYPH),
            UiTheme.dp(act, UiTheme.ICON_GLYPH));
        ilp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        icon.setLayoutParams(ilp);
        row.addView(icon);
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText("Thinking");
        col.addView(t);
        st.thinkingState = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        col.addView(st.thinkingState);
        row.addView(col);
        st.thinkingSwitch = new Switch(act);
        st.thinkingSwitch.setContentDescription("Thinking");
        st.thinkingSwitch.setOnCheckedChangeListener((btn, checked) -> {
            if (st.thinkingSync) return;
            writeThinking(st, checked);
            refreshThinkingRow(st);
        });
        row.addView(st.thinkingSwitch);
        row.setOnClickListener(v -> st.thinkingSwitch.setChecked(
            !st.thinkingSwitch.isChecked()));
        refreshThinkingRow(st);
        return row;
    }

    /** Rewrites the footer texts from the current scope. The
     *  footer views are built once, so a scope toggle updates
     *  them through the stored references. */
    private static void refreshFooter(State st) {
        refreshThinkingRow(st);
        if (st.footerScope == null) return;
        ModelEntry current = st.currentEntry != null
            ? st.currentEntry : currentEntry(st);
        st.footerScope.setText(footerScopeText(st, current));
        if (st.footerName != null) {
            st.footerName.setText(current == null
                ? "No model" : current.title);
        }
        if (st.footerSub != null) {
            st.footerSub.setText(current == null
                ? ModelCatalog.PROVIDER_NAME : current.providerName);
        }
        if (st.footerBtnText != null) {
            st.footerBtnText.setText(current == null
                ? "No model selected" : "Current model");
        }
    }

    /**
     * Writes a This chat pick as the thread override, in the
     * (providerId, modelId) form ModelScope defines, and keeps
     * the in-memory thread and sheet state in step. The global
     * active selection is not touched.
     */
    private static void writeOverride(State st, ModelEntry e) {
        String providerId = ModelScope.providerIdFor(e);
        String modelId = ModelScope.modelIdFor(e);
        ChatStore.setModelScope(st.act, st.thread.id,
            providerId, modelId);
        st.thread.providerId = providerId;
        st.thread.modelId = modelId;
        st.hasOverride = true;
        st.overrideEntry = e;
        Core.nativeDiag("picker per-chat model set: "
            + providerId + "/" + modelId);
    }

    /**
     * The "Use the global model" row tap: the override is
     * cleared through ChatStore (both ids empty), the sheet
     * closes, and the host reverts this chat to the global
     * selection through the callback.
     */
    private static void clearOverride(final State st) {
        ChatStore.setModelScope(st.act, st.thread.id, "", "");
        st.thread.providerId = "";
        st.thread.modelId = "";
        st.hasOverride = false;
        st.overrideEntry = null;
        st.thisChat = false;
        Core.nativeDiag("picker per-chat model cleared for thread "
            + st.thread.id);
        if (st.dialog != null) st.dialog.dismiss();
        if (st.cb != null) st.cb.onUseGlobalModel();
    }

    // Footer: divider, the entry-dependent scope label, the
    // current model name with its provider name and the details
    // info button, and the disabled state-display button.
    private static View footer(final State st) {
        final Activity act = st.act;
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);

        View divider = new View(act);
        divider.setBackgroundColor(UiTheme.COLOR_EDGE);
        divider.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(act, DIVIDER_H)));
        col.addView(divider);

        col.addView(thinkingRow(st));

        final ModelEntry current = st.currentEntry != null
            ? st.currentEntry : currentEntry(st);
        st.footerScope = UiTheme.text(act, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        st.footerScope.setText(footerScopeText(st, current));
        col.addView(st.footerScope, gapTop(act));

        LinearLayout nameRow = new LinearLayout(act);
        nameRow.setOrientation(LinearLayout.HORIZONTAL);
        nameRow.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout nameCol = new LinearLayout(act);
        nameCol.setOrientation(LinearLayout.VERTICAL);
        st.footerName = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        st.footerName.setText(current == null ? "No model" : current.title);
        nameCol.addView(st.footerName);
        st.footerSub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        st.footerSub.setText(current == null
            ? ModelCatalog.PROVIDER_NAME : current.providerName);
        nameCol.addView(st.footerSub);
        nameRow.addView(nameCol, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        nameRow.addView(infoButton(st, current));
        col.addView(nameRow);

        // State display only, as in the reference: the button is
        // disabled, in disabled styling, and does not act.
        LinearLayout btn = new LinearLayout(act);
        btn.setOrientation(LinearLayout.HORIZONTAL);
        btn.setGravity(Gravity.CENTER);
        btn.setEnabled(false);
        btn.setBackground(UiTheme.rounded(act, UiTheme.COLOR_FOOTER_BTN_BG,
            UiTheme.RADIUS_CARD));
        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(act, FOOTER_BTN_H));
        btnLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        btn.setLayoutParams(btnLp);
        st.footerBtnText = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        st.footerBtnText.setText(current == null
            ? "No model selected" : "Current model");
        btn.addView(st.footerBtnText);
        if (current != null) {
            LinearLayout.LayoutParams chkLp =
                new LinearLayout.LayoutParams(
                    UiTheme.dp(act, CHECK_GLYPH),
                    UiTheme.dp(act, CHECK_GLYPH));
            chkLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
            btn.addView(UiTheme.iconView(act, R.drawable.ic_check,
                CHECK_GLYPH, UiTheme.COLOR_MUTED), chkLp);
        }
        col.addView(btn);
        return col;
    }

    // The circled-i details button at the footer's right: drawn
    // as a ring with an "i" glyph. It reports the selected model's
    // real facts (provider, context, size, download state).
    private static View infoButton(final State st,
                                   final ModelEntry current) {
        final Activity act = st.act;
        LinearLayout box = new LinearLayout(act);
        box.setGravity(Gravity.CENTER);
        int boxSize = UiTheme.dp(act, INFO_BOX);
        box.setLayoutParams(
            new LinearLayout.LayoutParams(boxSize, boxSize));
        box.setContentDescription("Selected model details");
        LinearLayout ring = new LinearLayout(act);
        ring.setGravity(Gravity.CENTER);
        GradientDrawable circle = new GradientDrawable();
        circle.setShape(GradientDrawable.OVAL);
        circle.setColor(TRANSPARENT);
        circle.setStroke(UiTheme.dp(act, 1), UiTheme.COLOR_MUTED);
        ring.setBackground(circle);
        int ringSize = UiTheme.dp(act, INFO_RING);
        ring.setLayoutParams(
            new LinearLayout.LayoutParams(ringSize, ringSize));
        TextView glyph = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, true);
        glyph.setText("i");
        glyph.setGravity(Gravity.CENTER);
        ring.addView(glyph);
        box.addView(ring);
        box.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                // Read the scope's current at tap time, so the
                // details follow a scope toggle made after the
                // footer was built.
                final ModelEntry current = st.currentEntry != null
                    ? st.currentEntry : currentEntry(st);
                if (current == null) {
                    Core.nativeDiag("picker details: no model selected");
                    Toast.makeText(act, "No model selected yet.",
                        Toast.LENGTH_SHORT).show();
                    return;
                }
                String details = current.title + " - "
                    + current.providerName + " - "
                    + current.contextLabel() + " - "
                    + current.sizeText + " - "
                    + (current.isRemote()
                        ? "Remote model"
                        : (downloaded(act, current)
                            ? "On this phone" : "Not downloaded"));
                Core.nativeDiag("picker details: " + details);
                Toast.makeText(act, details,
                    Toast.LENGTH_LONG).show();
            }
        });
        return box;
    }

    /**
     * The one re-render path: tabs, count line, and rows all come
     * from the same filtered list, so a tab switch, a search edit,
     * a star toggle, the thinking-only filter, and the show-all
     * toggle each just call this.
     */
    private static void rebuild(State st) {
        rebuildTabs(st);
        List<ModelEntry> visible = visibleModels(st);
        int total = visible.size();
        if (st.tab == TAB_ALL) {
            for (ProviderStore.Record rec : st.providers) {
                total += remoteVisible(st, rec).size();
            }
        }
        st.countView.setText(total + " models \u00B7 "
            + (st.showAll ? "Show less" : "Show all"));
        st.listBox.removeAllViews();
        if (st.hasOverride && st.thread != null) {
            // The reset row: plain text, shown only while the
            // open thread carries an override, clearing it back
            // to the global model.
            TextView useGlobal = UiTheme.text(st.act,
                UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, false);
            useGlobal.setText("Use the global model");
            useGlobal.setContentDescription("Use the global model");
            LinearLayout.LayoutParams ugLp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            ugLp.topMargin = UiTheme.dp(st.act, ROW_GAP);
            ugLp.bottomMargin = UiTheme.dp(st.act, ROW_GAP);
            useGlobal.setLayoutParams(ugLp);
            useGlobal.setOnClickListener(new View.OnClickListener() {
                @Override
                public void onClick(View v) {
                    clearOverride(st);
                }
            });
            st.listBox.addView(useGlobal);
        }
        if (visible.isEmpty() && st.tab != TAB_ALL) {
            TextView empty = UiTheme.text(st.act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            empty.setText("Nothing here yet.");
            st.listBox.addView(empty);
        }
        int shown = st.showAll
            ? visible.size()
            : Math.min(visible.size(), PREVIEW_COUNT);
        for (int i = 0; i < shown; i++) {
            st.listBox.addView(modelRow(st, visible.get(i)));
        }
        if (st.tab == TAB_ALL) {
            if (visible.isEmpty() && st.providers.isEmpty()) {
                TextView empty = UiTheme.text(st.act,
                    UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
                empty.setText("Nothing here yet.");
                st.listBox.addView(empty);
            }
            for (ProviderStore.Record rec : st.providers) {
                st.listBox.addView(providerSection(st, rec));
            }
        }
        addCatalogSection(st);
    }

    /**
     * The "From the catalog" search section: with a search
     * query of two or more characters, up to
     * CatalogRows.SEARCH_SECTION_LIMIT catalog hits render
     * after the sheet's own results, with the catalog's age
     * label in small text at the foot of the section. Row
     * building and formatting live in CatalogRows.
     */
    private static void addCatalogSection(final State st) {
        String q = st.query.trim();
        if (q.length() < CatalogRows.SEARCH_MIN_CHARS) return;
        List<Catalog.Hit> hits;
        try {
            hits = Catalog.search(q);
        } catch (Throwable t) {
            Core.nativeDiag("picker catalog search failed: "
                + t.getClass().getSimpleName());
            return;
        }
        if (hits == null || hits.isEmpty()) return;
        Activity act = st.act;
        TextView header = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        header.setText("From the catalog");
        LinearLayout.LayoutParams hLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        hLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        header.setLayoutParams(hLp);
        st.listBox.addView(header);
        int shown = Math.min(hits.size(),
            CatalogRows.SEARCH_SECTION_LIMIT);
        for (int i = 0; i < shown; i++) {
            final Catalog.Hit hit = hits.get(i);
            st.listBox.addView(CatalogRows.hitRow(act, hit,
                new View.OnClickListener() {
                    @Override public void onClick(View v) {
                        onCatalogHit(st, hit);
                    }
                }));
        }
        String age = null;
        try {
            age = CatalogStore.ageLabel(act);
        } catch (Throwable ignored) {}
        if (age != null && !age.isEmpty()) {
            st.listBox.addView(mutedRow(act, age));
        }
    }

    /**
     * A tap on a catalog hit. When a configured provider maps
     * to the hit's catalog provider (CatalogRows.matchProvider:
     * preset key first, base URL host second), the hit's model
     * is selected on that provider through the same code path a
     * normal row tap uses. When none is configured, a plain
     * note names the Providers screen and nothing is selected.
     */
    private static void onCatalogHit(State st, Catalog.Hit hit) {
        Activity act = st.act;
        ProviderStore.Record rec =
            CatalogRows.matchProvider(st.providers, hit);
        if (rec == null) {
            Core.nativeDiag("picker catalog hit: no configured "
                + "provider for " + hit.providerId);
            Toast.makeText(act, "Add " + hit.providerName
                + " in Providers to use this model",
                Toast.LENGTH_LONG).show();
            return;
        }
        ModelEntry e = ModelCatalog.remoteEntry(act, rec, hit.modelId);
        // A catalog pick under This chat is a per-chat pick
        // like any other row: the override is written and the
        // global selection stays untouched. pickRemoteEntry
        // carries exactly that logic.
        pickRemoteEntry(st, e);
    }

    /**
     * Selects a remote entry for the picker's current scope and
     * closes the sheet, exactly the way a model row's card click
     * selects a remote row: under This chat with an open thread
     * the pick writes only the thread override and reports
     * through onPickForChat; otherwise it writes the global
     * active selection and reports through onPick.
     */
    private static void pickRemoteEntry(State st, ModelEntry e) {
        Activity act = st.act;
        if (st.dialog != null) st.dialog.dismiss();
        if (st.cb == null) return;
        if (st.thisChat && st.thread != null) {
            writeOverride(st, e);
            st.cb.onPickForChat(e);
            return;
        }
        ProviderStore.setActivePinned(act, e.providerId,
            e.remoteModelId);
        st.cb.onPick(e);
    }

    /**
     * The AddCustomModelDialog callback: the model is already
     * stored, so this builds its entry, puts it at the front of
     * the provider's cached list for this sheet, and selects it
     * at once for the current scope. The entry comes from the
     * cache after a re-merge when the provider's list already
     * carries the id (the fetched data wins, marked custom);
     * otherwise it is built fresh through ModelCatalog and
     * marked custom with the stored reasoning flag.
     */
    private static void onCustomModelAdded(final State st,
            final ProviderStore.Record rec, final String modelId) {
        Activity act = st.act;
        Boolean reasoning = null;
        try {
            for (ProviderStore.CustomModel cm
                    : ProviderStore.customModels(act, rec.id)) {
                if (cm != null && modelId.equals(cm.id)) {
                    reasoning = cm.reasoning;
                    break;
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("custom model readback failed for "
                + rec.name + ": " + e);
        }
        List<ModelEntry> cached = st.remoteModels.get(rec.id);
        ModelEntry entry = null;
        if (cached != null) {
            List<ModelEntry> merged =
                ModelCatalog.mergeCustomModels(act, rec, cached);
            for (int i = 0; i < merged.size(); i++) {
                if (modelId.equals(merged.get(i).remoteModelId)) {
                    entry = merged.remove(i);
                    break;
                }
            }
            if (entry == null) {
                entry = ModelCatalog.remoteEntry(act, rec, modelId)
                    .withCustom(reasoning);
            }
            merged.add(0, entry);
            st.remoteModels.put(rec.id, merged);
        } else {
            entry = ModelCatalog.remoteEntry(act, rec, modelId)
                .withCustom(reasoning);
            List<ModelEntry> fresh = new ArrayList<ModelEntry>();
            fresh.add(entry);
            st.remoteModels.put(rec.id, fresh);
        }
        st.remoteDone.add(rec.id);
        st.remoteLoading.remove(rec.id);
        st.remoteErrors.remove(rec.id);
        Core.nativeDiag("picker custom model added and selected: "
            + rec.name + "/" + modelId);
        pickRemoteEntry(st, entry);
    }

    /**
     * One configured provider's section in the All models tab:
     * a header row naming the provider and its fetch state, then
     * its model rows, or one muted state row (tap to load, loading,
     * or the plain failure reason, which taps to retry). A failed
     * provider never hides the section and never crashes the sheet.
     */
    private static View providerSection(final State st,
                                        final ProviderStore.Record rec) {
        Activity act = st.act;
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams colLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        colLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        col.setLayoutParams(colLp);

        LinearLayout header = new LinearLayout(act);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        TextView name = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(rec.name);
        header.addView(name, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView state = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        String error = st.remoteErrors.get(rec.id);
        List<ModelEntry> entries = remoteVisible(st, rec);
        if (error != null) {
            state.setText("Could not load models");
        } else if (st.remoteLoading.contains(rec.id)) {
            state.setText("Loading models...");
        } else if (st.remoteDone.contains(rec.id)) {
            state.setText(entries.size() + " models");
        } else {
            state.setText("Tap to load models");
        }
        header.addView(state);
        // The custom model entry point (NG11) lives at the right
        // end of the section header, after the state text: the
        // reference puts it in an overflow menu, but this sheet
        // has no overflow menu and its sections are per-provider,
        // so the header of the provider's own section is where
        // the provider is listed. Eligibility: sections exist
        // only for remote provider records (local models never
        // get a section here, so they are excluded by
        // construction), and this app has no ChatGPT-subscription
        // provider type, so no section needs excluding on that
        // ground either. Every section is therefore eligible.
        TextView custom = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_BADGE_TEXT, false);
        custom.setText("Custom model");
        custom.setContentDescription("Custom model");
        LinearLayout.LayoutParams customLp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        customLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        custom.setLayoutParams(customLp);
        custom.setPadding(UiTheme.dp(act, UiTheme.GAP), 0, 0, 0);
        custom.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                AddCustomModelDialog.show(act, rec,
                    new AddCustomModelDialog.Callback() {
                        @Override public void onAdded(String modelId) {
                            onCustomModelAdded(st, rec, modelId);
                        }
                    });
            }
        });
        header.addView(custom);
        col.addView(header);

        if (error != null) {
            TextView fail = mutedRow(act,
                "Could not load models: " + error);
            fail.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    retryRemoteFetch(st, rec);
                }
            });
            col.addView(fail);
            return col;
        }
        if (!st.remoteDone.contains(rec.id)) {
            TextView tap = mutedRow(act,
                st.remoteLoading.contains(rec.id)
                    ? "Loading models..." : "Tap to load models");
            tap.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    startRemoteFetch(st, rec);
                    rebuild(st);
                }
            });
            col.addView(tap);
            return col;
        }
        if (entries.isEmpty()) {
            col.addView(mutedRow(act, "No models listed."));
            return col;
        }
        int shown = st.showAll
            ? entries.size()
            : Math.min(entries.size(), PREVIEW_COUNT);
        for (int i = 0; i < shown; i++) {
            col.addView(modelRow(st, entries.get(i)));
        }
        return col;
    }

    private static TextView mutedRow(Activity act, String text) {
        TextView t = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        t.setText(text);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, ROW_GAP);
        lp.bottomMargin = UiTheme.dp(act, ROW_GAP);
        t.setLayoutParams(lp);
        return t;
    }

    /** One provider's fetched entries after the shared filters. */
    private static List<ModelEntry> remoteVisible(State st,
            ProviderStore.Record rec) {
        List<ModelEntry> base = st.remoteModels.get(rec.id);
        if (base == null) return new ArrayList<ModelEntry>();
        return applyFilters(st, base);
    }

    private static void rebuildTabs(final State st) {
        Activity act = st.act;
        st.tabsBox.removeAllViews();
        for (int i = 0; i < TAB_LABELS.length; i++) {
            final int tab = i;
            TextView t = UiTheme.segButton(act, TAB_LABELS[i],
                tab == st.tab);
            if (tab == st.tab) {
                // Muted slate fill, not the saturated bubble blue:
                // override the segButton fill with the sampled slate.
                t.setBackground(UiTheme.pill(act,
                    UiTheme.COLOR_SELECT_SLATE));
                t.setTextColor(UiTheme.COLOR_TEXT);
            } else {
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

    /**
     * Tab order first, then the thinking-only filter, then the
     * case-insensitive title-or-provider search filter.
     */
    private static List<ModelEntry> visibleModels(State st) {
        List<ModelEntry> base = new ArrayList<>();
        if (st.tab == TAB_RECENT) {
            // Recents are keyed by file name for local models and
            // by entry id for remote ones (their file name is
            // empty); findByKey resolves either form.
            for (String key : UiSettings.recents(st.act)) {
                ModelEntry e = findByKey(st, key);
                if (e != null) base.add(e);
            }
        } else if (st.tab == TAB_FAVS) {
            Set<String> favs = UiSettings.favourites(st.act);
            for (ModelEntry e : st.models) {
                if (favs.contains(favKey(e))) base.add(e);
            }
            for (String key : favs) {
                if (!key.startsWith("remote:")) continue;
                ModelEntry e = findByKey(st, key);
                if (e != null && !base.contains(e)) base.add(e);
            }
        } else {
            base.addAll(st.models);
        }
        return applyFilters(st, base);
    }

    /** The thinking-only filter, then the search filter. */
    private static List<ModelEntry> applyFilters(State st,
                                                 List<ModelEntry> base) {
        List<ModelEntry> filtered = new ArrayList<>();
        for (ModelEntry e : base) {
            // The Thinking only filter judges provider rows by
            // the catalog: a row is hidden only when the catalog
            // carries it and says reasoning is false. Rows with
            // no catalog entry and local on-device rows always
            // pass (CatalogRows.passesThinking).
            if (st.thinkingOnly
                    && !CatalogRows.passesThinking(st.act, e)) {
                continue;
            }
            filtered.add(e);
        }
        String q = st.query.trim().toLowerCase();
        if (q.isEmpty()) return filtered;
        List<ModelEntry> out = new ArrayList<>();
        for (ModelEntry e : filtered) {
            boolean titleHit = e.title != null
                && e.title.toLowerCase().contains(q);
            boolean providerHit = e.providerName.toLowerCase()
                .contains(q);
            if (titleHit || providerHit) out.add(e);
        }
        return out;
    }

    /**
     * The UiSettings key for an entry: the file name for a local
     * model, the entry id for a remote one. UiSettings stores
     * plain strings and cannot tell the two apart, so the picker
     * passes the right key at its own call sites.
     */
    private static String favKey(ModelEntry e) {
        return e.isRemote() ? e.id : e.fileName;
    }

    /**
     * Resolves a favourites or recents key to an entry: a local
     * file name against the catalog list, a remote entry id
     * against this sheet's fetched cache, and, failing that, a
     * remote entry rebuilt from the id itself (the id carries the
     * provider record id and the model id), so a recent or
     * favourite remote model renders even before its provider's
     * list has loaded.
     */
    private static ModelEntry findByKey(State st, String key) {
        if (key == null) return null;
        ModelEntry local = byFile(st.models, key);
        if (local != null) return local;
        for (List<ModelEntry> entries : st.remoteModels.values()) {
            for (ModelEntry e : entries) {
                if (key.equals(e.id)) return e;
            }
        }
        if (!key.startsWith("remote:")) return null;
        String rest = key.substring("remote:".length());
        int sep = rest.indexOf(':');
        if (sep <= 0 || sep == rest.length() - 1) return null;
        ProviderStore.Record rec = ProviderStore.get(st.act,
            rest.substring(0, sep));
        if (rec == null) return null;
        return ModelCatalog.remoteEntry(st.act, rec,
            rest.substring(sep + 1));
    }

    private static View modelRow(final State st, final ModelEntry e) {
        final Activity act = st.act;
        // Local rows key the current check on the file name, as
        // before; remote rows have no file name, so they key on
        // the entry id of the current entry (or, when the caller
        // did not hand one over, the stored active selection).
        final boolean isCurrent = e.isRemote()
            ? (st.currentEntry != null
                ? e.id.equals(st.currentEntry.id)
                : e.id.equals(activeRemoteId(act)))
            : (e.fileName != null && e.fileName.equals(st.currentFile));
        final boolean onPhone = downloaded(act, e);
        final boolean fav = UiSettings.isFavourite(act, favKey(e));

        // The card and the favourite star are siblings, as in the
        // reference: the star sits in its own column outside the
        // card, so it never shifts the card's right edge.
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rowLp.topMargin = UiTheme.dp(act, ROW_GAP);
        rowLp.bottomMargin = UiTheme.dp(act, ROW_GAP);
        row.setLayoutParams(rowLp);

        LinearLayout card = new LinearLayout(act);
        card.setOrientation(LinearLayout.HORIZONTAL);
        card.setGravity(Gravity.CENTER_VERTICAL);
        int hp = UiTheme.dp(act, UiTheme.PAD_CARD);
        int vp = UiTheme.dp(act, UiTheme.ROW_PAD_V);
        card.setPadding(hp, vp, hp, vp);
        if (isCurrent) {
            // Slate fill with a thin light outline, per reference.
            card.setBackground(UiTheme.roundedEdge(act,
                UiTheme.COLOR_SELECT_SLATE, UiTheme.COLOR_BADGE_TEXT,
                UiTheme.RADIUS_CARD, false));
        } else {
            card.setBackground(UiTheme.rounded(act,
                UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        }
        card.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        card.addView(providerTile(act, e, isCurrent));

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
        sub.setText(subtitle(e, isCurrent, onPhone));
        col.addView(sub);
        // Catalog facts for a provider row: the window and max
        // reply line, then the capability chips, both only when
        // the catalog carries the model. A row with no catalog
        // entry renders exactly as before.
        Catalog.Facts facts = e.isRemote()
            ? CatalogRows.factsFor(act, e) : null;
        if (facts != null) {
            String line = CatalogRows.factsLine(facts);
            if (!line.isEmpty()) {
                TextView factsView = UiTheme.text(act,
                    UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
                factsView.setText(line);
                col.addView(factsView);
            }
            View catChips = CatalogRows.chipsRow(act, facts);
            if (catChips != null) col.addView(catChips);
        } else if (e.hasCapabilities()) {
            col.addView(chipsRow(act, e));
        }
        if (e.hasRateLine()) {
            TextView rate = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            rate.setText(e.rateLine);
            col.addView(rate);
        }
        if (e.hasCompanion()) {
            // A paired row names both halves honestly: the
            // senses and the companion size when the pair is
            // whole or still to download, and the missing
            // companion state when only the main file is here.
            TextView pair = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            if (ModelCatalog.isCompanionMissing(act, e)) {
                pair.setText("Vision and audio file missing:"
                    + " text only for now");
            } else if (onPhone) {
                pair.setText(e.senses);
            } else {
                pair.setText(e.senses + " \u00B7 Vision and audio file "
                    + e.companionSizeText());
            }
            col.addView(pair);
        }
        card.addView(col);

        if (isCurrent) card.addView(checkBadge(act));
        row.addView(card);

        LinearLayout starBox = new LinearLayout(act);
        starBox.setGravity(Gravity.CENTER);
        int starSize = UiTheme.dp(act, STAR_BOX);
        starBox.setLayoutParams(
            new LinearLayout.LayoutParams(starSize, starSize));
        starBox.setContentDescription("Favourite");
        starBox.addView(UiTheme.iconView(act, fav
                ? R.drawable.ic_star_fill : R.drawable.ic_star,
            UiTheme.ICON_GLYPH,
            fav ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_MUTED));
        starBox.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                boolean on = UiSettings.toggleFavourite(act, favKey(e));
                Core.nativeDiag("favourite " + (on ? "added: " : "removed: ")
                    + favKey(e));
                rebuild(st);
            }
        });
        row.addView(starBox);

        if (e.custom) {
            // The remove box for a custom model, a sibling of the
            // star box in its own column, drawn with the sheet's
            // existing close glyph. Tapping it removes the custom
            // model from the store and drops the entry from this
            // sheet's cache, then rebuilds. The cache is per
            // sheet instance, so when the provider's own fetched
            // list also carries this id, that plain fetched entry
            // comes back on the next sheet open through the fresh
            // fetch and merge; within this sheet the row is gone,
            // which is the honest state after a removal.
            LinearLayout removeBox = new LinearLayout(act);
            removeBox.setGravity(Gravity.CENTER);
            int removeSize = UiTheme.dp(act, STAR_BOX);
            removeBox.setLayoutParams(
                new LinearLayout.LayoutParams(removeSize, removeSize));
            removeBox.setContentDescription("Remove custom model");
            removeBox.addView(UiTheme.iconView(act, R.drawable.ic_close,
                UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
            removeBox.setOnClickListener(new View.OnClickListener() {
                @Override
                public void onClick(View v) {
                    ProviderStore.removeCustomModel(act, e.providerId,
                        e.remoteModelId);
                    List<ModelEntry> cached =
                        st.remoteModels.get(e.providerId);
                    if (cached != null) {
                        for (int i = cached.size() - 1; i >= 0; i--) {
                            if (cached.get(i).id.equals(e.id)) {
                                cached.remove(i);
                            }
                        }
                    }
                    Core.nativeDiag("custom model removed: "
                        + e.providerId + "/" + e.remoteModelId);
                    rebuild(st);
                }
            });
            row.addView(removeBox);
        }

        card.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (st.dialog != null) st.dialog.dismiss();
                if (st.cb == null) return;
                if (st.thisChat && st.thread != null
                        && (e.isRemote() || onPhone)) {
                    // This chat scope: the pick lands on the
                    // thread override only. The global active
                    // selection and the saved local selection
                    // both stay exactly as they were.
                    writeOverride(st, e);
                    st.cb.onPickForChat(e);
                } else if (e.isRemote()) {
                    // Record the active provider and model first,
                    // so the chat load and the next launch restore
                    // restore this pick, then take the same
                    // selection callback the local path uses.
                    ProviderStore.setActivePinned(act, e.providerId,
                        e.remoteModelId);
                    st.cb.onPick(e);
                } else if (onPhone) {
                    st.cb.onPick(e);
                } else {
                    st.cb.onDownload(e);
                }
            }
        });
        return row;
    }

    /** The entry id of the stored active remote selection, or "". */
    private static String activeRemoteId(Activity act) {
        String id = ProviderStore.activeId(act);
        String model = ProviderStore.activeModel(act);
        if (id.isEmpty() || model.isEmpty()) return "";
        return "remote:" + id + ":" + model;
    }

    /**
     * The reference subtitle: provider facts only. The download
     * state is appended only for a model that is not on the phone
     * yet, because tapping such a row starts its download and the
     * row has to say so before the tap.
     */
    private static String subtitle(ModelEntry e, boolean isCurrent,
                                   boolean onPhone) {
        StringBuilder sb = new StringBuilder();
        sb.append(e.providerName);
        if (e.custom) sb.append(" \u00B7 Custom");
        if (isCurrent) sb.append(" \u00B7 Current");
        String ctx = e.contextLabel();
        if (!ctx.isEmpty()) sb.append(" \u00B7 ").append(ctx);
        if (!onPhone) {
            sb.append(" \u00B7 ").append(e.sizeText)
                .append(" - not downloaded");
        }
        return sb.toString();
    }

    /** The small provider tile: rounded square, provider initial. */
    private static View providerTile(Activity act, ModelEntry e,
                                     boolean isCurrent) {
        LinearLayout tile = new LinearLayout(act);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(act, isCurrent
            ? UiTheme.COLOR_BADGE_BG : UiTheme.COLOR_SURFACE,
            TILE_RADIUS));
        int tileSize = UiTheme.dp(act, PROVIDER_TILE);
        tile.setLayoutParams(
            new LinearLayout.LayoutParams(tileSize, tileSize));
        TextView letter = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, true);
        letter.setText(firstLetter(e.providerName));
        tile.addView(letter);
        return tile;
    }

    /**
     * The capability chips line: one icon-plus-label chip per
     * capability the entry actually carries, each described the
     * way the reference describes it. Flags that are false render
     * nothing, so no chip ever claims a missing capability.
     */
    private static View chipsRow(Activity act, ModelEntry e) {
        LinearLayout chips = new LinearLayout(act);
        chips.setOrientation(LinearLayout.HORIZONTAL);
        chips.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, ROW_GAP);
        chips.setLayoutParams(lp);
        boolean first = true;
        if (e.supportsThinking) {
            chips.addView(chip(act, R.drawable.ic_brain, "Thinking",
                "Thinking: Reported by this provider", !first));
            first = false;
        }
        if (e.supportsTools) {
            chips.addView(chip(act, R.drawable.ic_sliders, "Tools",
                "Tools: Reported by this provider", !first));
            first = false;
        }
        if (e.supportsImages) {
            chips.addView(chip(act, R.drawable.ic_image, "Images",
                "Images: Reported by this provider", !first));
        }
        return chips;
    }

    private static View chip(Activity act, int iconRes, String label,
                             String description, boolean withGap) {
        LinearLayout chip = new LinearLayout(act);
        chip.setOrientation(LinearLayout.HORIZONTAL);
        chip.setGravity(Gravity.CENTER_VERTICAL);
        chip.setContentDescription(description);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        if (withGap) lp.leftMargin = UiTheme.dp(act, CHIP_GAP);
        chip.setLayoutParams(lp);
        chip.addView(UiTheme.iconView(act, iconRes, CHIP_GLYPH,
            UiTheme.COLOR_MUTED));
        TextView text = UiTheme.text(act, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        text.setText(label);
        LinearLayout.LayoutParams tLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        tLp.leftMargin = UiTheme.dp(act, ROW_GAP);
        text.setLayoutParams(tLp);
        chip.addView(text);
        return chip;
    }

    /** The current model's check: small check inside a circle ring. */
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
        lp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        box.setLayoutParams(lp);
        box.setContentDescription("Selected");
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
        // A remote model has no file to download: it counts as
        // available, so its row picks instead of downloading and
        // its subtitle carries no size or download note.
        if (e.isRemote()) return true;
        if (e.fileName == null) return false;
        File f = new File(act.getFilesDir(), e.fileName);
        return f.exists() && f.length() == e.bytes;
    }

    private static String firstLetter(String title) {
        if (title == null || title.isEmpty()) return "?";
        return title.substring(0, 1).toUpperCase();
    }
}
