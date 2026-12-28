package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * The Fallbacks screen, reached from the Fallbacks card on the
 * Models & providers screen. Three cards: the Free model router
 * switch with its plain words explanation, the Free shelf order
 * card listing every configured free shelf door in shelf order
 * with a per door switch and Up and Down buttons, and the Switch
 * rules card reading its values live from the core router
 * config. Which records count as free shelf doors comes from
 * the freeShelf flag on the core provider presets; the router
 * state itself lives in RouterSettings. Nothing on this screen
 * is a hard coded value. All colors and sizes come from
 * UiTheme.
 */
public class RouterActivity extends Activity {

    private static final int CONFIG_LABEL_W = 150;

    private LinearLayout shelfCard;
    private LinearLayout chainCard;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("router settings opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(topBar());
        root.addView(withGap(routerCard()));
        shelfCard = UiTheme.rowCard(this);
        root.addView(withGap(shelfCard));
        rebuildShelfCard();
        chainCard = UiTheme.rowCard(this);
        root.addView(withGap(chainCard));
        rebuildChainCard();
        root.addView(withGap(rulesCard()));

        setContentView(scroll);
    }

    @Override
    protected void onResume() {
        super.onResume();
        rebuildShelfCard();
        rebuildChainCard();
    }

    // ----------------------------------------------------------
    // Card: the user's own fallback chain (KG11). The chain
    // lives in the core settings and is read and written
    // through the chain JSON seam; this card only renders it
    // and sends edits back. The core validates every save:
    // a refused save leaves the stored chain untouched and
    // this card rebuilds from the stored values.
    // ----------------------------------------------------------

    /** The parsed chain JSON, or null when it cannot be read. */
    private JSONObject chainJson() {
        try {
            String json = Core.nativeRouterChainJson();
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Exception e) {
            Core.nativeDiag("router: fallback chain read failed ("
                + e.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /** The chain targets as (providerId, modelId) pairs. */
    private static List<String[]> chainTargets(JSONObject chain) {
        List<String[]> out = new ArrayList<String[]>();
        if (chain == null) return out;
        JSONArray rows = chain.optJSONArray("targets");
        if (rows == null) return out;
        for (int i = 0; i < rows.length(); i++) {
            JSONObject row = rows.optJSONObject(i);
            if (row == null) continue;
            out.add(new String[]{
                row.optString("providerId", ""),
                row.optString("modelId", "")});
        }
        return out;
    }

    /** Save a full chain state through the core seam. */
    private void saveChain(boolean enabled, List<String[]> targets,
                           JSONObject current) {
        try {
            JSONObject write = new JSONObject();
            write.put("enabled", enabled);
            JSONArray rows = new JSONArray();
            for (String[] t : targets) {
                JSONObject row = new JSONObject();
                row.put("providerId", t[0]);
                row.put("modelId", t[1]);
                rows.put(row);
            }
            write.put("targets", rows);
            write.put("sameProviderOnly",
                current != null
                    && current.optBoolean("sameProviderOnly", false));
            if (current != null && current.has("retries")) {
                write.put("retries", current.optLong("retries"));
            }
            boolean saved =
                Core.nativeSetRouterFallbackChain(write.toString());
            Core.nativeDiag("router: fallback chain save "
                + (saved ? "accepted" : "refused"));
        } catch (Exception e) {
            Core.nativeDiag("router: fallback chain save failed ("
                + e.getClass().getSimpleName() + ")");
        }
        rebuildChainCard();
    }

    private void rebuildChainCard() {
        if (chainCard == null) return;
        chainCard.removeAllViews();
        final JSONObject chain = chainJson();
        LinearLayout head = new LinearLayout(this);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText(chain != null
            ? chain.optString("title", "Your fallback chain")
            : "Your fallback chain");
        head.addView(title, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        final List<String[]> targets = chainTargets(chain);
        Switch toggle = new Switch(this);
        toggle.setContentDescription("Your fallback chain");
        toggle.setChecked(chain != null
            && chain.optBoolean("enabled", false));
        toggle.setOnCheckedChangeListener((btn, on) -> {
            Core.nativeDiag("router: fallback chain set to " + on);
            saveChain(on, targets, chain);
        });
        head.addView(toggle);
        chainCard.addView(head);

        TextView body = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        body.setText(chain != null
            ? chain.optString("explanation", "")
            : "The fallback chain could not be read right now.");
        body.setLineSpacing(0, 1.3f);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.topMargin = UiTheme.dp(this, 4);
        body.setLayoutParams(blp);
        chainCard.addView(body);

        if (chain == null) return;
        for (int i = 0; i < targets.size(); i++) {
            chainCard.addView(chainRow(chain, targets, i));
        }
        long maxTargets = chain.optLong("maxTargets", 0);
        if (targets.size() < maxTargets) {
            chainCard.addView(addChainRow(chain, targets));
        }
    }

    // One chain target: provider name and model, Up and Down
    // move buttons, and a Remove button.
    private LinearLayout chainRow(final JSONObject chain,
                                  final List<String[]> targets,
                                  final int idx) {
        final String[] target = targets.get(idx);
        ProviderStore.Record rec = ProviderStore.get(this, target[0]);
        String providerName = rec != null && rec.name != null
            ? rec.name : target[0];
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        row.setLayoutParams(rlp);
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        name.setText((idx + 1) + ". " + providerName);
        col.addView(name);
        TextView model = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        model.setText(target[1]);
        col.addView(model);
        if (rec == null) {
            TextView gone = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            gone.setText("This provider is no longer saved; "
                + "the router skips it.");
            col.addView(gone);
        }
        row.addView(col);

        Button up = UiTheme.secondaryButton(this, "Up");
        up.setContentDescription("Move " + providerName + " up in your chain");
        up.setOnClickListener(v -> moveChainTarget(chain, targets, idx, -1));
        row.addView(up);
        Button down = UiTheme.secondaryButton(this, "Down");
        down.setContentDescription("Move " + providerName + " down in your chain");
        down.setOnClickListener(v -> moveChainTarget(chain, targets, idx, 1));
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        dlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        down.setLayoutParams(dlp);
        row.addView(down);
        Button remove = UiTheme.secondaryButton(this, "Remove");
        remove.setContentDescription("Remove " + providerName
            + " from your chain");
        remove.setOnClickListener(v -> {
            List<String[]> next = new ArrayList<String[]>(targets);
            next.remove(idx);
            saveChain(chain.optBoolean("enabled", false), next, chain);
        });
        LinearLayout.LayoutParams xlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        xlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        remove.setLayoutParams(xlp);
        row.addView(remove);
        return row;
    }

    private void moveChainTarget(JSONObject chain,
                                 List<String[]> targets,
                                 int idx, int delta) {
        int target = idx + delta;
        if (idx < 0 || target < 0 || target >= targets.size()) return;
        List<String[]> next = new ArrayList<String[]>(targets);
        String[] moved = next.remove(idx);
        next.add(target, moved);
        saveChain(chain.optBoolean("enabled", false), next, chain);
    }

    // The add row: appends the first saved provider door
    // (with its serving model) that is not already in the
    // chain. Doors with no model picked yet are skipped.
    private LinearLayout addChainRow(final JSONObject chain,
                                     final List<String[]> targets) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        row.setLayoutParams(rlp);
        TextView label = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_BADGE_TEXT, false);
        label.setText("Add a door to your chain");
        row.addView(label, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        row.setOnClickListener(v -> {
            for (ProviderStore.Record rec : ProviderStore.list(this)) {
                if (rec.id == null || rec.id.isEmpty()) continue;
                String model = chainModelFor(rec);
                if (model.isEmpty()) continue;
                boolean present = false;
                for (String[] t : targets) {
                    if (rec.id.equals(t[0]) && model.equals(t[1])) {
                        present = true;
                        break;
                    }
                }
                if (present) continue;
                List<String[]> next = new ArrayList<String[]>(targets);
                next.add(new String[]{rec.id, model});
                saveChain(chain.optBoolean("enabled", false),
                    next, chain);
                return;
            }
            Core.nativeDiag("router: no door left to add to the chain");
        });
        return row;
    }

    /** The model a record would serve in a chain: the active
     *  model when this record is the active provider, else
     *  its default model, or "" when it has neither. */
    private String chainModelFor(ProviderStore.Record rec) {
        String model = rec.defaultModel;
        String activeId = ProviderStore.activeId(this);
        if (rec.id != null && rec.id.equals(activeId)) {
            String active = ProviderStore.activeModel(this);
            if (active != null && !active.isEmpty()) model = active;
        }
        return model == null ? "" : model;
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
        title.setText("Fallbacks");
        top.addView(title);
        return top;
    }

    // Card 1: the router switch and what it does, in plain words.
    private LinearLayout routerCard() {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout head = new LinearLayout(this);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("Free model router");
        head.addView(title, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        Switch toggle = new Switch(this);
        toggle.setContentDescription("Free model router");
        toggle.setChecked(RouterSettings.routerEnabled(this));
        toggle.setOnCheckedChangeListener((btn, on) -> {
            RouterSettings.setRouterEnabled(this, on);
            Core.nativeDiag("router: free model router set to " + on);
        });
        head.addView(toggle);
        card.addView(head);

        TextView body = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        body.setText("When a free door reaches its limit or stops "
            + "answering, your chat moves to the next free door on "
            + "the shelf by itself, in the order below. Every move "
            + "is written down in the diagnostics. If you picked a "
            + "model yourself in the model picker, the router never "
            + "moves you away from it without asking first.");
        body.setLineSpacing(0, 1.3f);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.topMargin = UiTheme.dp(this, 4);
        body.setLayoutParams(blp);
        card.addView(body);
        return card;
    }

    // Card 2: the free shelf doors in shelf order. Rebuilt after
    // every move and again on resume, so doors added in Providers
    // show up when the user comes back.
    private void rebuildShelfCard() {
        if (shelfCard == null) return;
        shelfCard.removeAllViews();
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("Free shelf order");
        shelfCard.addView(title);

        List<ProviderStore.Record> ordered = RouterSettings.shelfOrder(
            this, freeShelfRecords());
        if (ordered.isEmpty()) {
            TextView empty = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            empty.setText("No free doors added yet.");
            empty.setLineSpacing(0, 1.3f);
            LinearLayout.LayoutParams elp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            elp.topMargin = UiTheme.dp(this, UiTheme.GAP);
            empty.setLayoutParams(elp);
            shelfCard.addView(empty);
            shelfCard.addView(addDoorRow());
            return;
        }
        for (final ProviderStore.Record rec : ordered) {
            shelfCard.addView(doorRow(rec));
        }
    }

    private LinearLayout addDoorRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        row.setLayoutParams(rlp);
        TextView label = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_BADGE_TEXT, false);
        label.setText("Add one in Providers");
        row.addView(label, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        row.setOnClickListener(v -> {
            Core.nativeDiag("router: add a free door in providers");
            startActivity(new Intent(this, ProvidersActivity.class));
        });
        return row;
    }

    // One shelf door: name and serving model, Up and Down move
    // buttons, and the per door switch. A record turned off in
    // Providers keeps its place but its switch is disabled and a
    // muted note says why.
    private LinearLayout doorRow(final ProviderStore.Record rec) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        row.setLayoutParams(rlp);

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        name.setText(rec.name);
        col.addView(name);
        TextView model = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        model.setText(servingModelLine(rec));
        col.addView(model);
        if (!rec.enabled) {
            TextView off = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            off.setText("Turned off in Providers");
            col.addView(off);
        }
        row.addView(col);

        Button up = UiTheme.secondaryButton(this, "Up");
        up.setContentDescription("Move " + rec.name + " up");
        up.setOnClickListener(v -> moveDoor(rec, -1));
        row.addView(up);
        Button down = UiTheme.secondaryButton(this, "Down");
        down.setContentDescription("Move " + rec.name + " down");
        down.setOnClickListener(v -> moveDoor(rec, 1));
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        dlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        down.setLayoutParams(dlp);
        row.addView(down);

        Switch toggle = new Switch(this);
        toggle.setContentDescription("Use " + rec.name
            + " on the free shelf");
        toggle.setChecked(RouterSettings.doorEnabled(this, rec.id));
        toggle.setEnabled(rec.enabled);
        toggle.setOnCheckedChangeListener((btn, on) -> {
            RouterSettings.setDoorEnabled(this, rec.id, on);
            Core.nativeDiag("router: door " + rec.name
                + " on the free shelf set to " + on);
        });
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        tlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        toggle.setLayoutParams(tlp);
        row.addView(toggle);
        return row;
    }

    // The model a door answers with: the active model when this
    // record is the active provider, else its default model.
    private String servingModelLine(ProviderStore.Record rec) {
        String model = rec.defaultModel;
        String activeId = ProviderStore.activeId(this);
        if (rec.id != null && rec.id.equals(activeId)) {
            String active = ProviderStore.activeModel(this);
            if (active != null && !active.isEmpty()) model = active;
        }
        if (model == null || model.isEmpty()) {
            model = "No model picked yet";
        }
        return model;
    }

    // Move a door one step in the shelf order, persist the new
    // order, and rebuild the card so the rows match.
    private void moveDoor(ProviderStore.Record rec, int delta) {
        List<ProviderStore.Record> ordered = RouterSettings.shelfOrder(
            this, freeShelfRecords());
        int idx = -1;
        for (int i = 0; i < ordered.size(); i++) {
            if (rec.id != null && rec.id.equals(ordered.get(i).id)) {
                idx = i;
                break;
            }
        }
        int target = idx + delta;
        if (idx < 0 || target < 0 || target >= ordered.size()) return;
        List<String> ids = new ArrayList<String>();
        for (ProviderStore.Record r : ordered) ids.add(r.id);
        String moved = ids.remove(idx);
        ids.add(target, moved);
        RouterSettings.setShelfOrder(this, ids);
        Core.nativeDiag("router: moved " + rec.name
            + (delta < 0 ? " up" : " down") + " on the free shelf");
        rebuildShelfCard();
    }

    // Card 3: the switch rules, read live from the core router
    // config and shown as themselves.
    private LinearLayout rulesCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("Switch rules");
        card.addView(title);
        JSONObject config = null;
        try {
            config = new JSONObject(Core.nativeRouterConfigJson());
        } catch (Exception e) {
            Core.nativeDiag("router: switch rules read failed ("
                + e.getClass().getSimpleName() + ")");
        }
        if (config == null) {
            TextView line = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            line.setText("Switch rules could not be read right now.");
            LinearLayout.LayoutParams llp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            llp.topMargin = UiTheme.dp(this, UiTheme.GAP);
            line.setLayoutParams(llp);
            card.addView(line);
            return card;
        }
        card.addView(configRow("First token notice after",
            formatSeconds(config.optLong("firstTokenNoticeMs", 0))));
        card.addView(configRow("Slow door rest",
            formatSeconds(config.optLong("slowBackoffMs", 0))));
        long retries = config.optLong("rateLimitRetries", 0);
        long delay = config.optLong("rateLimitRetryDelayMs", 0);
        card.addView(configRow("Rate limit retries",
            retries + ", waiting " + formatSeconds(delay) + " between"));
        card.addView(configRow("Most switches in one turn",
            String.valueOf(config.optLong("maxSwitchesPerTurn", 0))));
        return card;
    }

    private static String formatSeconds(long ms) {
        if (ms % 1000 == 0) return (ms / 1000) + " s";
        return String.format(Locale.US, "%.1f s", ms / 1000.0);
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

    // The configured records whose preset is a free shelf door,
    // per the freeShelf flag in the core presets JSON.
    private List<ProviderStore.Record> freeShelfRecords() {
        Set<String> freeIds = new HashSet<String>();
        try {
            JSONObject root = new JSONObject(
                Core.nativeProviderPresetsJson());
            JSONArray rows = root.optJSONArray("presets");
            if (rows != null) {
                for (int i = 0; i < rows.length(); i++) {
                    JSONObject row = rows.optJSONObject(i);
                    if (row != null && row.optBoolean("freeShelf", false)) {
                        freeIds.add(row.optString("id", ""));
                    }
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("router: free shelf read failed ("
                + e.getClass().getSimpleName() + ")");
        }
        List<ProviderStore.Record> out =
            new ArrayList<ProviderStore.Record>();
        for (ProviderStore.Record rec : ProviderStore.list(this)) {
            if (freeIds.contains(rec.presetId)) out.add(rec);
        }
        return out;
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
