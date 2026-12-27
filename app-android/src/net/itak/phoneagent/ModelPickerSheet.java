package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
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
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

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
 * rows, then a pinned options row. The current model's card
 * carries the Thinking switch (since 0.36.4 the picker owns the
 * thinking control; since 0.36.13 the switch lives on the
 * current model's card, at David's call): it reads and writes
 * the thinking value for the scope the sheet is setting,
 * through UiSettings. One rebuild() re-renders the tabs, the
 * count line, and the rows whenever the tab, the search text, a
 * favourite, the thinking-only filter, or the show-all state
 * changes, so they never drift apart. Since NG10 (0.36.17)
 * the card's thinking control is the ladder, not the
 * switch: the core resolves the scope's stored level
 * against the current model's own vocabulary and the row
 * shows the resolved label and detail lines; tapping
 * opens the level menu.
 *
 * The entry point matters, as in the reference captures: opened
 * from chat, the header carries the scope chip and the Thinking
 * row's state line names the scope it is setting; opened from
 * Providers, there is no chip.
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
    private static final int OPTIONS_BOX = 44;
    private static final int OPTIONS_GLYPH = 22;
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
         *  be recognised for the check mark. */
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
         *  the current check follows whichever the current
         *  scope sets. */
        ModelEntry globalEntry;
        ModelEntry overrideEntry;
        TextView scopeLabel;
        /** The thinking row's resolved level label (NG10). */
        TextView thinkingValue;
        TextView thinkingState;
        /** The last NG10 resolution for the current entry, as
         *  the core answered it: the level menu reads its
         *  offered levels and resolved level from here. */
        JSONObject thinkingResolution;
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
        /** Model visibility snapshot (KG10), loaded at sheet
         *  open and reloaded after the Manage models sheet
         *  saves: hidden models get no row in any list here. */
        ModelVisibility.State visibility;
    }

    /** Chat entry point: scope chip shown. */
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
     * scope chip, and the provider row names all providers.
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
                // mark names it.
                st.currentEntry = st.overrideEntry;
                st.currentFile = st.overrideEntry.isRemote()
                    ? "" : st.overrideEntry.fileName;
            }
        }
        st.thinkingOnly = UiSettings.thinkingOnly(act);
        st.visibility = ModelVisibility.load(act);
        for (ProviderStore.Record rec : ProviderStore.list(act)) {
            if (rec.enabled) st.providers.add(rec);
        }

        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        root.addView(headerRow(st));

        // One scroll area for search, provider row, tabs, count
        // line, and rows, as in the reference: only the header
        // and the options row stay pinned.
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

        // Edit list opens the real Manage models sheet
        // (KG10): the draft visibility editor over this
        // sheet's own lists. It opens above this sheet, and
        // when it saves, this sheet reloads the visibility
        // snapshot and rebuilds, so a model hidden there
        // loses its row here at once.
        TextView edit = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        edit.setText("Edit list");
        edit.setContentDescription("Edit list");
        edit.setPadding(UiTheme.dp(act, UiTheme.GAP), 0,
            UiTheme.dp(act, UiTheme.GAP), 0);
        edit.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                String initial = st.currentEntry != null
                    && st.currentEntry.isRemote()
                    ? st.currentEntry.providerId
                    : st.visibility.localProviderId;
                ModelVisibilitySheet.show(st.act, st.models,
                    st.providers, st.remoteModels, initial,
                    new Runnable() {
                        @Override public void run() {
                            st.visibility =
                                ModelVisibility.load(st.act);
                            rebuild(st);
                        }
                    });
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
     * current (the check mark follows the scope being set),
     * and the rows all re-render from the new scope. The
     * rebuilt current card's Thinking row reads the new
     * scope's value at build; the refresh here covers the
     * switch still on screen until the rebuild lands.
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
        refreshThinkingRow(st);
        rebuild(st);
    }

    /** The stored thinking level the sheet's current scope
     *  sets (NG10): the thread's own pick under This chat
     *  when it carries one, else the global pick. "" when
     *  nothing is stored at that scope: the core resolves
     *  its default level. A This chat write never touches
     *  the global pick, and an All chats write never
     *  touches a thread pick, exactly as the 0.36.4 switch
     *  scoped its writes. */
    private static String thinkingStoredLevel(State st) {
        if (st.thread != null && st.thisChat
                && st.thread.thinkingLevel != null
                && !st.thread.thinkingLevel.isEmpty()) {
            return st.thread.thinkingLevel;
        }
        return UiSettings.thinkingLevel(st.act);
    }

    /** Writes a thinking level pick at the sheet's current
     *  scope. */
    private static void writeThinking(State st, String level) {
        if (st.thread != null && st.thisChat) {
            ChatStore.setThinking(st.act, st.thread.id, level);
            st.thread.thinkingLevel = level;
            Core.nativeDiag("picker thinking set for this chat: "
                + level);
        } else {
            UiSettings.setThinkingLevel(st.act, level);
            Core.nativeDiag("picker thinking set for all chats: "
                + level);
        }
    }

    /** The chosen-custom-levels map the picker resolves
     *  with (NG10 R5): the thread-effective map under This
     *  chat (global, thread, Pal layers), the global map
     *  alone under All chats, mirroring how the stored
     *  level itself is scoped. */
    private static String thinkingCustomLevelsJson(State st) {
        return ThinkingSupport.effectiveCustomLevelsJson(st.act,
            st.thisChat ? st.thread : null);
    }

    /** Writes a custom level pick at the sheet's current
     *  scope, under the config key the resolution carried:
     *  the thread's map under This chat (with the in-memory
     *  copy updated beside the stored one, the same
     *  two-copy rule the level migration follows), the
     *  global map under All chats. */
    private static void writeCustomThinking(State st, String key,
                                            String name) {
        if (key == null || key.isEmpty()) return;
        if (st.thread != null && st.thisChat) {
            ChatStore.setCustomLevel(st.act, st.thread.id, key, name);
            st.thread.thinkingCustomLevels =
                ThinkingSupport.mergeCustomLevel(
                    st.thread.thinkingCustomLevels, key, name);
            Core.nativeDiag("picker custom thinking set for this chat: "
                + name);
        } else {
            UiSettings.setThinkingCustomLevel(st.act, key, name);
            Core.nativeDiag("picker custom thinking set for all chats: "
                + name);
        }
    }

    /** The routed base URL the picker resolves an entry
     *  against: the record's base for a plain provider; for
     *  a Harness entry, the pool door of its route or the
     *  Zen base of its wire, the same doors the request
     *  itself will post to. */
    private static String thinkingBaseUrl(State st,
                                          ModelEntry entry) {
        if (entry == null || !entry.isRemote()) return "";
        ProviderStore.Record rec =
            ProviderStore.get(st.act, entry.providerId);
        if (rec != null && !HarnessStore.isHarness(rec)) {
            return rec.baseUrl == null ? "" : rec.baseUrl;
        }
        if (rec != null) {
            String route = HarnessStore.route(st.act,
                entry.remoteModelId);
            if ("kilo".equals(route)) {
                return ProviderPresets.harnessKiloBaseUrl();
            }
            if (!route.isEmpty()) {
                return ProviderPresets.harnessPollinationsBaseUrl();
            }
            try {
                String zenJson = Core.nativeHarnessZenUrlJson(
                    thinkingWire(st, entry));
                JSONObject zen = new JSONObject(
                    zenJson == null ? "{}" : zenJson);
                return zen.optString("base", "");
            } catch (Exception ignored) {}
        }
        return "";
    }

    /** The wire token the picker resolves an entry against:
     *  the pinned Zen wire for a Harness custom; for a
     *  plain record, the record's own typed wire (NG10
     *  R3), the same word the request path reads, so the
     *  picker and the wire can never disagree on a typed
     *  door; the chat wire for an untyped record. */
    private static String thinkingWire(State st, ModelEntry entry) {
        if (entry != null && entry.isRemote()) {
            ProviderStore.Record rec =
                ProviderStore.get(st.act, entry.providerId);
            if (rec != null && HarnessStore.isHarness(rec)
                    && HarnessStore.route(st.act,
                        entry.remoteModelId).isEmpty()) {
                String pin = HarnessStore.pinToken(st.act,
                    entry.remoteModelId);
                if (pin != null && !pin.isEmpty()) return pin;
            }
            if (rec != null && !HarnessStore.isHarness(rec)) {
                return RemoteProvider.wireToken(rec);
            }
        }
        return "chat";
    }

    /**
     * Re-reads the thinking row from the stored level and
     * the current entry: the core resolves the stored pick
     * against the entry's own vocabulary, and the row shows
     * the resolved label and the core's detail lines (the
     * clamp line rides inside them when the pick had to
     * move). A NONE model shows the core's no-control line;
     * a local model shows the TOGGLE wording plus the
     * honest engine line this build has always shown.
     */
    private static void refreshThinkingRow(State st) {
        if (st.thinkingValue == null) return;
        ModelEntry current = st.currentEntry != null
            ? st.currentEntry : currentEntry(st);
        current = fetchedTwin(st, current);
        if (current == null) {
            // The threadless home form hands the sheet no
            // entry at all: the current remote entry is the
            // one the card check marks, in the fetched lists.
            String activeId = activeRemoteId(st.act);
            if (!activeId.isEmpty()) {
                for (List<ModelEntry> fetched
                        : st.remoteModels.values()) {
                    for (ModelEntry f : fetched) {
                        if (activeId.equals(f.id)) {
                            current = f;
                            break;
                        }
                    }
                    if (current != null) break;
                }
            }
        }
        JSONObject resolved = null;
        if (current != null) {
            boolean local = !current.isRemote();
            resolved = ThinkingSupport.resolve(st.act,
                thinkingBaseUrl(st, current),
                local ? current.id : current.remoteModelId,
                thinkingWire(st, current),
                thinkingStoredLevel(st), current, 0, local,
                current.providerId,
                thinkingCustomLevelsJson(st));
        }
        st.thinkingResolution = resolved;
        if (resolved == null) {
            st.thinkingValue.setText("");
            if (st.thinkingState != null) {
                st.thinkingState.setText("");
            }
            return;
        }
        st.thinkingValue.setText(resolved.optString("label", ""));
        if (st.thinkingState != null) {
            String detail = resolved.optString("detail", "");
            if (current != null && !current.isRemote()) {
                detail += "\nOn this device, thinking follows"
                    + " the model's own template.";
            }
            st.thinkingState.setText(detail);
        }
    }

    /**
     * The fact-carrying twin of a remote entry: the fetched
     * list for its provider holds the same entry with the
     * door-reported reasoning facts attached (NG10), while
     * an entry restored from the saved selection carries
     * none. The thinking row resolves against the twin when
     * the fetch has landed, so a restored selection shows
     * its real vocabulary instead of the unverified line;
     * before the fetch, or for a local entry, the entry
     * itself stands.
     */
    private static ModelEntry fetchedTwin(State st,
                                          ModelEntry e) {
        if (e == null || !e.isRemote()) return e;
        List<ModelEntry> fetched = st.remoteModels.get(
            e.providerId);
        if (fetched == null) return e;
        for (ModelEntry f : fetched) {
            if (f.id.equals(e.id)) return f;
        }
        return e;
    }

    /** The entry the thinking menu acts on: the sheet's
     *  current entry, twin-resolved for its reported facts
     *  the same way the thinking row resolves it. The
     *  search mirrors refreshThinkingRow's own: the
     *  sheet's current entry, the by-file entry, then the
     *  active remote entry in the fetched lists (the
     *  threadless home form's case, where neither of the
     *  first two names the remote current). */
    private static ModelEntry menuEntry(State st) {
        ModelEntry current = st.currentEntry != null
            ? st.currentEntry : currentEntry(st);
        if (current == null) {
            String activeId = activeRemoteId(st.act);
            if (!activeId.isEmpty()) {
                for (List<ModelEntry> fetched
                        : st.remoteModels.values()) {
                    for (ModelEntry f : fetched) {
                        if (activeId.equals(f.id)) {
                            current = f;
                            break;
                        }
                    }
                    if (current != null) break;
                }
            }
        }
        return fetchedTwin(st, current);
    }

    /** Opens the level menu for the current entry, in the
     *  app's single-choice chooser shape. When a custom
     *  config is in play the menu lists the CUSTOM levels
     *  only, the chosen one checked (the original's
     *  MainHeader semantics); otherwise the spec's offered
     *  native levels with the resolved one checked. The
     *  "Customize thinking" and "Add thinking level"
     *  entries always follow the levels (NG10 R5): they
     *  open the custom reasoning editor, so a model with
     *  no offered levels (NONE, AUTOMATIC) still reaches
     *  the editor from this menu. A level pick writes at
     *  the current scope at once; a custom pick writes the
     *  chosen name under the resolution's config key. */
    private static void showThinkingMenu(final State st) {
        final JSONObject resolved = st.thinkingResolution;
        if (resolved == null) return;
        final boolean custom = resolved.optBoolean("custom", false);
        final List<String> words = new ArrayList<>();
        final List<String> names = new ArrayList<>();
        int checked = -1;
        if (custom) {
            JSONArray customLevels =
                resolved.optJSONArray("customLevels");
            String chosenWire = resolved.optString("customLevel", "");
            if (customLevels != null) {
                for (int i = 0; i < customLevels.length(); i++) {
                    JSONObject row = customLevels.optJSONObject(i);
                    if (row == null) continue;
                    words.add(row.optString("name", ""));
                    names.add(row.optString("label", ""));
                    if (row.optString("wire", "").equals(chosenWire)) {
                        checked = words.size() - 1;
                    }
                }
            }
        } else {
            JSONArray levels = resolved.optJSONArray("levels");
            JSONArray labels = resolved.optJSONArray("levelLabels");
            String resolvedLevel = resolved.optString("level", "");
            if (levels != null && labels != null) {
                for (int i = 0; i < levels.length(); i++) {
                    words.add(levels.optString(i, ""));
                    names.add(labels.optString(i, words.get(i)));
                    if (words.get(i).equals(resolvedLevel)) {
                        checked = i;
                    }
                }
            }
        }
        final int levelCount = words.size();
        names.add("Customize thinking");
        names.add("Add thinking level");
        final String key = resolved.optString("key", "");
        String[] items = names.toArray(new String[0]);
        new AlertDialog.Builder(st.act)
            .setTitle("Thinking")
            .setSingleChoiceItems(items, checked, (d, which) -> {
                d.dismiss();
                if (which >= levelCount) {
                    openCustomEditor(st, which == levelCount + 1);
                } else if (custom) {
                    writeCustomThinking(st, key, words.get(which));
                    refreshThinkingRow(st);
                } else {
                    writeThinking(st, words.get(which));
                    refreshThinkingRow(st);
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    /** Opens the custom reasoning editor for the current
     *  entry (NG10 R5). addMode starts the editor with a
     *  fresh level row appended, the menu's Add entry.
     *  When the editor saves or deletes a config, the
     *  thinking row re-resolves so the ladder and the
     *  detail lines follow the new state. */
    private static void openCustomEditor(final State st,
                                         boolean addMode) {
        ModelEntry entry = menuEntry(st);
        if (entry == null) return;
        boolean local = !entry.isRemote();
        CustomReasoningSheet.show(st.act,
            entry.providerId,
            thinkingBaseUrl(st, entry),
            local ? entry.id : entry.remoteModelId,
            thinkingWire(st, entry),
            ThinkingSupport.liveJson(entry), local,
            entry.providerName, entry.title,
            addMode, () -> refreshThinkingRow(st));
    }

    /**
     * The current model card's Thinking row (NG10): brain
     * icon, the label and its detail lines, and the
     * resolved level label. Tapping the row opens the
     * level menu for the current model's own vocabulary;
     * the pick writes at the current scope at once. The
     * ladder control replaces the 0.36.4 switch in the
     * slot 0.36.13 put it, on the current model's card.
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
        st.thinkingValue = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        st.thinkingValue.setContentDescription("Thinking level");
        row.addView(st.thinkingValue);
        row.setOnClickListener(v -> showThinkingMenu(st));
        refreshThinkingRow(st);
        return row;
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
        int shown = 0;
        for (int i = 0; i < hits.size()
                && shown < CatalogRows.SEARCH_SECTION_LIMIT; i++) {
            final Catalog.Hit hit = hits.get(i);
            // A catalog hit that maps to a configured
            // provider whose list hides this model gets no
            // row either (KG10): the catalog section is part
            // of this picker, so hidden means absent here too.
            ProviderStore.Record hitRec =
                CatalogRows.matchProvider(st.providers, hit);
            if (hitRec != null && st.visibility != null
                    && !st.visibility.includes(hitRec.id,
                        hit.modelId)) {
                continue;
            }
            shown++;
            st.listBox.addView(CatalogRows.hitRow(act, hit,
                new View.OnClickListener() {
                    @Override public void onClick(View v) {
                        onCatalogHit(st, hit);
                    }
                }));
        }
        if (shown == 0) return;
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
        // A model the user just added shows at once: when
        // this provider's list is customized, the new model
        // joins its visible set (the original's add path
        // does the same), and this sheet's snapshot follows.
        ModelVisibility.ensureVisible(act, rec.id, modelId);
        st.visibility = ModelVisibility.load(act);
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

    /** The visibility filter (KG10), then the thinking-only
     *  filter, then the search filter. Visibility runs first
     *  and applies to every list this sheet renders (local
     *  rows, remote sections, Recent, Favourites), because
     *  every one of them funnels through here or through
     *  remoteVisible, which calls here. A hidden model gets
     *  no row even when it is the stored selection: the
     *  selection itself is never touched by hiding, and the
     *  current entry the hosts hold keeps resolving outside
     *  this list. */
    private static List<ModelEntry> applyFilters(State st,
                                                 List<ModelEntry> base) {
        List<ModelEntry> filtered = new ArrayList<>();
        for (ModelEntry e : base) {
            if (st.visibility != null
                    && !st.visibility.includes(
                        ModelVisibility.providerIdFor(e),
                        ModelVisibility.modelIdFor(e))) {
                continue;
            }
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
        card.setOrientation(LinearLayout.VERTICAL);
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

        // The card's head row: provider tile, text column, and
        // check badge, exactly the row the card has always
        // shown. The card itself is vertical so the current
        // model's card can carry the Thinking row under it.
        LinearLayout head = new LinearLayout(act);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        head.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));
        head.addView(providerTile(act, e, isCurrent));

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
        head.addView(col);

        if (isCurrent) head.addView(checkBadge(act));
        card.addView(head);

        if (isCurrent) {
            // The Thinking switch lives on the current model's
            // card (David's call, 0.36.13): a divider, then the
            // thinking row, inside the card's background. The
            // row and its switch take their own taps, so
            // flipping the switch never fires the card's pick
            // listener; the proof drive checks this on the
            // emulator.
            View divider = new View(act);
            divider.setBackgroundColor(UiTheme.COLOR_EDGE);
            LinearLayout.LayoutParams dlp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    UiTheme.dp(act, DIVIDER_H));
            dlp.topMargin = UiTheme.dp(act, UiTheme.ROW_PAD_V);
            divider.setLayoutParams(dlp);
            card.addView(divider);
            card.addView(thinkingRow(st));
        }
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
