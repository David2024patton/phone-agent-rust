package net.itak.phoneagent;

import android.app.Activity;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The Chat tools settings screen, reached from the Settings
 * row of the same name. The screen renders fully from the
 * tool settings JSON the Rust core hands over
 * (Core.nativeToolSettingsJson): a master switch for the
 * whole family, one switch row per tool with its plain title
 * and one line description, and the Web reading group (the
 * read-url allowed hosts and the web search endpoint as text
 * fields). World-acting and sensitive tools carry one extra
 * plain line under their description saying each use still
 * asks first.
 *
 * Every change saves the full settings JSON back through
 * Core.nativeSaveToolSettings at once: on a switch flip, and
 * on a field commit (the keyboard done action, or the field
 * losing focus with a changed value). A save the core refuses
 * is written to the diagnostics and the control is reverted
 * to the value the settings still hold. When the settings
 * cannot be loaded at all, the screen says so in one plain
 * sentence instead of rendering blank.
 */
public class ToolsActivity extends Activity {

    public static final String LOAD_FAILED_LINE =
        "Tool settings could not be loaded.";

    public static final String MASTER_TITLE = "Chat tools";
    public static final String MASTER_LINE =
        "The assistant's small tools for chat and runs. Turn "
            + "the whole family off here.";

    public static final String ASKS_FIRST_LINE =
        "Even when on, each use asks first until the approvals stage.";
    public static final String LOCATION_ASKS_FIRST_LINE =
        "Even when on, each use asks first, at every permission level.";

    public static final String WEB_GROUP_TITLE = "Web reading";
    public static final String HOSTS_HINT = "Allowed hosts, comma separated";
    public static final String HOSTS_LINE =
        "Comma separated. Empty means any public address can be read.";
    public static final String ENDPOINT_HINT = "Web search endpoint";
    public static final String ENDPOINT_LINE =
        "The address of the search service the web search tool calls.";

    private static final int DIVIDER_H = 1;

    // The working copy of the settings JSON. Every control
    // reads from it and every save writes the whole of it.
    private JSONObject settings;
    // True while a switch is being set from code (a revert),
    // so the change listener does not save a second time.
    private boolean syncing;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("chat tools settings opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, MASTER_TITLE, UiTheme.COLOR_TEXT));

        settings = loadSettings();
        if (settings == null) {
            TextView failed = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            failed.setText(LOAD_FAILED_LINE);
            failed.setLineSpacing(0, 1.3f);
            root.addView(failed, withGap());
            setContentView(scroll);
            return;
        }

        root.addView(withGapView(masterCard()));
        JSONArray tools = settings.optJSONArray("tools");
        if (tools != null && tools.length() > 0) {
            root.addView(withGapView(toolsCard(tools)));
        }
        root.addView(withGapView(webCard()));
        setContentView(scroll);
    }

    /** The settings JSON from the core, or null when it
     *  cannot be read or does not parse. */
    private JSONObject loadSettings() {
        try {
            String json = Core.nativeToolSettingsJson();
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("tools settings: load failed, empty reply");
                return null;
            }
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("tools settings: load failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /**
     * Saves the whole working settings JSON through the core.
     * Returns what the core answered; a refusal or a failure
     * is written to the diagnostics here, and the caller
     * reverts its control.
     */
    private boolean saveSettings(String what) {
        try {
            boolean ok = Core.nativeSaveToolSettings(settings.toString());
            if (!ok) {
                Core.nativeDiag("tools settings: save refused for " + what);
            }
            return ok;
        } catch (Throwable t) {
            Core.nativeDiag("tools settings: save failed for " + what
                + " (" + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    // The master card: the family switch and its plain line.
    private LinearLayout masterCard() {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout head = switchRow(MASTER_TITLE, MASTER_LINE, null,
            settings.optBoolean("master_enabled", false));
        final Switch toggle = (Switch) head.getTag();
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = settings.optBoolean("master_enabled", false);
            try { settings.put("master_enabled", on); }
            catch (Exception ignored) {}
            if (!saveSettings("master switch")) {
                try { settings.put("master_enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("tools settings: master set to " + on);
            }
        });
        card.addView(head);
        return card;
    }

    // One card holding every tool row, divided.
    private LinearLayout toolsCard(JSONArray tools) {
        LinearLayout card = UiTheme.rowCard(this);
        for (int i = 0; i < tools.length(); i++) {
            JSONObject tool = tools.optJSONObject(i);
            if (tool == null) continue;
            if (i > 0) card.addView(divider());
            card.addView(toolRow(tool));
        }
        return card;
    }

    private LinearLayout toolRow(final JSONObject tool) {
        String name = tool.optString("name", "");
        LinearLayout row = switchRow(tool.optString("title", name),
            tool.optString("description", ""), extraLineFor(name),
            tool.optBoolean("enabled", false));
        final Switch toggle = (Switch) row.getTag();
        toggle.setContentDescription(tool.optString("title", name));
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = tool.optBoolean("enabled", false);
            try { tool.put("enabled", on); }
            catch (Exception ignored) {}
            if (!saveSettings("tool " + name)) {
                try { tool.put("enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("tools settings: " + name
                    + " set to " + on);
            }
        });
        return row;
    }

    /** The extra plain line for the world-acting and
     *  sensitive tools, or null for the rest. */
    private static String extraLineFor(String name) {
        if ("set_alarm".equals(name) || "set_reminder".equals(name)
                || "open_app".equals(name)) {
            return ASKS_FIRST_LINE;
        }
        if ("get_location".equals(name)) {
            return LOCATION_ASKS_FIRST_LINE;
        }
        return null;
    }

    // The Web reading card: the two text fields, each with
    // its plain line under it.
    private LinearLayout webCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText(WEB_GROUP_TITLE);
        card.addView(title);

        final EditText hosts = field(HOSTS_HINT,
            settings.optString("read_url_allowed_hosts", ""));
        card.addView(hosts);
        card.addView(fieldLine(HOSTS_LINE));
        commitOnDone(hosts, "read_url_allowed_hosts");

        final EditText endpoint = field(ENDPOINT_HINT,
            settings.optString("web_search_endpoint", ""));
        card.addView(endpoint);
        card.addView(fieldLine(ENDPOINT_LINE));
        commitOnDone(endpoint, "web_search_endpoint");
        return card;
    }

    /**
     * Wires one web field to save on commit: the keyboard
     * done action, or losing focus with a changed value. A
     * refused save puts the settings value back in the field.
     */
    private void commitOnDone(final EditText input, final String key) {
        input.setOnEditorActionListener((v, actionId, ev) -> {
            if (actionId == EditorInfo.IME_ACTION_DONE) {
                commitField(input, key);
                return true;
            }
            return false;
        });
        input.setOnFocusChangeListener((v, hasFocus) -> {
            if (!hasFocus) commitField(input, key);
        });
    }

    private void commitField(EditText input, String key) {
        String value = input.getText().toString().trim();
        String old = settings.optString(key, "");
        if (value.equals(old)) return;
        try { settings.put(key, value); }
        catch (Exception ignored) {}
        if (!saveSettings(key)) {
            try { settings.put(key, old); }
            catch (Exception ignored) {}
            input.setText(old);
            Toast.makeText(this, "That change could not be saved.",
                Toast.LENGTH_LONG).show();
        } else {
            Core.nativeDiag("tools settings: " + key + " saved");
        }
    }

    /**
     * One switch row: title, description, an optional extra
     * line, and the switch on the right carrying the current
     * value. The switch is handed back as the row's tag; the
     * caller attaches the save listener.
     */
    private LinearLayout switchRow(String title, String description,
                                   String extraLine, boolean on) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.TOP);
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView titleView = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        titleView.setText(title);
        col.addView(titleView);
        if (description != null && !description.isEmpty()) {
            col.addView(lineView(description));
        }
        if (extraLine != null && !extraLine.isEmpty()) {
            col.addView(lineView(extraLine));
        }
        row.addView(col);
        Switch toggle = new Switch(this);
        toggle.setChecked(on);
        row.addView(toggle);
        row.setTag(toggle);
        return row;
    }

    private TextView lineView(String text) {
        TextView v = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        v.setText(text);
        v.setLineSpacing(0, 1.3f);
        return v;
    }

    private void revert(Switch toggle, boolean old) {
        syncing = true;
        toggle.setChecked(old);
        syncing = false;
        Toast.makeText(this, "That change could not be saved.",
            Toast.LENGTH_LONG).show();
    }

    private EditText field(String hint, String value) {
        EditText input = new EditText(this);
        input.setBackground(UiTheme.roundedEdge(this,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_INPUT, false));
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint(hint);
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setText(value == null ? "" : value);
        input.setImeOptions(EditorInfo.IME_ACTION_DONE);
        int h = UiTheme.dp(this, UiTheme.PAD_CARD);
        int v = UiTheme.dp(this, UiTheme.GAP);
        input.setPadding(h, v, h, v);
        input.setLayoutParams(withGap());
        return input;
    }

    private TextView fieldLine(String text) {
        TextView v = lineView(text);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, 4);
        v.setLayoutParams(lp);
        return v;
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

    private LinearLayout.LayoutParams withGap() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        return lp;
    }

    private View withGapView(View v) {
        v.setLayoutParams(withGap());
        return v;
    }
}
