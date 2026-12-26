package net.itak.phoneagent;

import android.app.Activity;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.ArrayList;
import java.util.List;

/**
 * The Hugging Face hub search panel (NG12, 0.36.28): the
 * Hugging Face source on the Local models Explore tab.
 *
 * A one-for-one port of the original's HubSearchPanel. The
 * panel holds the sort state (Popular by default), the
 * Fits my phone filter (on by default), and the page limit
 * (the named page size, Load more adds one page). Typing
 * debounces by the named debounce before a search fires,
 * and any change of format, term, sort, or limit re-runs
 * the search. The request URL, the response parsing, the
 * fit estimate, and the error wording all live in the Rust
 * core (pa-model-store, through Core.nativeHub*); this
 * class only runs the HTTP call on its own thread and
 * renders the rows the core hands back.
 *
 * Selection never downloads from the card: View files
 * hands the repository URL and format to the host, which
 * lists the repository files and routes a picked file
 * through the standard link download flow.
 */
public final class HubSearchPanel {

    /** What View files means to the host screen. */
    public interface Callback {
        void onViewFiles(String repoUrl, String formatWire);
    }

    /** The panel state the host keeps across rebuilds. */
    public static final class State {
        public String query = "";
        public int sort = 0;
        public boolean onlyFit = true;
        public int limit = -1;
    }

    private static final String[] SORT_LABELS = {
        "Popular", "Trending", "Newest", "Most liked"};
    private static final String[] SORT_WIRES = {
        "popular", "trending", "newest", "liked"};

    private final Activity act;
    private final State state;
    private final String formatWire;
    private final Callback callback;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private final LinearLayout root;
    private final LinearLayout resultsBox;
    private final TextView statusLine;
    private final List<JSONObject> rows = new ArrayList<>();
    private int generation = 0;
    private boolean searched = false;
    private String errorText = "";

    // Hub settings, read once from the core config JSON.
    private static JSONObject configCache;

    private static JSONObject config(Activity act) {
        if (configCache != null) return configCache;
        try {
            String json = Core.nativeHubConfigJson();
            configCache = new JSONObject(json == null ? "{}" : json);
        } catch (Exception e) {
            Core.nativeDiag("hub panel: config read failed: " + e);
            configCache = new JSONObject();
        }
        return configCache;
    }

    /** Whether the hub source is switched on at all. */
    public static boolean enabled(Activity act) {
        return config(act).optBoolean("enabled", true);
    }

    private int pageSize() {
        return config(act).optInt("pageSize", 25);
    }

    public HubSearchPanel(Activity act, State state, String formatWire,
                          Callback callback) {
        this.act = act;
        this.state = state;
        this.formatWire = formatWire;
        this.callback = callback;
        if (state.limit < 0) state.limit = pageSize();

        root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);

        if ("safetensors".equals(formatWire)) {
            TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            note.setText("Not every architecture can be converted on "
                + "the phone. If conversion fails, pick a GGUF instead.");
            note.setPadding(0, UiTheme.dp(act, 10), 0, 0);
            root.addView(note);
        }

        EditText search = new EditText(act);
        search.setHint("gguf".equals(formatWire)
            ? "Search GGUF models on Hugging Face"
            : "Search safetensors models on Hugging Face");
        search.setSingleLine(true);
        search.setText(state.query);
        LinearLayout.LayoutParams searchLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        searchLp.setMargins(0, UiTheme.dp(act, 12), 0, 0);
        search.setLayoutParams(searchLp);
        search.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void afterTextChanged(Editable s) {
                state.query = s == null ? "" : s.toString();
                scheduleSearch();
            }
        });
        root.addView(search);

        LinearLayout sorts = new LinearLayout(act);
        sorts.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams sortsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        sortsLp.setMargins(0, UiTheme.dp(act, 8), 0, 0);
        sorts.setLayoutParams(sortsLp);
        for (int i = 0; i < SORT_LABELS.length; i++) {
            final int idx = i;
            TextView chip = UiTheme.segButton(act, SORT_LABELS[i],
                i == state.sort);
            LinearLayout.LayoutParams chipLp = new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            chip.setLayoutParams(chipLp);
            chip.setOnClickListener(v -> {
                if (state.sort == idx) return;
                state.sort = idx;
                state.limit = pageSize();
                refreshChipsAndSearch();
            });
            sorts.addView(chip);
        }
        root.addView(sorts);
        sortRow = sorts;

        TextView fitChip = UiTheme.segButton(act, "Fits my phone",
            state.onlyFit);
        LinearLayout.LayoutParams fitLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        fitLp.setMargins(0, UiTheme.dp(act, 8), 0, 0);
        fitChip.setLayoutParams(fitLp);
        fitChip.setOnClickListener(v -> {
            state.onlyFit = !state.onlyFit;
            fitChip.setTextColor(state.onlyFit
                ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_MUTED);
            fitChip.setBackground(state.onlyFit
                ? UiTheme.pill(act, UiTheme.COLOR_SELECT_SLATE) : null);
            render();
        });
        root.addView(fitChip);
        this.fitChip = fitChip;

        statusLine = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        statusLine.setPadding(0, UiTheme.dp(act, 10), 0, 0);
        root.addView(statusLine);

        resultsBox = new LinearLayout(act);
        resultsBox.setOrientation(LinearLayout.VERTICAL);
        root.addView(resultsBox);

        runSearch();
    }

    private LinearLayout sortRow;
    private TextView fitChip;

    public View view() {
        return root;
    }

    /** Rebuild the sort chips in place and search again. */
    private void refreshChipsAndSearch() {
        for (int i = 0; i < sortRow.getChildCount(); i++) {
            View child = sortRow.getChildAt(i);
            if (child instanceof TextView) {
                TextView chip = (TextView) child;
                boolean selected = i == state.sort;
                chip.setTextColor(selected
                    ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_MUTED);
                chip.setBackground(selected
                    ? UiTheme.pill(act, UiTheme.COLOR_SELECT_SLATE) : null);
            }
        }
        runSearch();
    }

    private void scheduleSearch() {
        final int gen = ++generation;
        long debounce = config(act).optLong("debounceMs", 450);
        ui.postDelayed(() -> {
            if (gen == generation) runSearch();
        }, debounce);
    }

    private void runSearch() {
        final int gen = ++generation;
        final String query = state.query;
        final String sortWire = SORT_WIRES[state.sort];
        final int limit = state.limit;
        statusLine.setText("Searching Hugging Face...");
        Core.nativeDiag("hub panel: search format=" + formatWire
            + " sort=" + sortWire + " limit=" + limit);
        new Thread(() -> {
            String failure = "";
            List<JSONObject> found = new ArrayList<>();
            try {
                String urlText = Core.nativeHubSearchUrl(query,
                    formatWire, sortWire, limit);
                if (urlText == null || urlText.isEmpty()) {
                    failure = "the search could not be built";
                } else {
                    JSONObject cfg = config(act);
                    HttpURLConnection conn = (HttpURLConnection)
                        new URL(urlText).openConnection();
                    conn.setConnectTimeout(
                        cfg.optInt("connectTimeoutMs", 15000));
                    conn.setReadTimeout(cfg.optInt("readTimeoutMs", 20000));
                    conn.setRequestProperty("Accept", "application/json");
                    int status = conn.getResponseCode();
                    if (status < 200 || status >= 300) {
                        failure = Core.nativeHubErrorForStatus(status);
                    } else {
                        long cap = cfg.optLong("responseMaxBytes",
                            2L * 1024 * 1024);
                        byte[] body = readCapped(conn.getInputStream(),
                            cap + 1);
                        if (body.length > cap) {
                            failure = "Hugging Face sent more data "
                                + "than expected.";
                        } else {
                            String text = new String(body, "UTF-8");
                            String abi = Build.SUPPORTED_ABIS != null
                                && Build.SUPPORTED_ABIS.length > 0
                                ? Build.SUPPORTED_ABIS[0] : "";
                            String parsed = Core.nativeHubParse(text,
                                formatWire,
                                ModelCatalog.totalRamBytes(act), abi);
                            JSONObject obj = new JSONObject(parsed);
                            if (!obj.optBoolean("ok", false)) {
                                failure = obj.optString("error",
                                    "the reply could not be read");
                            } else {
                                JSONArray arr = obj.optJSONArray("models");
                                if (arr != null) {
                                    for (int i = 0; i < arr.length(); i++) {
                                        found.add(arr.getJSONObject(i));
                                    }
                                }
                            }
                        }
                    }
                }
            } catch (Exception e) {
                failure = e.getMessage() == null
                    ? e.getClass().getSimpleName() : e.getMessage();
                Core.nativeDiag("hub panel: search failed: " + e);
            }
            final String failText = failure;
            final List<JSONObject> resultRows = found;
            ui.post(() -> {
                if (gen != generation) return;
                searched = true;
                errorText = failText;
                rows.clear();
                rows.addAll(resultRows);
                render();
            });
        }).start();
    }

    private static byte[] readCapped(InputStream in, long cap)
            throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        long total = 0;
        int n;
        while ((n = in.read(buf)) >= 0) {
            total += n;
            if (total > cap) {
                out.write(buf, 0, (int) Math.min(n, cap));
                break;
            }
            out.write(buf, 0, n);
        }
        in.close();
        return out.toByteArray();
    }

    private void render() {
        resultsBox.removeAllViews();
        if (!errorText.isEmpty()) {
            statusLine.setText("Could not reach Hugging Face. " + errorText);
            return;
        }
        List<JSONObject> shown = new ArrayList<>();
        for (JSONObject row : rows) {
            if (state.onlyFit && !row.optBoolean("fits", false)) continue;
            shown.add(row);
        }
        if (!searched) {
            statusLine.setText("Searching Hugging Face...");
            return;
        }
        if (shown.isEmpty()) {
            statusLine.setText("No models found. Try another search "
                + "or turn off Fits my phone.");
            return;
        }
        statusLine.setText("");
        for (JSONObject row : shown) {
            resultsBox.addView(resultCard(row));
        }
        if (rows.size() >= state.limit) {
            Button more = UiTheme.secondaryButton(act, "Load more");
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            lp.setMargins(0, UiTheme.dp(act, 12), 0, 0);
            more.setLayoutParams(lp);
            more.setOnClickListener(v -> {
                state.limit += pageSize();
                runSearch();
            });
            resultsBox.addView(more);
        }
    }

    private View resultCard(JSONObject row) {
        LinearLayout card = UiTheme.rowCard(act);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(act, 12), 0, 0);
        card.setLayoutParams(lp);

        TextView name = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        name.setText(row.optString("name", ""));
        card.addView(name);

        TextView by = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        by.setText("by " + row.optString("author", ""));
        card.addView(by);

        StringBuilder facts = new StringBuilder();
        facts.append(row.optString("downloadsText", "0")).append(" downloads");
        facts.append(" \u00B7 ");
        facts.append(row.optString("likesText", "0")).append(" likes");
        if (!row.isNull("parametersText")) {
            facts.append(" \u00B7 ");
            facts.append(row.optString("parametersText", ""))
                .append(" parameters");
        }
        if (!row.isNull("downloadSizeText")) {
            facts.append(" \u00B7 ");
            facts.append("About ")
                .append(row.optString("downloadSizeText", ""))
                .append(" to download");
        }
        TextView factsLine = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        factsLine.setText(facts.toString());
        factsLine.setPadding(0, UiTheme.dp(act, 4), 0, 0);
        card.addView(factsLine);

        if (row.optBoolean("hasEstimate", false)) {
            TextView badge = UiTheme.text(act, UiTheme.TEXT_CHIP,
                UiTheme.COLOR_TEXT, true);
            badge.setText(row.optBoolean("fits", false)
                ? "Should fit" : "Likely too large");
            badge.setPadding(0, UiTheme.dp(act, 4), 0, 0);
            card.addView(badge);
        }

        Button viewFiles = UiTheme.secondaryButton(act, "View files");
        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        btnLp.setMargins(0, UiTheme.dp(act, 8), 0, 0);
        viewFiles.setLayoutParams(btnLp);
        final String url = row.optString("url", "");
        viewFiles.setOnClickListener(v -> callback.onViewFiles(url,
            formatWire));
        card.addView(viewFiles);
        return card;
    }
}
