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

    public static final String WS_MASTER_TITLE = "Workspace tools";
    public static final String WS_MASTER_LINE =
        "File and shell tools that work inside the app workspace "
            + "folder, and nowhere outside it.";
    public static final String ST_MASTER_TITLE = "Settings tools";
    public static final String ST_MASTER_LINE =
        "The assistant can look settings up by plain words and, "
            + "when you allow it, change a setting by its key. "
            + "Every change is written in the run record with "
            + "the value before and after.";
    public static final String ST_ACCESS_PREFIX =
        "Agent settings changes: ";
    public static final String GT_MASTER_TITLE = "Git tools";
    public static final String GT_MASTER_LINE =
        "Local git tools over the workspace repository: status, "
            + "diff, log, show, and branches read on their own; "
            + "commit, checkout, push, and pull act on the world "
            + "and ride the approvals ladder.";
    public static final String SH_MASTER_TITLE = "Shell tools";
    public static final String SH_MASTER_LINE =
        "The shell family remainder: background jobs, packages, "
            + "the device log, the SDK install, environment "
            + "status, and the doctor checks. The foreground "
            + "shell is the Workspace tools Bash above.";

    public static final String BR_MASTER_TITLE = "Browser tools";
    public static final String BR_MASTER_LINE =
        "Web tools that drive the in-app browser: open pages, "
            + "click, type, read, and take screenshots, all in a "
            + "browser window nobody has to watch.";
    public static final String BR_FOOTER_LINE =
        "Pages open in the app's own browser. Workspace files "
            + "are served from the app workspace folder only.";

    public static final String TR_MASTER_TITLE = "Transfer tools";
    public static final String TR_MASTER_LINE =
        "The assistant can sync files with an FTP or SFTP "
            + "server, share the workspace through an FTP "
            + "server, and work in a saved remote workspace. "
            + "A sync never deletes files, and replacing a "
            + "file needs the apply tool turned on. FTP sends "
            + "passwords and files unencrypted; SFTP checks "
            + "the saved host key.";
    public static final String TR_FOOTER_LINE =
        "FTP sharing is passive mode only, with a login, and "
            + "never follows symbolic links. SFTP needs the "
            + "SSH backend, which this build does not bundle "
            + "yet, so SFTP tools answer plainly until it is "
            + "provisioned.";
    public static final String SA_MASTER_TITLE = "Subagents";
    public static final String SA_MASTER_LINE =
        "The assistant can delegate a task to a subagent with "
            + "its own context and get back only the final "
            + "answer. Every delegate is a child run with its "
            + "own record, linked to the run that spawned it.";
    public static final String SA_BACKGROUND_TITLE =
        "Allow background delegation";
    public static final String SA_BACKGROUND_LINE =
        "A task can run in the background and return a task "
            + "id at once. Background delegates are read-only.";
    public static final String SA_ACTION_TITLE =
        "Subagent action tools";
    public static final String SA_ACTION_LINE =
        "A foreground delegate may also use action tools, "
            + "under the parent run's own tool classes. A "
            + "delegate never gains a tool the parent lacks.";
    public static final String SA_PROVIDER_HINT =
        "Subagent provider id (blank: the run's provider)";
    public static final String SA_MODEL_HINT =
        "Subagent model (blank: provider default)";
    public static final String SA_RUNS_TITLE = "Subagent runs";

    public static final String WS_FOOTER_LINE =
        "Files live in the app workspace folder. Nothing outside "
            + "that folder can be read or changed by these tools.";

    private static final int DIVIDER_H = 1;

    // The working copy of the settings JSON. Every control
    // reads from it and every save writes the whole of it.
    private JSONObject settings;
    // The working copy of the workspace settings JSON, kept
    // separate from the chat settings above: each family
    // loads and saves through its own core call.
    private JSONObject wsSettings;
    // The working copy of the settings tools settings JSON
    // (NG32), kept separate like the workspace one: the
    // family loads and saves through its own core call.
    private JSONObject stSettings;
    // The working copy of the browser settings JSON
    // (KG20), kept separate like the workspace one: the
    // family loads and saves through its own core call.
    private JSONObject brSettings;
    // The working copies of the git tools and shell tools
    // settings JSON (KG22), kept separate like the others:
    // each family loads and saves through its own core call.
    private JSONObject gtSettings;
    private JSONObject shSettings;
    // The working copy of the transfer tools settings
    // JSON (KG23), kept separate like the settings tools
    // one: the family loads and saves through its own
    // core call.
    private JSONObject trSettings;
    // The working copy of the subagent settings JSON
    // (KG26), kept separate like the others: the family
    // loads and saves through its own core call.
    private JSONObject saSettings;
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

        // The Workspace tools section, loaded and saved
        // separately from the chat settings above. When the
        // workspace settings cannot be loaded, the section
        // is skipped and the chat screen renders as before.
        wsSettings = loadWorkspaceSettings();
        if (wsSettings != null) {
            root.addView(withGapView(wsMasterCard()));
            JSONArray wsTools = wsSettings.optJSONArray("tools");
            if (wsTools != null && wsTools.length() > 0) {
                root.addView(withGapView(wsToolsCard(wsTools)));
            }
            root.addView(withGapView(wsFooterCard()));
        }

        // The Settings tools section (NG32), loaded and
        // saved separately like the workspace section.
        // When its settings cannot be loaded, the section
        // is skipped and the screen renders as before.
        stSettings = loadSettingsToolsSettings();
        if (stSettings != null) {
            root.addView(withGapView(stMasterCard()));
            JSONArray stTools = stSettings.optJSONArray("tools");
            if (stTools != null && stTools.length() > 0) {
                root.addView(withGapView(stToolsCard(stTools)));
            }
            root.addView(withGapView(stAccessCard()));
        }

        // The Browser tools section (KG20), loaded and
        // saved separately like the workspace section.
        // When its settings cannot be loaded, the section
        // is skipped and the screen renders as before.
        brSettings = loadBrowserSettings();
        if (brSettings != null) {
            root.addView(withGapView(brMasterCard()));
            JSONArray brTools = brSettings.optJSONArray("tools");
            if (brTools != null && brTools.length() > 0) {
                root.addView(withGapView(brToolsCard(brTools)));
            }
            root.addView(withGapView(brFooterCard()));
        }

        // The Git tools section (KG22), loaded and saved
        // separately like the settings tools section.
        gtSettings = loadFamilySettings(true);
        if (gtSettings != null) {
            root.addView(withGapView(familyMasterCard(true)));
            JSONArray gtTools = gtSettings.optJSONArray("tools");
            if (gtTools != null && gtTools.length() > 0) {
                root.addView(withGapView(familyToolsCard(true, gtTools)));
            }
        }

        // The Shell tools section (KG22), loaded and saved
        // separately like the git section.
        shSettings = loadFamilySettings(false);
        if (shSettings != null) {
            root.addView(withGapView(familyMasterCard(false)));
            JSONArray shTools = shSettings.optJSONArray("tools");
            if (shTools != null && shTools.length() > 0) {
                root.addView(withGapView(familyToolsCard(false, shTools)));
            }
        }

        // The Transfer tools section (KG23), loaded and
        // saved separately like the settings tools
        // section. When its settings cannot be loaded,
        // the section is skipped and the screen renders
        // as before.
        trSettings = loadTransferSettings();
        if (trSettings != null) {
            root.addView(withGapView(trMasterCard()));
            JSONArray trTools = trSettings.optJSONArray("tools");
            if (trTools != null && trTools.length() > 0) {
                root.addView(withGapView(trToolsCard(trTools)));
            }
            root.addView(withGapView(trFooterCard()));
        }

        // The Subagents section (KG26), loaded and saved
        // separately like the settings tools section.
        saSettings = loadSubagentSettings();
        if (saSettings != null) {
            root.addView(withGapView(saMasterCard()));
            JSONArray saTools = saSettings.optJSONArray("tools");
            if (saTools != null && saTools.length() > 0) {
                root.addView(withGapView(saToolsCard(saTools)));
            }
            root.addView(withGapView(saOverrideCard()));
            root.addView(withGapView(saRunsCard()));
        }
        setContentView(scroll);
        // Settings search landing (KG40): scroll to and
        // highlight the anchor this page was opened with,
        // if any.
        SettingsAnchorLand.apply(this, scroll, getIntent());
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

    /** The workspace settings JSON from the core, or null
     *  when it cannot be read or does not parse. The
     *  loadSettings pattern; on failure the caller skips
     *  the workspace section. */
    private JSONObject loadWorkspaceSettings() {
        try {
            String json = Core.nativeWorkspaceSettingsJson();
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("workspace tools settings: load failed, empty reply");
                return null;
            }
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("workspace tools settings: load failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /**
     * Saves the workspace settings through the core. The
     * payload is built fresh from the current switch
     * states held in wsSettings: the master flag and one
     * {"name","enabled"} entry per tool, nothing else, so
     * the read-only facts the settings sheet carries (the
     * size and timeout limits, each tool's class and
     * description) never ride a save. Returns what the
     * core answered; a refusal or a failure is written to
     * the diagnostics here, and the caller reverts its
     * control, the saveSettings pattern.
     */
    private boolean saveWorkspaceSettings(String what) {
        try {
            JSONObject payload = new JSONObject();
            payload.put("master_enabled",
                wsSettings.optBoolean("master_enabled", false));
            JSONArray tools = new JSONArray();
            JSONArray current = wsSettings.optJSONArray("tools");
            if (current != null) {
                for (int i = 0; i < current.length(); i++) {
                    JSONObject tool = current.optJSONObject(i);
                    if (tool == null) continue;
                    JSONObject entry = new JSONObject();
                    entry.put("name", tool.optString("name", ""));
                    entry.put("enabled",
                        tool.optBoolean("enabled", false));
                    tools.put(entry);
                }
            }
            payload.put("tools", tools);
            boolean ok = Core.nativeSaveWorkspaceSettings(
                payload.toString());
            if (!ok) {
                Core.nativeDiag("workspace tools settings: save refused for "
                    + what);
            }
            return ok;
        } catch (Throwable t) {
            Core.nativeDiag("workspace tools settings: save failed for "
                + what + " (" + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    /** The browser settings JSON from the core, or null
     *  when it cannot be read or does not parse. The
     *  loadWorkspaceSettings pattern; on failure the
     *  caller skips the browser section. */
    private JSONObject loadBrowserSettings() {
        try {
            String json = Core.nativeBrowserSettingsJson();
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("browser tools settings: load failed, empty reply");
                return null;
            }
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("browser tools settings: load failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /**
     * Saves the browser settings through the core. The
     * payload is built fresh from the current switch
     * states held in brSettings: the master flag and one
     * {"name","enabled"} entry per tool, nothing else, so
     * the read-only facts the settings sheet carries never
     * ride a save. Returns what the core answered; a
     * refusal or a failure is written to the diagnostics
     * here, and the caller reverts its control, the
     * saveWorkspaceSettings pattern.
     */
    private boolean saveBrowserSettings(String what) {
        try {
            JSONObject payload = new JSONObject();
            payload.put("master_enabled",
                brSettings.optBoolean("master_enabled", false));
            JSONArray tools = new JSONArray();
            JSONArray current = brSettings.optJSONArray("tools");
            if (current != null) {
                for (int i = 0; i < current.length(); i++) {
                    JSONObject tool = current.optJSONObject(i);
                    if (tool == null) continue;
                    JSONObject entry = new JSONObject();
                    entry.put("name", tool.optString("name", ""));
                    entry.put("enabled",
                        tool.optBoolean("enabled", false));
                    tools.put(entry);
                }
            }
            payload.put("tools", tools);
            boolean ok = Core.nativeSaveBrowserSettings(
                payload.toString());
            if (!ok) {
                Core.nativeDiag("browser tools settings: save refused for "
                    + what);
            }
            return ok;
        } catch (Throwable t) {
            Core.nativeDiag("browser tools settings: save failed for "
                + what + " (" + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    /** The settings tools settings JSON from the core, or
     *  null when it cannot be read or does not parse. The
     *  loadWorkspaceSettings pattern. */
    private JSONObject loadSettingsToolsSettings() {
        try {
            String json = Core.nativeSettingsToolsSettingsJson();
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("settings tools settings: load failed, empty reply");
                return null;
            }
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("settings tools settings: load failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /**
     * Saves the settings tools settings through the core.
     * The payload is built fresh from the current switch
     * states held in stSettings plus the access word the
     * sheet carries, the saveWorkspaceSettings pattern.
     */
    private boolean saveSettingsToolsSettings(String what) {
        try {
            JSONObject payload = new JSONObject();
            payload.put("master_enabled",
                stSettings.optBoolean("master_enabled", false));
            JSONArray tools = new JSONArray();
            JSONArray current = stSettings.optJSONArray("tools");
            if (current != null) {
                for (int i = 0; i < current.length(); i++) {
                    JSONObject tool = current.optJSONObject(i);
                    if (tool == null) continue;
                    JSONObject entry = new JSONObject();
                    entry.put("name", tool.optString("name", ""));
                    entry.put("enabled",
                        tool.optBoolean("enabled", false));
                    tools.put(entry);
                }
            }
            payload.put("tools", tools);
            payload.put("agent_settings_access",
                stSettings.optString("agent_settings_access", "ALLOWED"));
            boolean ok = Core.nativeSaveSettingsToolsSettings(
                payload.toString());
            if (!ok) {
                Core.nativeDiag("settings tools settings: save refused for "
                    + what);
            }
            return ok;
        } catch (Throwable t) {
            Core.nativeDiag("settings tools settings: save failed for "
                + what + " (" + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    /** The git (git=true) or shell (git=false) family
     *  settings JSON from the core, or null when it cannot
     *  be read or does not parse. The
     *  loadSettingsToolsSettings pattern. */
    private JSONObject loadFamilySettings(boolean git) {
        try {
            String json = git ? Core.nativeGitSettingsJson()
                : Core.nativeShellSettingsJson();
            if (json == null || json.isEmpty()) {
                Core.nativeDiag((git ? "git" : "shell")
                    + " tools settings: load failed, empty reply");
                return null;
            }
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag((git ? "git" : "shell")
                + " tools settings: load failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /** Saves one family settings sheet (git or shell)
     *  through the core: the payload is built fresh from
     *  the switch states the sheet object holds, the
     *  saveSettingsToolsSettings pattern. */
    private boolean saveFamilySettings(boolean git, String what) {
        JSONObject sheet = git ? gtSettings : shSettings;
        try {
            JSONObject payload = new JSONObject();
            payload.put("master_enabled",
                sheet.optBoolean("master_enabled", false));
            JSONArray tools = new JSONArray();
            JSONArray current = sheet.optJSONArray("tools");
            if (current != null) {
                for (int i = 0; i < current.length(); i++) {
                    JSONObject tool = current.optJSONObject(i);
                    if (tool == null) continue;
                    JSONObject entry = new JSONObject();
                    entry.put("name", tool.optString("name", ""));
                    entry.put("enabled",
                        tool.optBoolean("enabled", false));
                    tools.put(entry);
                }
            }
            payload.put("tools", tools);
            boolean ok = git
                ? Core.nativeSaveGitSettings(payload.toString())
                : Core.nativeSaveShellSettings(payload.toString());
            if (!ok) {
                Core.nativeDiag((git ? "git" : "shell")
                    + " tools settings: save refused for " + what);
            }
            return ok;
        } catch (Throwable t) {
            Core.nativeDiag((git ? "git" : "shell")
                + " tools settings: save failed for " + what
                + " (" + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    // One family master card (git or shell): the family
    // switch and its plain line, the stMasterCard pattern.
    private LinearLayout familyMasterCard(final boolean git) {
        final JSONObject sheet = git ? gtSettings : shSettings;
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout head = switchRow(
            git ? GT_MASTER_TITLE : SH_MASTER_TITLE,
            git ? GT_MASTER_LINE : SH_MASTER_LINE,
            null, sheet.optBoolean("master_enabled", false));
        final Switch toggle = (Switch) head.getTag();
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = sheet.optBoolean("master_enabled", false);
            try { sheet.put("master_enabled", on); }
            catch (Exception ignored) {}
            if (!saveFamilySettings(git,
                    (git ? "git" : "shell") + " tools master switch")) {
                try { sheet.put("master_enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag((git ? "git" : "shell")
                    + " tools settings: master set to " + on);
            }
        });
        card.addView(head);
        return card;
    }

    // One card holding every tool row of one family
    // (git or shell), divided. The stToolsCard pattern.
    private LinearLayout familyToolsCard(boolean git, JSONArray tools) {
        LinearLayout card = UiTheme.rowCard(this);
        for (int i = 0; i < tools.length(); i++) {
            JSONObject tool = tools.optJSONObject(i);
            if (tool == null) continue;
            if (i > 0) card.addView(divider());
            card.addView(familyToolRow(git, tool));
        }
        return card;
    }

    private LinearLayout familyToolRow(final boolean git,
                                       final JSONObject tool) {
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
            if (!saveFamilySettings(git,
                    (git ? "git" : "shell") + " tool " + name)) {
                try { tool.put("enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag((git ? "git" : "shell")
                    + " tools settings: " + name + " set to " + on);
            }
        });
        return row;
    }

    // The settings tools master card: the family switch
    // and its plain line, the wsMasterCard pattern over
    // stSettings.
    private LinearLayout stMasterCard() {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout head = switchRow(ST_MASTER_TITLE, ST_MASTER_LINE,
            null, stSettings.optBoolean("master_enabled", false));
        final Switch toggle = (Switch) head.getTag();
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = stSettings.optBoolean("master_enabled", false);
            try { stSettings.put("master_enabled", on); }
            catch (Exception ignored) {}
            if (!saveSettingsToolsSettings("settings tools master switch")) {
                try { stSettings.put("master_enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("settings tools settings: master set to "
                    + on);
            }
        });
        card.addView(head);
        return card;
    }

    // One card holding every settings tool row, divided.
    // The wsToolsCard pattern over the settings tools array.
    private LinearLayout stToolsCard(JSONArray tools) {
        LinearLayout card = UiTheme.rowCard(this);
        for (int i = 0; i < tools.length(); i++) {
            JSONObject tool = tools.optJSONObject(i);
            if (tool == null) continue;
            if (i > 0) card.addView(divider());
            card.addView(stToolRow(tool));
        }
        return card;
    }

    private LinearLayout stToolRow(final JSONObject tool) {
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
            if (!saveSettingsToolsSettings("settings tool " + name)) {
                try { tool.put("enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("settings tools settings: " + name
                    + " set to " + on);
            }
        });
        return row;
    }

    // The closing card under the settings tool rows: the
    // access word the agent settings changes run under,
    // read from the sheet the core handed over.
    private LinearLayout stAccessCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView line = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        line.setText(ST_ACCESS_PREFIX
            + stSettings.optString("agent_settings_access", "ALLOWED"));
        line.setLineSpacing(0, 1.3f);
        card.addView(line);
        return card;
    }

    /** The transfer settings JSON from the core, or
     *  null when it cannot be read or does not parse.
     *  The loadSettingsToolsSettings pattern. */
    private JSONObject loadTransferSettings() {
        try {
            String json = Core.nativeTransferSettingsJson();
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("transfer tools settings: load failed, empty reply");
                return null;
            }
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("transfer tools settings: load failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /**
     * Saves the transfer settings through the core. The
     * payload is built fresh from the current switch
     * states held in trSettings: the master flag and one
     * {"name","enabled"} entry per tool, nothing else, so
     * no credential or profile value ever rides a save.
     * The saveSettingsToolsSettings pattern.
     */
    private boolean saveTransferSettings(String what) {
        try {
            JSONObject payload = new JSONObject();
            payload.put("master_enabled",
                trSettings.optBoolean("master_enabled", false));
            JSONArray tools = new JSONArray();
            JSONArray current = trSettings.optJSONArray("tools");
            if (current != null) {
                for (int i = 0; i < current.length(); i++) {
                    JSONObject tool = current.optJSONObject(i);
                    if (tool == null) continue;
                    JSONObject entry = new JSONObject();
                    entry.put("name", tool.optString("name", ""));
                    entry.put("enabled",
                        tool.optBoolean("enabled", false));
                    tools.put(entry);
                }
            }
            payload.put("tools", tools);
            boolean ok = Core.nativeSaveTransferSettings(
                payload.toString());
            if (!ok) {
                Core.nativeDiag("transfer tools settings: save refused for "
                    + what);
            }
            return ok;
        } catch (Throwable t) {
            Core.nativeDiag("transfer tools settings: save failed for "
                + what + " (" + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    // The transfer tools master card: the family switch
    // and its plain line, the stMasterCard pattern over
    // trSettings.
    private LinearLayout trMasterCard() {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout head = switchRow(TR_MASTER_TITLE, TR_MASTER_LINE,
            null, trSettings.optBoolean("master_enabled", false));
        final Switch toggle = (Switch) head.getTag();
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = trSettings.optBoolean("master_enabled", false);
            try { trSettings.put("master_enabled", on); }
            catch (Exception ignored) {}
            if (!saveTransferSettings("transfer tools master switch")) {
                try { trSettings.put("master_enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("transfer tools settings: master set to "
                    + on);
            }
        });
        card.addView(head);
        return card;
    }

    // One card holding every transfer tool row, divided.
    // The stToolsCard pattern over the transfer tools array.
    private LinearLayout trToolsCard(JSONArray tools) {
        LinearLayout card = UiTheme.rowCard(this);
        for (int i = 0; i < tools.length(); i++) {
            JSONObject tool = tools.optJSONObject(i);
            if (tool == null) continue;
            if (i > 0) card.addView(divider());
            card.addView(trToolRow(tool));
        }
        return card;
    }

    private LinearLayout trToolRow(final JSONObject tool) {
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
            if (!saveTransferSettings("transfer tool " + name)) {
                try { tool.put("enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("transfer tools settings: " + name
                    + " set to " + on);
            }
        });
        return row;
    }

    // The closing card under the transfer tool rows: the
    // family's honest limits in plain words.
    private LinearLayout trFooterCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView line = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        line.setText(TR_FOOTER_LINE);
        line.setLineSpacing(0, 1.3f);
        card.addView(line);
        return card;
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

    // The workspace master card: the family switch and its
    // plain line, the masterCard pattern over wsSettings.
    private LinearLayout wsMasterCard() {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout head = switchRow(WS_MASTER_TITLE, WS_MASTER_LINE,
            null, wsSettings.optBoolean("master_enabled", false));
        final Switch toggle = (Switch) head.getTag();
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = wsSettings.optBoolean("master_enabled", false);
            try { wsSettings.put("master_enabled", on); }
            catch (Exception ignored) {}
            if (!saveWorkspaceSettings("workspace master switch")) {
                try { wsSettings.put("master_enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("workspace tools settings: master set to "
                    + on);
            }
        });
        card.addView(head);
        return card;
    }

    // One card holding every workspace tool row, divided.
    // The toolsCard pattern over the workspace tools array.
    private LinearLayout wsToolsCard(JSONArray tools) {
        LinearLayout card = UiTheme.rowCard(this);
        for (int i = 0; i < tools.length(); i++) {
            JSONObject tool = tools.optJSONObject(i);
            if (tool == null) continue;
            if (i > 0) card.addView(divider());
            card.addView(wsToolRow(tool));
        }
        return card;
    }

    private LinearLayout wsToolRow(final JSONObject tool) {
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
            if (!saveWorkspaceSettings("workspace tool " + name)) {
                try { tool.put("enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("workspace tools settings: " + name
                    + " set to " + on);
            }
        });
        return row;
    }

    // The browser master card: the family switch and its
    // plain line, the masterCard pattern over brSettings.
    private LinearLayout brMasterCard() {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout head = switchRow(BR_MASTER_TITLE, BR_MASTER_LINE,
            null, brSettings.optBoolean("master_enabled", false));
        final Switch toggle = (Switch) head.getTag();
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = brSettings.optBoolean("master_enabled", false);
            try { brSettings.put("master_enabled", on); }
            catch (Exception ignored) {}
            if (!saveBrowserSettings("browser master switch")) {
                try { brSettings.put("master_enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("browser tools settings: master set to "
                    + on);
            }
        });
        card.addView(head);
        return card;
    }

    // One card holding every browser tool row, divided.
    // The toolsCard pattern over the browser tools array.
    private LinearLayout brToolsCard(JSONArray tools) {
        LinearLayout card = UiTheme.rowCard(this);
        for (int i = 0; i < tools.length(); i++) {
            JSONObject tool = tools.optJSONObject(i);
            if (tool == null) continue;
            if (i > 0) card.addView(divider());
            card.addView(brToolRow(tool));
        }
        return card;
    }

    private LinearLayout brToolRow(final JSONObject tool) {
        String name = tool.optString("name", "");
        LinearLayout row = switchRow(tool.optString("title", name),
            tool.optString("description", ""), null,
            tool.optBoolean("enabled", false));
        final Switch toggle = (Switch) row.getTag();
        toggle.setContentDescription(tool.optString("title", name));
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = tool.optBoolean("enabled", false);
            try { tool.put("enabled", on); }
            catch (Exception ignored) {}
            if (!saveBrowserSettings("browser tool " + name)) {
                try { tool.put("enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("browser tools settings: " + name
                    + " set to " + on);
            }
        });
        return row;
    }

    // The closing plain line card under the browser rows.
    private LinearLayout brFooterCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView line = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        line.setText(BR_FOOTER_LINE);
        line.setLineSpacing(0, 1.3f);
        card.addView(line);
        return card;
    }

    // The closing plain line card under the workspace rows.
    private LinearLayout wsFooterCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView line = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        line.setText(WS_FOOTER_LINE);
        line.setLineSpacing(0, 1.3f);
        card.addView(line);
        return card;
    }

    /** The extra plain line for the world-acting and
     *  sensitive tools, or null for the rest. */
    private static String extraLineFor(String name) {
        if (isAsksFirst(name)) {
            return ASKS_FIRST_LINE;
        }
        if ("get_location".equals(name)) {
            return LOCATION_ASKS_FIRST_LINE;
        }
        return null;
    }

    /** True for the world-acting tools whose every use
     *  still asks first: the chat family's alarm, reminder,
     *  and app opener, and the workspace family's Write,
     *  Edit, Bash, and MakePdf. */
    private static boolean isAsksFirst(String name) {
        return "set_alarm".equals(name) || "set_reminder".equals(name)
            || "open_app".equals(name) || "app_settings_change".equals(name)
            || "Write".equals(name)
            || "Edit".equals(name) || "Bash".equals(name)
            || "MakePdf".equals(name);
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

    /** The subagent settings JSON from the core, or null
     *  when it cannot be read or does not parse. The
     *  loadSettingsToolsSettings pattern. */
    private JSONObject loadSubagentSettings() {
        try {
            String json = Core.nativeSubagentSettingsJson();
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("subagent settings: load failed, empty reply");
                return null;
            }
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("subagent settings: load failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /**
     * Saves the subagent settings through the core. The
     * payload is built fresh from the current states held
     * in saSettings, the saveSettingsToolsSettings pattern.
     */
    private boolean saveSubagentSettings(String what) {
        try {
            JSONObject payload = new JSONObject();
            payload.put("master_enabled",
                saSettings.optBoolean("master_enabled", false));
            payload.put("background_allowed",
                saSettings.optBoolean("background_allowed", false));
            payload.put("action_tools_allowed",
                saSettings.optBoolean("action_tools_allowed", false));
            JSONArray tools = new JSONArray();
            JSONArray current = saSettings.optJSONArray("tools");
            if (current != null) {
                for (int i = 0; i < current.length(); i++) {
                    JSONObject tool = current.optJSONObject(i);
                    if (tool == null) continue;
                    JSONObject entry = new JSONObject();
                    entry.put("name", tool.optString("name", ""));
                    entry.put("enabled",
                        tool.optBoolean("enabled", false));
                    tools.put(entry);
                }
            }
            payload.put("tools", tools);
            payload.put("model_override_provider_id",
                saSettings.optString("model_override_provider_id", ""));
            payload.put("model_override",
                saSettings.optString("model_override", ""));
            boolean ok = Core.nativeSaveSubagentSettings(
                payload.toString());
            if (!ok) {
                Core.nativeDiag("subagent settings: save refused for "
                    + what);
            }
            return ok;
        } catch (Throwable t) {
            Core.nativeDiag("subagent settings: save failed for "
                + what + " (" + t.getClass().getSimpleName() + ")");
            return false;
        }
    }

    // One switch row wired to a boolean key of saSettings,
    // with the revert-on-refusal shape every section uses.
    private LinearLayout saSwitchRow(String title, String line,
                                     final String key) {
        LinearLayout row = switchRow(title, line, null,
            saSettings.optBoolean(key, false));
        final Switch toggle = (Switch) row.getTag();
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = saSettings.optBoolean(key, false);
            try { saSettings.put(key, on); }
            catch (Exception ignored) {}
            if (!saveSubagentSettings(key)) {
                try { saSettings.put(key, old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("subagent settings: " + key
                    + " set to " + on);
            }
        });
        return row;
    }

    // The subagent master card: the family switch, then
    // the background and action switches divided under it.
    private LinearLayout saMasterCard() {
        LinearLayout card = UiTheme.rowCard(this);
        card.addView(saSwitchRow(SA_MASTER_TITLE, SA_MASTER_LINE,
            "master_enabled"));
        card.addView(divider());
        card.addView(saSwitchRow(SA_BACKGROUND_TITLE,
            SA_BACKGROUND_LINE, "background_allowed"));
        card.addView(divider());
        card.addView(saSwitchRow(SA_ACTION_TITLE, SA_ACTION_LINE,
            "action_tools_allowed"));
        return card;
    }

    // One card holding every subagent tool row, divided.
    // The stToolsCard pattern over the subagent tools array.
    private LinearLayout saToolsCard(JSONArray tools) {
        LinearLayout card = UiTheme.rowCard(this);
        for (int i = 0; i < tools.length(); i++) {
            JSONObject tool = tools.optJSONObject(i);
            if (tool == null) continue;
            if (i > 0) card.addView(divider());
            card.addView(saToolRow(tool));
        }
        return card;
    }

    private LinearLayout saToolRow(final JSONObject tool) {
        String name = tool.optString("name", "");
        LinearLayout row = switchRow(tool.optString("title", name),
            tool.optString("description", ""), null,
            tool.optBoolean("enabled", false));
        final Switch toggle = (Switch) row.getTag();
        toggle.setContentDescription(tool.optString("title", name));
        toggle.setOnCheckedChangeListener((btn, on) -> {
            if (syncing) return;
            boolean old = tool.optBoolean("enabled", false);
            try { tool.put("enabled", on); }
            catch (Exception ignored) {}
            if (!saveSubagentSettings("subagent tool " + name)) {
                try { tool.put("enabled", old); }
                catch (Exception ignored) {}
                revert(toggle, old);
            } else {
                Core.nativeDiag("subagent settings: " + name
                    + " set to " + on);
            }
        });
        return row;
    }

    // The U6 override card: the provider id and model
    // every subagent runs on, blank for no override. The
    // webCard field pattern over saSettings.
    private LinearLayout saOverrideCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("Subagent model override");
        card.addView(title);
        final EditText provider = field(SA_PROVIDER_HINT,
            saSettings.optString("model_override_provider_id", ""));
        card.addView(provider);
        saCommitOnDone(provider, "model_override_provider_id");
        final EditText model = field(SA_MODEL_HINT,
            saSettings.optString("model_override", ""));
        card.addView(model);
        saCommitOnDone(model, "model_override");
        return card;
    }

    private void saCommitOnDone(final EditText input,
                                final String key) {
        input.setOnEditorActionListener((v, actionId, ev) -> {
            if (actionId == EditorInfo.IME_ACTION_DONE) {
                saCommitField(input, key);
                return true;
            }
            return false;
        });
        input.setOnFocusChangeListener((v, hasFocus) -> {
            if (!hasFocus) saCommitField(input, key);
        });
    }

    private void saCommitField(EditText input, String key) {
        String value = input.getText().toString().trim();
        String old = saSettings.optString(key, "");
        if (value.equals(old)) return;
        try { saSettings.put(key, value); }
        catch (Exception ignored) {}
        if (!saveSubagentSettings(key)) {
            try { saSettings.put(key, old); }
            catch (Exception ignored) {}
            input.setText(old);
            Toast.makeText(this, "That change could not be saved.",
                Toast.LENGTH_LONG).show();
        } else {
            Core.nativeDiag("subagent settings: " + key + " saved");
        }
    }

    // The child runs card: every child run record the
    // core holds, newest first, one plain line each with
    // its parent link. This is the visible record surface
    // for the family; an empty store says so plainly.
    private LinearLayout saRunsCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText(SA_RUNS_TITLE);
        card.addView(title);
        StringBuilder body = new StringBuilder();
        try {
            JSONObject root = new JSONObject(Core.nativeSubagentRunsJson());
            JSONArray runs = root.optJSONArray("runs");
            if (runs == null || runs.length() == 0) {
                body.append("No subagent runs yet.");
            } else {
                for (int i = 0; i < runs.length(); i++) {
                    JSONObject run = runs.optJSONObject(i);
                    if (run == null) continue;
                    if (body.length() > 0) body.append("\n");
                    body.append(run.optString("name", "Subagent"))
                        .append(" [").append(run.optString("id", ""))
                        .append("]: ").append(run.optString("status", ""))
                        .append(" on ").append(run.optString("model", ""))
                        .append(", parent ")
                        .append(run.optString("parent_run_id", ""));
                }
            }
        } catch (Throwable t) {
            body.append("The subagent runs could not be read.");
        }
        TextView line = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        line.setText(body.toString());
        line.setLineSpacing(0, 1.3f);
        card.addView(line);
        return card;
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
