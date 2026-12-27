package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.View;
import android.view.ViewGroup;
import android.widget.BaseAdapter;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * The marketplace surface (parity KG34): browse and
 * search the listings from the configured catalog
 * door, open a listing to see its name, source, and
 * what it contains, install it into the one skill
 * store, and remove it back out through the same
 * store. The catalog door is the marketplace_catalog_url
 * setting; no live catalog is baked in. Fetches run on
 * a worker thread with the named timeout; every
 * failure states its reason in plain words here and
 * pulses marketplace_failed.
 */
public class MarketplaceActivity extends Activity {

    public static final String TITLE = "Marketplace";

    private ListView listView;
    private EditText searchField;
    private TextView statusLine;
    private final List<JSONObject> entries = new ArrayList<>();
    private final List<JSONObject> shown = new ArrayList<>();
    private String catalogUrl = "";
    private int fetchTimeoutMs = 20000;

    static void pulse(String event) {
        try { Core.nativePulse(event); } catch (Throwable ignored) {}
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        pulse("marketplace_opened");
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(32, 32, 32, 32);

        TextView title = new TextView(this);
        title.setText(TITLE);
        title.setTextSize(22);
        root.addView(title);

        statusLine = new TextView(this);
        statusLine.setText("Loading the catalog...");
        root.addView(statusLine);

        searchField = new EditText(this);
        searchField.setHint("Search skills and plugins");
        searchField.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { applySearch(); }
            @Override public void afterTextChanged(Editable s) {}
        });
        root.addView(searchField);

        listView = new ListView(this);
        listView.setAdapter(new EntryAdapter());
        listView.setOnItemClickListener((parent, view, pos, id) -> {
            if (pos >= 0 && pos < shown.size()) showDetail(shown.get(pos));
        });
        root.addView(listView, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        setContentView(root);
        loadConfigAndCatalog();
    }

    private void loadConfigAndCatalog() {
        new Thread(() -> {
            String configured = "";
            try {
                JSONObject cfg = new JSONObject(Core.nativeMarketplaceConfigJson());
                catalogUrl = cfg.optString("catalog_url", "");
                fetchTimeoutMs = cfg.optInt("fetch_timeout_ms", 20000);
                if (!cfg.optBoolean("configured", false)) {
                    configured = "No marketplace catalog is configured yet. "
                        + "Set the catalog address in the app settings file, "
                        + "then reopen this screen.";
                }
            } catch (Throwable t) {
                configured = "The marketplace settings could not be read.";
            }
            final String early = configured;
            if (!early.isEmpty()) {
                runOnUiThread(() -> statusLine.setText(early));
                return;
            }
            fetchCatalog();
        }).start();
    }

    private void fetchCatalog() {
        new Thread(() -> {
            String text;
            try {
                text = fetchText(catalogUrl);
            } catch (Throwable t) {
                pulse("marketplace_failed");
                runOnUiThread(() -> statusLine.setText(
                    "The marketplace catalog could not be reached. "
                    + "Check the connection and the catalog address, then try again."));
                return;
            }
            String parsed;
            try {
                parsed = Core.nativeMarketplaceCatalogJson(text);
            } catch (Throwable t) {
                parsed = "";
            }
            final String parsedFinal = parsed;
            runOnUiThread(() -> showCatalog(parsedFinal));
        }).start();
    }

    private void showCatalog(String parsed) {
        entries.clear();
        try {
            JSONObject root = new JSONObject(parsed);
            if (!root.optBoolean("ok", false)) {
                pulse("marketplace_failed");
                statusLine.setText(root.optString("reason",
                    "That catalog did not list anything readable. Nothing was installed."));
                applySearch();
                return;
            }
            JSONArray arr = root.optJSONArray("entries");
            if (arr != null) {
                for (int i = 0; i < arr.length(); i++) entries.add(arr.getJSONObject(i));
            }
            pulse("marketplace_catalog_loaded");
            statusLine.setText(entries.size() + " listings from " + catalogUrl);
        } catch (Throwable t) {
            statusLine.setText("That catalog did not list anything readable. Nothing was installed.");
        }
        applySearch();
    }

    private void applySearch() {
        String q = searchField == null ? "" : searchField.getText().toString()
            .trim().toLowerCase();
        shown.clear();
        for (JSONObject entry : entries) {
            JSONObject l = entry.optJSONObject("listing");
            if (l == null) continue;
            if (q.isEmpty()
                || l.optString("name").toLowerCase().contains(q)
                || l.optString("description").toLowerCase().contains(q)
                || l.optString("category").toLowerCase().contains(q)
                || l.optString("publisher").toLowerCase().contains(q)) {
                shown.add(entry);
            }
        }
        ((BaseAdapter) listView.getAdapter()).notifyDataSetChanged();
    }

    private void showDetail(JSONObject entry) {
        JSONObject l = entry.optJSONObject("listing");
        if (l == null) return;
        boolean installed = entry.optBoolean("installed", false);
        StringBuilder body = new StringBuilder();
        body.append(l.optString("description")).append("\n\n");
        body.append("Source: ").append(l.optString("source"));
        String publisher = l.optString("publisher");
        if (!publisher.isEmpty()) body.append(" (").append(publisher).append(")");
        body.append("\nVersion: ").append(l.optString("version", "0.0.0"));
        body.append("\nKind: ").append(l.optString("kind", "skill"));
        JSONArray contains = l.optJSONArray("contains");
        if (contains != null && contains.length() > 0) {
            body.append("\nContains:");
            for (int i = 0; i < contains.length(); i++) {
                body.append("\n- ").append(contains.optString(i));
            }
        }
        if (installed) {
            body.append("\n\nInstalled. Installing granted it no approvals; "
                + "its tool list stays data, like every playbook.");
        }
        AlertDialog.Builder b = new AlertDialog.Builder(this);
        b.setTitle(l.optString("name"));
        b.setMessage(body.toString());
        if (installed) {
            b.setPositiveButton("Remove", (d, w) -> removeListing(entry));
        } else {
            b.setPositiveButton("Install", (d, w) -> installListing(entry));
        }
        b.setNegativeButton("Close", null);
        b.show();
    }

    private void installListing(JSONObject entry) {
        JSONObject l = entry.optJSONObject("listing");
        if (l == null) return;
        String bundleUrl = entry.optString("bundle_url", "");
        statusLine.setText("Installing " + l.optString("name") + "...");
        new Thread(() -> {
            String result;
            try {
                String bundle = fetchText(bundleUrl);
                result = Core.nativeMarketplaceInstallJson(l.toString(), bundle);
            } catch (Throwable t) {
                result = "";
            }
            final String r = result;
            runOnUiThread(() -> {
                try {
                    JSONObject out = new JSONObject(r);
                    if (out.optBoolean("ok", false)) {
                        pulse("marketplace_installed");
                        Toast.makeText(this, "Installed " + out.optString("name"),
                            Toast.LENGTH_SHORT).show();
                    } else {
                        pulse("marketplace_failed");
                        Toast.makeText(this, out.optString("reason",
                            "That install could not be completed. Nothing was changed."),
                            Toast.LENGTH_LONG).show();
                    }
                } catch (Throwable t) {
                    pulse("marketplace_failed");
                    Toast.makeText(this,
                        "That install could not be completed. Nothing was changed.",
                        Toast.LENGTH_LONG).show();
                }
                fetchCatalog();
            });
        }).start();
    }

    private void removeListing(JSONObject entry) {
        JSONObject l = entry.optJSONObject("listing");
        if (l == null) return;
        new Thread(() -> {
            String result;
            try {
                result = Core.nativeMarketplaceRemoveJson(l.toString());
            } catch (Throwable t) {
                result = "";
            }
            final String r = result;
            runOnUiThread(() -> {
                try {
                    JSONObject out = new JSONObject(r);
                    if (out.optBoolean("ok", false)) {
                        pulse("marketplace_removed");
                        Toast.makeText(this, "Removed " + out.optString("name"),
                            Toast.LENGTH_SHORT).show();
                    } else {
                        pulse("marketplace_failed");
                        Toast.makeText(this, out.optString("reason",
                            "That remove could not be completed."), Toast.LENGTH_LONG).show();
                    }
                } catch (Throwable t) {
                    pulse("marketplace_failed");
                }
                fetchCatalog();
            });
        }).start();
    }

    private String fetchText(String url) throws Exception {
        HttpURLConnection conn = (HttpURLConnection) new URL(url).openConnection();
        conn.setConnectTimeout(fetchTimeoutMs);
        conn.setReadTimeout(fetchTimeoutMs);
        try (BufferedReader reader = new BufferedReader(
                new InputStreamReader(conn.getInputStream(), StandardCharsets.UTF_8))) {
            StringBuilder sb = new StringBuilder();
            String line;
            while ((line = reader.readLine()) != null) sb.append(line).append('\n');
            return sb.toString();
        } finally {
            conn.disconnect();
        }
    }

    private class EntryAdapter extends BaseAdapter {
        @Override public int getCount() { return shown.size(); }
        @Override public Object getItem(int pos) { return shown.get(pos); }
        @Override public long getItemId(int pos) { return pos; }
        @Override public View getView(int pos, View convert, ViewGroup parent) {
            LinearLayout row = new LinearLayout(MarketplaceActivity.this);
            row.setOrientation(LinearLayout.VERTICAL);
            row.setPadding(16, 16, 16, 16);
            JSONObject entry = shown.get(pos);
            JSONObject l = entry.optJSONObject("listing");
            TextView name = new TextView(MarketplaceActivity.this);
            String suffix = entry.optBoolean("installed", false) ? " (Installed)" : "";
            name.setText((l == null ? "" : l.optString("name")) + suffix);
            name.setTextSize(17);
            row.addView(name);
            TextView sub = new TextView(MarketplaceActivity.this);
            if (l != null) {
                sub.setText(l.optString("source") + " - " + l.optString("description"));
            }
            row.addView(sub);
            Button action = new Button(MarketplaceActivity.this);
            action.setText(entry.optBoolean("installed", false) ? "Remove" : "Install");
            action.setOnClickListener(v -> {
                if (entry.optBoolean("installed", false)) removeListing(entry);
                else installListing(entry);
            });
            row.addView(action);
            return row;
        }
    }
}
