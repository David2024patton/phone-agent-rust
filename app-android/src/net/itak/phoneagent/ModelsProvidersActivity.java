package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

/**
 * The Models & providers settings screen, reached from the
 * Settings row of the same name. Four card groups in reference
 * order: the grouped card (Manage providers, then Read text in
 * images), the Separate plan and execute models card, the Current
 * configuration card, and the Fallbacks card. Manage providers
 * opens the Providers list screen. The Current configuration
 * card reads the active provider and model from ProviderStore,
 * falling back to the on-device model when no provider is
 * active; thinking and the context window are read from
 * ProviderSettings, and the default permission from the live
 * UiSettings rung: nothing on this screen is a hard coded
 * literal. The plan and execute card is live: its switch
 * mirrors the UiSettings dual planning value, and its two rows
 * hold the planning and execution model picks as (providerId,
 * modelId) pairs in UiSettings. A tap on a row sets that pick
 * to the model chat currently runs; a long press clears it
 * back to unset. (The model picker itself is not opened from
 * here: its threadless entry rewrites the global chat
 * selection as a side effect of a remote pick, so it cannot be
 * aimed at one of these picks without changing the chat model
 * too.) The Fallbacks card is live and opens the router
 * screen. All colors and sizes come from UiTheme.
 */
public class ModelsProvidersActivity extends Activity {

    private static final int TILE_RADIUS = 12;
    private static final int HERO_TILE = 64;
    private static final int HERO_TEXT = 22;
    private static final int CONFIG_LABEL_W = 150;
    private static final int DIVIDER_H = 1;

    private TextView fallbacksSub;
    private TextView planPickSub;
    private TextView execPickSub;
    private Switch dualSwitch;
    // True while the Photos and audio switch is being set
    // from code (a revert), so its listener does not save
    // a second time. The ToolsActivity pattern.
    private boolean mediaSyncing;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("models and providers settings opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(topBar());
        root.addView(withGap(heroRow()));
        root.addView(withGap(groupedCard()));
        root.addView(withGap(photosAudioCard()));
        root.addView(withGap(planExecuteCard()));
        root.addView(withGap(currentConfigCard()));
        root.addView(withGap(fallbacksCard()));

        setContentView(scroll);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (fallbacksSub != null) {
            fallbacksSub.setText(fallbacksSubtitle());
        }
        refreshPickRows();
    }

    // Header: drawn back arrow plus the screen title.
    private LinearLayout topBar() {
        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);
        BackArrowView back = new BackArrowView(this);
        int backSize = UiTheme.dp(this, UiTheme.ICON_BTN);
        back.setLayoutParams(new LinearLayout.LayoutParams(
            backSize, backSize));
        back.setOnClickListener(v -> finish());
        top.addView(back);
        TextView title = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Models & providers");
        top.addView(title);
        return top;
    }

    // Hero row: large icon tile left, the two line text right.
    private LinearLayout heroRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout tile = new LinearLayout(this);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_TILE_BG, UiTheme.RADIUS_CARD));
        int size = UiTheme.dp(this, HERO_TILE);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            size, size);
        tlp.setMargins(0, 0, UiTheme.dp(this, UiTheme.GAP), 0);
        tile.setLayoutParams(tlp);
        tile.addView(UiTheme.iconView(this, R.drawable.ic_brain,
            UiTheme.TILE_ICON, UiTheme.COLOR_ON_ACCENT));
        row.addView(tile);
        TextView text = UiTheme.text(this, HERO_TEXT,
            UiTheme.COLOR_TEXT, true);
        text.setText("Connections, models and fallback routing");
        text.setLineSpacing(0, 1.2f);
        row.addView(text, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        return row;
    }

    // Grouped card: Manage providers over Manage models over
    // Read text in images.
    private LinearLayout groupedCard() {
        LinearLayout card = UiTheme.rowCard(this);
        card.addView(manageProvidersRow());
        card.addView(divider());
        card.addView(manageModelsRow());
        card.addView(divider());
        card.addView(readTextRow());
        return card;
    }

    // Manage models (KG10): opens the visibility editor over
    // the local list plus each enabled provider's fetched
    // list. The fetches land first (a failed fetch leaves
    // that provider's section holding its saved ids only),
    // so the sheet opens with the real lists in hand.
    private LinearLayout manageModelsRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.addView(iconTile(R.drawable.ic_brain));
        ModelVisibility.State vis = ModelVisibility.load(this);
        row.addView(textCol(vis.title, vis.subtitle));
        row.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        row.setOnClickListener(v -> {
            Core.nativeDiag("models and providers: manage models");
            openManageModels();
        });
        return row;
    }

    private void openManageModels() {
        final java.util.List<ProviderStore.Record> providers =
            new java.util.ArrayList<ProviderStore.Record>();
        for (ProviderStore.Record rec : ProviderStore.list(this)) {
            if (rec.enabled) providers.add(rec);
        }
        final java.util.List<ModelEntry> local =
            ModelCatalog.loadLibrary(this);
        final java.util.Map<String, java.util.List<ModelEntry>> remote =
            new java.util.HashMap<String, java.util.List<ModelEntry>>();
        if (providers.isEmpty()) {
            ModelVisibilitySheet.show(this, local, providers, remote,
                null, null);
            return;
        }
        final int[] pending = { providers.size() };
        for (final ProviderStore.Record rec : providers) {
            ModelCatalog.fetchRemoteModels(this, rec,
                new ModelCatalog.RemoteModelsCallback() {
                    @Override public void onModels(
                            java.util.List<ModelEntry> entries) {
                        remote.put(rec.id, entries);
                        if (--pending[0] == 0) {
                            ModelVisibilitySheet.show(
                                ModelsProvidersActivity.this, local,
                                providers, remote, null, null);
                        }
                    }
                    @Override public void onError(String reason) {
                        if (--pending[0] == 0) {
                            ModelVisibilitySheet.show(
                                ModelsProvidersActivity.this, local,
                                providers, remote, null, null);
                        }
                    }
                });
        }
    }

    private LinearLayout manageProvidersRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.addView(iconTile(R.drawable.ic_lock));
        LinearLayout col = textCol("Manage providers",
            "Add connections, sign in and choose models");
        row.addView(col);
        row.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        row.setOnClickListener(v -> {
            Core.nativeDiag("models and providers: manage providers");
            startActivity(new Intent(this, ProvidersActivity.class));
        });
        return row;
    }

    private LinearLayout readTextRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.TOP);
        row.addView(iconTile(R.drawable.ic_image));
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        title.setText("Read text in images");
        col.addView(title);
        TextView body = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        body.setText("For models that cannot see images, the text "
            + "in your pictures and screenshots is read on this "
            + "phone and sent instead. Works offline.");
        body.setLineSpacing(0, 1.3f);
        col.addView(body);
        row.addView(col);

        Switch toggle = new Switch(this);
        toggle.setContentDescription("Read text in images");
        toggle.setChecked(ProviderSettings.readTextImages(this));
        toggle.setOnCheckedChangeListener((btn, on) -> {
            ProviderSettings.setReadTextImages(this, on);
            Core.nativeDiag("models and providers: read text in "
                + "images set to " + on);
        });
        row.addView(toggle);
        return row;
    }

    // Photos and audio card: the multimodal switch. Its
    // state reflects MediaConfig, and a flip writes through
    // Core.nativeSetMultimodalEnabled, the ToolsActivity
    // pattern: a refused write is written to the diagnostics
    // and the switch is reverted; a kept write refreshes the
    // cached MediaConfig so the next read sees the new value.
    private LinearLayout photosAudioCard() {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.TOP);
        row.addView(iconTile(R.drawable.ic_image));
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        title.setText("Photos and audio");
        col.addView(title);
        TextView body = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        body.setText("Let multimodal models take photo and audio attachments in chat.");
        body.setLineSpacing(0, 1.3f);
        col.addView(body);
        row.addView(col);

        final Switch toggle = new Switch(this);
        toggle.setContentDescription("Photos and audio");
        toggle.setChecked(MediaConfig.get().enabled);
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (mediaSyncing) return;
            boolean old = !on;
            boolean ok;
            try {
                ok = Core.nativeSetMultimodalEnabled(on);
            } catch (Throwable t) {
                Core.nativeDiag("models and providers: multimodal "
                    + "switch write failed ("
                    + t.getClass().getSimpleName() + ")");
                ok = false;
            }
            if (ok) {
                MediaConfig.refresh();
                Core.nativeDiag("models and providers: multimodal "
                    + "attachments set to " + on);
            } else {
                Core.nativeDiag("models and providers: multimodal "
                    + "switch write refused, reverting to " + old);
                mediaSyncing = true;
                toggle.setChecked(old);
                mediaSyncing = false;
                Toast.makeText(this, "That change could not be saved.",
                    Toast.LENGTH_LONG).show();
            }
        });
        row.addView(toggle);
        card.addView(row);
        return card;
    }

    // Plan and execute card: header with the dual planning
    // switch, description, then the two pick rows reading the
    // live UiSettings picks.
    private LinearLayout planExecuteCard() {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout head = new LinearLayout(this);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("Separate plan and execute models");
        head.addView(title, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        dualSwitch = new Switch(this);
        dualSwitch.setContentDescription("Use for dual planning");
        dualSwitch.setChecked(UiSettings.dualPlanning(this));
        dualSwitch.setOnCheckedChangeListener((btn, on) -> {
            UiSettings.setDualPlanning(this, on);
            Core.nativeDiag("models and providers: dual planning "
                + "set to " + on);
        });
        head.addView(dualSwitch);
        card.addView(head);

        TextView desc = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        desc.setText("Configure models for dual planning. When "
            + "activated from chat, planning runs with the plan "
            + "model and execution runs with the execute model. "
            + "Tap a row to use the model chat currently runs "
            + "for that phase. Long-press a row to clear it back "
            + "to the chat model.");
        desc.setLineSpacing(0, 1.3f);
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        dlp.topMargin = UiTheme.dp(this, 4);
        desc.setLayoutParams(dlp);
        card.addView(desc);

        card.addView(dualPickRow("Planning model", true));
        card.addView(dualPickRow("Execution model", false));
        return card;
    }

    private LinearLayout dualPickRow(final String label,
                                     final boolean planning) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setContentDescription("Choose " + label);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        row.setLayoutParams(rlp);
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView titleView = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        titleView.setText(label);
        col.addView(titleView);
        TextView subView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        subView.setText(pickDisplay(planning));
        col.addView(subView);
        if (planning) {
            planPickSub = subView;
        } else {
            execPickSub = subView;
        }
        row.addView(col);
        row.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        row.setOnClickListener(v -> setPickFromChatModel(planning));
        row.setOnLongClickListener(v -> {
            storePick(planning, "", "");
            Core.nativeDiag("models and providers: "
                + (planning ? "planning" : "execution")
                + " pick cleared");
            refreshPickRows();
            return true;
        });
        return row;
    }

    /** Writes one dual planning pick pair into UiSettings. */
    private void storePick(boolean planning, String providerId,
                           String modelId) {
        if (planning) {
            UiSettings.setPlanningPick(this, providerId, modelId);
        } else {
            UiSettings.setExecutionPick(this, providerId, modelId);
        }
    }

    /**
     * A row tap: the pick becomes the model chat currently
     * runs, the global active selection resolved through
     * ModelScope (this screen holds no chat of its own). When
     * no model can be named yet, a plain toast says so and
     * nothing is stored.
     */
    private void setPickFromChatModel(boolean planning) {
        ModelEntry current = ModelScope.globalEntry(this, null);
        if (current == null) {
            Toast.makeText(this, "No model is selected for chat "
                + "yet. Pick one in chat first.",
                Toast.LENGTH_LONG).show();
            Core.nativeDiag("models and providers: dual pick not "
                + "set, no chat model resolves");
            return;
        }
        storePick(planning, ModelScope.providerIdFor(current),
            ModelScope.modelIdFor(current));
        Core.nativeDiag("models and providers: "
            + (planning ? "planning" : "execution")
            + " pick set to " + current.id);
        refreshPickRows();
    }

    /** Re-reads both pick rows and the switch from UiSettings. */
    private void refreshPickRows() {
        if (planPickSub != null) {
            planPickSub.setText(pickDisplay(true));
        }
        if (execPickSub != null) {
            execPickSub.setText(pickDisplay(false));
        }
        if (dualSwitch != null
                && dualSwitch.isChecked()
                    != UiSettings.dualPlanning(this)) {
            dualSwitch.setChecked(UiSettings.dualPlanning(this));
        }
    }

    /**
     * The value line for one pick row: the pick's display name
     * when one is stored and still resolves, the plain fallback
     * wording when it is unset, and a plain stale note when the
     * stored pick names something gone (the run then falls back
     * to the chat model, as startAgentRun does).
     */
    private String pickDisplay(boolean planning) {
        String providerId = planning
            ? UiSettings.planningProvider(this)
            : UiSettings.executionProvider(this);
        if (providerId == null || providerId.isEmpty()) {
            return "Same as the chat model";
        }
        String modelId = planning
            ? UiSettings.planningModel(this)
            : UiSettings.executionModel(this);
        ChatStore.ThreadData probe = new ChatStore.ThreadData();
        probe.providerId = providerId;
        probe.modelId = modelId == null ? "" : modelId;
        ModelEntry e = ModelScope.entryFor(this, probe, null);
        if (e == null) return "Saved pick is no longer available";
        if (e.isRemote() && e.providerName != null
                && !e.providerName.isEmpty()) {
            return e.title + " \u00B7 " + e.providerName;
        }
        return e.title;
    }

    // Current configuration: two column rows read from the live
    // configuration, plus the footnote. The Model row names the
    // active provider and its model from ProviderStore, or the
    // on-device model when no provider is active.
    private LinearLayout currentConfigCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("Current configuration");
        card.addView(title);
        card.addView(configRow("Model", currentModelLine()));
        card.addView(configRow("Thinking",
            ProviderSettings.thinking(this)));
        card.addView(configRow("Context window \u00B7 Code",
            ProviderSettings.contextCode(this)));
        int rung = UiSettings.rung(this);
        String permission = rung >= 0
            && rung < UiSettings.RUNG_NAMES.length
            ? UiSettings.RUNG_NAMES[rung] : "";
        card.addView(configRow("Default permission", permission));
        TextView foot = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        foot.setText("Model and thinking change from the chat header.");
        LinearLayout.LayoutParams flp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        flp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        foot.setLayoutParams(flp);
        card.addView(foot);
        return card;
    }

    // The live Model line for the Current configuration card:
    // active provider name and active model when a provider is
    // active, otherwise the on-device wording and local model.
    private String currentModelLine() {
        String activeId = ProviderStore.activeId(this);
        if (activeId != null && !activeId.isEmpty()) {
            ProviderStore.Record rec = ProviderStore.get(this, activeId);
            if (rec != null) {
                String model = ProviderStore.activeModel(this);
                if (model == null || model.isEmpty()) {
                    model = rec.defaultModel;
                }
                if (model == null || model.isEmpty()) {
                    model = "model picked later";
                }
                return rec.name + " \u00B7 " + model;
            }
        }
        return "On this phone \u00B7 " + localModelName();
    }

    // The local model name from the catalog: the current entry,
    // else the first downloaded one, else a plain no model line.
    private String localModelName() {
        java.util.List<ModelEntry> models = ModelCatalog.loadLibrary(this);
        ModelEntry current = ModelCatalog.currentEntry(this, models);
        if (current != null) return current.title;
        for (ModelEntry e : models) {
            if (ModelCatalog.isDownloaded(this, e)) return e.title;
        }
        return "No model downloaded";
    }

    private LinearLayout configRow(String label, String value) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.TOP);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        row.setLayoutParams(rlp);
        TextView labelView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        labelView.setText(label);
        labelView.setLayoutParams(new LinearLayout.LayoutParams(
            UiTheme.dp(this, CONFIG_LABEL_W),
            LinearLayout.LayoutParams.WRAP_CONTENT));
        row.addView(labelView);
        TextView valueView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        valueView.setText(value);
        row.addView(valueView, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        return row;
    }

    // Fallbacks: its own tappable card. The subtitle is live: it
    // reads the router switch and the free shelf from
    // RouterSettings and the core presets, and tapping the card
    // opens the router screen.
    private LinearLayout fallbacksCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("Fallbacks");
        card.addView(title);
        fallbacksSub = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        fallbacksSub.setText(fallbacksSubtitle());
        fallbacksSub.setLineSpacing(0, 1.3f);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        slp.topMargin = UiTheme.dp(this, 4);
        fallbacksSub.setLayoutParams(slp);
        card.addView(fallbacksSub);
        card.setOnClickListener(v -> {
            Core.nativeDiag("models and providers: fallbacks opened");
            startActivity(new Intent(this, RouterActivity.class));
        });
        return card;
    }

    // The live Fallbacks subtitle: router off wording, or the
    // first shelf door and the door count when the router is on.
    private String fallbacksSubtitle() {
        if (!RouterSettings.routerEnabled(this)) {
            return "Off \u00B7 Turn on to hand free models to the "
                + "next door when one hits its limit";
        }
        java.util.List<ProviderStore.Record> shelf = freeShelfRecords();
        if (shelf.isEmpty()) {
            return "On \u00B7 No free doors added yet";
        }
        java.util.List<ProviderStore.Record> ordered =
            RouterSettings.shelfOrder(this, shelf);
        String first = ordered.isEmpty() ? "" : ordered.get(0).name;
        return "On \u00B7 " + first + " first \u00B7 " + shelf.size()
            + (shelf.size() == 1 ? " door" : " doors")
            + " on the shelf";
    }

    // The configured records whose preset is a free shelf door,
    // per the freeShelf flag in the core presets JSON.
    private java.util.List<ProviderStore.Record> freeShelfRecords() {
        java.util.Set<String> freeIds = new java.util.HashSet<String>();
        try {
            org.json.JSONObject root = new org.json.JSONObject(
                Core.nativeProviderPresetsJson());
            org.json.JSONArray rows = root.optJSONArray("presets");
            if (rows != null) {
                for (int i = 0; i < rows.length(); i++) {
                    org.json.JSONObject row = rows.optJSONObject(i);
                    if (row != null && row.optBoolean("freeShelf", false)) {
                        freeIds.add(row.optString("id", ""));
                    }
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("models and providers: free shelf read "
                + "failed (" + e.getClass().getSimpleName() + ")");
        }
        java.util.List<ProviderStore.Record> out =
            new java.util.ArrayList<ProviderStore.Record>();
        for (ProviderStore.Record rec : ProviderStore.list(this)) {
            if (freeIds.contains(rec.presetId)) out.add(rec);
        }
        return out;
    }

    private LinearLayout iconTile(int iconRes) {
        LinearLayout tile = new LinearLayout(this);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_TILE_BG, TILE_RADIUS));
        int tileSize = UiTheme.dp(this, UiTheme.ICON_TILE);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            tileSize, tileSize);
        tlp.setMargins(0, 0, UiTheme.dp(this, UiTheme.GAP), 0);
        tile.setLayoutParams(tlp);
        tile.addView(UiTheme.iconView(this, iconRes,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_ON_ACCENT));
        return tile;
    }

    private LinearLayout textCol(String title, String sub) {
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView titleView = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        titleView.setText(title);
        col.addView(titleView);
        TextView subView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        subView.setText(sub);
        col.addView(subView);
        return col;
    }

    private View divider() {
        View d = new View(this);
        d.setBackgroundColor(UiTheme.COLOR_EDGE);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(this, DIVIDER_H));
        lp.setMargins(0, UiTheme.dp(this, UiTheme.GAP),
            0, UiTheme.dp(this, UiTheme.GAP));
        d.setLayoutParams(lp);
        return d;
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
        v.setLayoutParams(lp);
        return v;
    }
}
