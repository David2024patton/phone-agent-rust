package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.net.URI;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The Settings destination module (0.36.134): the whole
 * Settings surface, pulled into the static frame's content
 * socket by AppShell, and hosted standalone by the thin
 * SettingsActivity wrapper for direct callers (its
 * EXTRA_TITLE lives there and is handed in). Its view is
 * built once and kept by the frame, so its scroll position
 * and any half-typed search survive section switches.
 *
 * The Settings screen, rebuilt to the reference structure in
 * docs/drift/02-settings.md: guide card, search field, the
 * "New section" button, the standalone "Assistant over other
 * apps" row, then the sections AI & models, Your assistant,
 * Integrations, Look & feel, Device & privacy, Data & sync,
 * and Help & about, with the reference row titles, subtitles,
 * and order. Every row either opens a real screen, opens an
 * honest SlotActivity naming the phase that brings the real
 * thing (or saying plainly that no phase in the plan covers
 * it), or runs a real action (update check, pulse switch, log
 * share).
 *
 * Since 0.36.149 the list wears the Gemini app's settings
 * shape, at David's order: one rounded card per section
 * under a muted heading, each row a plain drawn icon at the
 * left, its label, a hairline between rows, and the row's
 * control at the right (a real switch for the two switch
 * rows, the current value for the installation method
 * picker, a chevron for rows that open a page). The change
 * is presentation and grouping only: no setting's storage,
 * key, default, or behavior moved, and every row's action
 * is the one it always ran.
 *
 * Two deliberate deviations from the reference, kept by
 * standing rule: the "Auto pulse" row stays reachable in
 * Device & privacy because the telemetry pulse opt-out is
 * user-controllable, and "Share debug log" stays reachable
 * in Help & about. The guide card headline is "Learn
 * AlphaAide", our name, not the reference's.
 *
 * The palette and the menu's shape values for this screen
 * live in SettingsPalette; sizes shared with the rest of
 * the app come from UiTheme.
 */
public final class SettingsModule implements DestinationModule {

    private final Activity host;
    private final String titleExtra;
    private final ScrollView scroll;

    private static final String NO_PHASE = "No phase in the plan";

    /** Intent extra carrying the title this screen opens
     *  under. The home surface's sign-in button opens this
     *  screen (its Integrations section is the one list of
     *  everything the user can sign in to) with the title
     *  "Sign in"; with no extra the screen keeps its plain
     *  "Settings" title. The chat toolbar's sign-in button
     *  no longer uses this extra: it opens the dedicated
     *  SignInListActivity instead. */
    public static final String EXTRA_TITLE = "extra_title";

    /** One settings row, as data. The list is the screen.
     *  A row with a pickerValue is a picker: the value shows
     *  at the row's right in muted text, the way the Gemini
     *  settings show a picker's current pick, and the
     *  subtitle stays a plain description. */
    private static final class RowData {
        final int iconRes;
        final String title;
        final String subtitle;
        final Runnable action;
        final boolean isPulse;
        final boolean isUpdates;
        final boolean isReopen;
        final String pickerValue;

        RowData(int iconRes, String title, String subtitle,
                Runnable action) {
            this(iconRes, title, subtitle, action, false, false, false,
                null);
        }

        RowData(int iconRes, String title, String subtitle,
                Runnable action, boolean isPulse) {
            this(iconRes, title, subtitle, action, isPulse, false, false,
                null);
        }

        RowData(int iconRes, String title, String subtitle,
                Runnable action, boolean isPulse, boolean isUpdates) {
            this(iconRes, title, subtitle, action, isPulse, isUpdates,
                false, null);
        }

        RowData(int iconRes, String title, String subtitle,
                Runnable action, boolean isPulse, boolean isUpdates,
                boolean isReopen) {
            this(iconRes, title, subtitle, action, isPulse, isUpdates,
                isReopen, null);
        }

        RowData(int iconRes, String title, String subtitle,
                Runnable action, String pickerValue) {
            this(iconRes, title, subtitle, action, false, false, false,
                pickerValue);
        }

        RowData(int iconRes, String title, String subtitle,
                Runnable action, boolean isPulse, boolean isUpdates,
                boolean isReopen, String pickerValue) {
            this.iconRes = iconRes;
            this.title = title;
            this.subtitle = subtitle;
            this.action = action;
            this.isPulse = isPulse;
            this.isUpdates = isUpdates;
            this.isReopen = isReopen;
            this.pickerValue = pickerValue;
        }

        boolean matches(String query) {
            if (query.isEmpty()) return true;
            String q = query.toLowerCase(Locale.US);
            return title.toLowerCase(Locale.US).contains(q)
                || subtitle.toLowerCase(Locale.US).contains(q)
                || (pickerValue != null
                    && pickerValue.toLowerCase(Locale.US).contains(q));
        }
    }

    /** One named section: a muted header plus its rows,
     *  rendered as one rounded card. An empty header means
     *  the card stands alone with no header above it. */
    private static final class Section {
        final String header;
        final List<RowData> rows = new ArrayList<>();

        Section(String header) {
            this.header = header;
        }

        boolean headerMatches(String query) {
            if (query.isEmpty()) return true;
            return header.toLowerCase(Locale.US)
                .contains(query.toLowerCase(Locale.US));
        }
    }

    private final List<Section> sections = new ArrayList<>();
    // The deep settings search index (KG40, 0.36.96),
    // built lazily from the sections below plus the
    // derived and declared control entries, and dropped
    // whenever the sections are rebuilt.
    private SettingsSearchIndex searchIndex;
    private LinearLayout listHost;
    private Switch pulseSwitch;
    private Switch reopenSwitch;
    private Updater updater;
    // The Updates row's live state views, held as fields the
    // way the pulse row holds its state view, so the row can be
    // updated in place from the updater's persisted plus live
    // state without rebuilding the list.
    private TextView updatesSub;
    private TextView updatesState;
    private PercentBar updatesBar;
    private String updatesFeedSubtitle = "";
    private final android.os.Handler updatesPoller =
        new android.os.Handler(android.os.Looper.getMainLooper());
    private final Runnable updatesPollTick = new Runnable() {
        @Override public void run() {
            refreshUpdatesRow();
            updatesPoller.postDelayed(this, UpdatePrompt.POLL_MS);
        }
    };

    /** Shown in the socket (or the wrapper resumed): the
     *  job this screen's onResume did as its own activity.
     *  Custom sections (NG31) can change on their own
     *  screen, so the list is rebuilt on return, and the
     *  updates row poller runs only while visible. */
    @Override
    public void onShow() {
        if (listHost != null) {
            sections.clear();
            searchIndex = null;
            buildSections();
            rebuildList("");
        }
        refreshUpdatesRow();
        updatesPoller.removeCallbacks(updatesPollTick);
        updatesPoller.postDelayed(updatesPollTick, UpdatePrompt.POLL_MS);
    }

    /** Out of the socket (or the wrapper paused): the
     *  updates poller stops with the screen. */
    @Override
    public void onHide() {
        updatesPoller.removeCallbacks(updatesPollTick);
    }

    @Override public String section() { return BottomNavPolicy.SETTINGS; }

    @Override public View view() { return scroll; }

    public SettingsModule(Activity host, String titleExtra) {
        this.host = host;
        this.titleExtra = titleExtra;
        Core.nativeDiag("settings module built");
        buildSections();

        scroll = new ScrollView(host);
        scroll.setBackgroundColor(SettingsPalette.COLOR_BG);
        LinearLayout root = new LinearLayout(host);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(SettingsPalette.COLOR_BG);
        int pad = UiTheme.dp(host, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        String title = titleExtra;
        root.addView(BackBar.build(host,
            title == null || title.isEmpty() ? "Settings" : title,
            SettingsPalette.COLOR_TEXT));
        root.addView(guideCard());
        root.addView(searchRow());
        root.addView(newSectionButton());

        listHost = new LinearLayout(host);
        listHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(listHost);
        rebuildList("");
    }

    private LinearLayout guideCard() {
        LinearLayout card = new LinearLayout(host);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(UiTheme.rounded(host,
            SettingsPalette.COLOR_GUIDE_FILL,
            SettingsPalette.GUIDE_RADIUS));
        int p = UiTheme.dp(host, UiTheme.PAD_CARD);
        card.setPadding(p, p, p, p);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.setMargins(0, UiTheme.dp(host, UiTheme.GAP), 0, 0);
        card.setLayoutParams(clp);

        LinearLayout topRow = new LinearLayout(host);
        topRow.setOrientation(LinearLayout.HORIZONTAL);
        topRow.setGravity(Gravity.CENTER_VERTICAL);

        LinearLayout tile = new LinearLayout(host);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(host,
            SettingsPalette.COLOR_GUIDE_TILE,
            SettingsPalette.GUIDE_TILE_RADIUS));
        int tileSize = UiTheme.dp(host,
            SettingsPalette.GUIDE_TILE_SIZE);
        tile.setLayoutParams(new LinearLayout.LayoutParams(
            tileSize, tileSize));
        tile.addView(UiTheme.iconView(host, R.drawable.ic_book,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_ON_ACCENT));
        topRow.addView(tile);

        TextView pace = UiTheme.text(host, UiTheme.TEXT_NOTE,
            SettingsPalette.COLOR_TEXT, false);
        pace.setText("Your guide, at your pace");
        LinearLayout.LayoutParams paceLp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        paceLp.setMargins(UiTheme.dp(host, UiTheme.GAP), 0, 0, 0);
        pace.setLayoutParams(paceLp);
        topRow.addView(pace);

        ImageView arrow = UiTheme.iconView(host,
            R.drawable.ic_arrow_up, UiTheme.ICON_GLYPH,
            SettingsPalette.COLOR_TEXT);
        arrow.setRotation(90f);
        topRow.addView(arrow);
        card.addView(topRow);

        TextView headline = UiTheme.text(host, 24f,
            SettingsPalette.COLOR_TEXT, true);
        headline.setText("Learn Alpha83");
        LinearLayout.LayoutParams hlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        hlp.setMargins(0, UiTheme.dp(host, UiTheme.GAP), 0, 0);
        headline.setLayoutParams(hlp);
        card.addView(headline);

        TextView body = UiTheme.text(host, UiTheme.TEXT_NOTE,
            SettingsPalette.COLOR_TEXT, false);
        body.setText("Friendly, step-by-step guides to everything "
            + "you can do here.");
        body.setLineSpacing(0, 1.3f);
        card.addView(body);

        card.setOnClickListener(v -> {
            Core.nativeDiag("settings: guide card tapped");
            host.startActivity(new Intent(host, GuideActivity.class));
        });
        return card;
    }

    private LinearLayout searchRow() {
        LinearLayout row = new LinearLayout(host);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setBackground(UiTheme.pill(host,
            SettingsPalette.COLOR_SEARCH_FILL));
        int h = UiTheme.dp(host, 14);
        int v = UiTheme.dp(host, 6);
        row.setPadding(h, v, h, v);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.setMargins(0, UiTheme.dp(host, UiTheme.GAP), 0, 0);
        row.setLayoutParams(rlp);

        ImageView searchIcon = UiTheme.iconView(host,
            R.drawable.ic_search, UiTheme.ICON_GLYPH,
            SettingsPalette.COLOR_MUTED);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
            UiTheme.dp(host, UiTheme.ICON_GLYPH),
            UiTheme.dp(host, UiTheme.ICON_GLYPH));
        ilp.setMargins(0, 0, UiTheme.dp(host, UiTheme.GAP), 0);
        searchIcon.setLayoutParams(ilp);
        row.addView(searchIcon);

        EditText input = new EditText(host);
        input.setHint("Search settings");
        input.setTextColor(SettingsPalette.COLOR_TEXT);
        input.setHintTextColor(SettingsPalette.COLOR_MUTED);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setBackground(null);
        input.setSingleLine(true);
        input.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        input.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s,
                    int start, int before, int count) {
                rebuildList(s == null ? "" : s.toString().trim());
            }
            @Override public void afterTextChanged(Editable s) {}
        });
        row.addView(input);
        return row;
    }

    // The "New section" pill (NG31): asks for a name, then
    // creates a real custom section in the settings store
    // and opens it. Caps and validation live in Rust.
    private LinearLayout newSectionButton() {
        LinearLayout btn = new LinearLayout(host);
        btn.setOrientation(LinearLayout.HORIZONTAL);
        btn.setGravity(Gravity.CENTER);
        btn.setBackground(UiTheme.pill(host,
            SettingsPalette.COLOR_GUIDE_FILL));
        int v = UiTheme.dp(host, 12);
        btn.setPadding(0, v, 0, v);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.setMargins(0, UiTheme.dp(host, UiTheme.GAP), 0, 0);
        btn.setLayoutParams(blp);

        ImageView plus = UiTheme.iconView(host, R.drawable.ic_plus,
            UiTheme.ICON_GLYPH, SettingsPalette.COLOR_TEXT);
        LinearLayout.LayoutParams plp = new LinearLayout.LayoutParams(
            UiTheme.dp(host, UiTheme.ICON_GLYPH),
            UiTheme.dp(host, UiTheme.ICON_GLYPH));
        plp.setMargins(0, 0, UiTheme.dp(host, UiTheme.GAP), 0);
        plus.setLayoutParams(plp);
        btn.addView(plus);

        TextView label = UiTheme.text(host, UiTheme.TEXT_BODY,
            SettingsPalette.COLOR_TEXT, false);
        label.setText("New section");
        btn.addView(label);

        btn.setOnClickListener(view -> {
            final EditText nameIn = new EditText(host);
            nameIn.setHint("Section name");
            new android.app.AlertDialog.Builder(host)
                .setTitle("New section")
                .setView(nameIn)
                .setNegativeButton("Cancel", null)
                .setPositiveButton("Create", (d, w) -> {
                    String name = nameIn.getText().toString().trim();
                    if (name.isEmpty()) {
                        Toast.makeText(host, "Name is blank",
                            Toast.LENGTH_SHORT).show();
                        return;
                    }
                    String id = Core.nativeCustomSectionCreate(name, "TUNE");
                    if (id == null || id.isEmpty()) {
                        Toast.makeText(host, "Section not created",
                            Toast.LENGTH_SHORT).show();
                        return;
                    }
                    Core.nativePulse("custom_section_created");
                    Core.nativeDiag("custom section created");
                    sections.clear();
                    searchIndex = null;
                    buildSections();
                    rebuildList("");
                    CustomSectionActivity.open(host, id);
                })
                .show();
        });
        return btn;
    }

    private void buildSections() {
        Section standalone = new Section("");
        standalone.rows.add(new RowData(R.drawable.ic_hand,
            "Assistant over other apps",
            "The floating panel, its availability check, and Live Mode",
            () -> host.startActivity(new Intent(host,
                LiveActivity.class))));
        sections.add(standalone);

        Section ai = new Section("AI & models");
        ai.rows.add(new RowData(R.drawable.ic_nodes,
            "Models & providers",
            "Connections, models and fallback routing",
            () -> host.startActivity(new Intent(host,
                ModelsProvidersActivity.class))));
        ai.rows.add(new RowData(R.drawable.ic_person,
            "Connected accounts",
            "Connect your ChatGPT account",
            () -> host.startActivity(new Intent(host,
                ChatGptActivity.class))));
        ai.rows.add(new RowData(R.drawable.ic_chip,
            "Local models",
            "Choose and manage models that run on your phone",
            () -> {
                Intent i = new Intent(host, OnboardingActivity.class);
                i.putExtra(OnboardingActivity.EXTRA_PICK_ONLY, true);
                host.startActivity(i);
            }));
        ai.rows.add(new RowData(R.drawable.ic_router,
            "9Router",
            "Install and manage a local model router",
            () -> SlotActivity.open(host, "9Router", NO_PHASE,
                "Installing and managing a local model router is "
                    + "not in the plan yet. The router the plan "
                    + "does name, in Phase 2, is a different "
                    + "feature: it routes chats between providers, "
                    + "and its settings live with Models & "
                    + "providers.")));
        sections.add(ai);

        Section assistant = new Section("Your assistant");
        assistant.rows.add(new RowData(R.drawable.ic_chat,
            "Assistant settings",
            "Instructions, memory, and image settings, and "
                + "where each lives",
            () -> SlotActivity.open(host, "Assistant settings", NO_PHASE,
                "There is no single assistant settings screen. "
                    + "Standing instructions for a chat are set "
                    + "on its Pro, under the Pros row. What the "
                    + "assistant remembers is under Memory. Image "
                    + "handling (read text in images, photos and "
                    + "audio) is under Models & providers. There "
                    + "is one startup behavior setting, the "
                    + "Reopen last conversation switch directly "
                    + "below: on, the app opens back onto the "
                    + "conversation you were last in.")));
        assistant.rows.add(new RowData(R.drawable.ic_chat,
            "Reopen last conversation",
            "Open back onto the conversation you were last "
                + "in when the app starts",
            this::toggleReopen, false, false, true));
        assistant.rows.add(new RowData(R.drawable.ic_person,
            "Pros",
            "Named presets: brain, prompt and strictness for new chats",
            () -> host.startActivity(new Intent(host,
                PalsActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_code,
            "Coding",
            "Agent, tools, and workspace settings, and where "
                + "each lives",
            () -> SlotActivity.open(host, "Coding", NO_PHASE,
                "Chat tools holds the tool and workspace "
                    + "switches. Approvals holds the permission "
                    + "rung and the auto-continue switch. Eyes "
                    + "and screen reading and Hands and acting "
                    + "hold the device settings. The agent "
                    + "behavior values (step ceiling, turn token "
                    + "budget, compaction) are named settings in "
                    + "the app settings file and are shown "
                    + "read-only in a chat's Context and limits "
                    + "sheet.")));
        assistant.rows.add(new RowData(R.drawable.ic_code,
            "Snippets",
            "Your saved prompts, each invoked in a chat by its slash name",
            () -> host.startActivity(new Intent(host,
                SnippetsActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_code,
            "Chat tools",
            "Small tools the assistant can use, each with its own switch.",
            () -> host.startActivity(new Intent(host,
                ToolsActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_image,
            "Eyes and screen reading",
            "Let the assistant read the screen and take screenshots, with blocked apps always masked.",
            () -> host.startActivity(new Intent(host,
                PerceptionActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_hand,
            "Hands and acting",
            "Let the assistant tap, type, and open apps, with your permission rules",
            () -> host.startActivity(new Intent(host,
                HandsActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_brain,
            "Memory",
            "What the assistant remembers, recalls, and can forget",
            () -> host.startActivity(new Intent(host,
                MemoryActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_image,
            "Read text in images",
            "For models that cannot see images, the text in "
                + "your pictures and screenshots is read on "
                + "this phone and sent instead. Works offline.",
            () -> host.startActivity(new Intent(host,
                ImageTextActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_code,
            "Loop extras",
            "Steering messages, side questions, subagents, and goals with a judge, for a running task",
            () -> host.startActivity(new Intent(host,
                LoopExtrasActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_code,
            "Workspace config",
            "The workspace harness.json document, its trust"
                + " fingerprint, and what it layers over the"
                + " app settings",
            () -> host.startActivity(new Intent(host,
                WorkspaceConfigActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_book,
            "Playbooks",
            "Short guides the assistant loads for an app or a job, only with your approval",
            () -> host.startActivity(new Intent(host,
                SkillsActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_book,
            "Marketplace",
            "Browse skills and plugins from the configured catalog and install them into Playbooks",
            () -> host.startActivity(new Intent(host,
                MarketplaceActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_mic,
            "Voice & speech",
            "Speech recognition, text-to-speech and voice providers",
            () -> host.startActivity(new Intent(host,
                VoiceActivity.class))));
        assistant.rows.add(new RowData(R.drawable.ic_wave,
            "Live Mode",
            "Hands-free voice planning beside the chat, plus the floating panel",
            () -> host.startActivity(new Intent(host,
                LiveActivity.class))));
        sections.add(assistant);

        Section integrations = new Section("Integrations");
        integrations.rows.add(new RowData(R.drawable.ic_globe,
            "Web search",
            "Search switch and endpoint, in Chat tools",
            () -> host.startActivity(new Intent(host,
                ToolsActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_layers,
            "Connected tools",
            "Add and configure MCP servers",
            () -> host.startActivity(new Intent(host,
                McpActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_globe,
            "Environment",
            "Code index, plugins, doctor, and environment status",
            () -> host.startActivity(new Intent(host,
                EnvDiagActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_code,
            "Terminal & environment",
            "The Linux environment: install, update, repair",
            () -> host.startActivity(new Intent(host,
                LinuxEnvActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_logo_github,
            "GitHub",
            "Sign-in and read tools are here. Writing stays "
                + "locked until approvals.",
            () -> host.startActivity(new Intent(host,
                GithubActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_globe,
            "Telegram",
            "Remote control from a paired private chat",
            () -> host.startActivity(new Intent(host,
                TelegramActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_logo_gitlab,
            "GitLab",
            "Device sign-in and read tools. Works with "
                + "gitlab.com or your own instance.",
            () -> host.startActivity(new Intent(host,
                GitlabActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_logo_forgejo,
            "Forgejo",
            "Forgejo, Gitea and Codeberg. Browser or token "
                + "sign-in, read tools only.",
            () -> host.startActivity(new Intent(host,
                ForgejoActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_logo_bitbucket,
            "Bitbucket",
            "API token sign-in and read tools. No OAuth "
                + "secret ships in this app.",
            () -> host.startActivity(new Intent(host,
                BitbucketActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_logo_azuredevops,
            "Azure DevOps",
            "Personal access token sign-in. Reads repos and "
                + "work items.",
            () -> host.startActivity(new Intent(host,
                AzureActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_logo_sourcehut,
            "SourceHut",
            "Token sign-in. Reads your profile and git "
                + "repositories only.",
            () -> host.startActivity(new Intent(host,
                SourcehutActivity.class))));
        integrations.rows.add(new RowData(R.drawable.ic_plane,
            "Telegram",
            "Continue chats and edit projects from your paired bot",
            () -> SlotActivity.open(host, "Telegram", "Phase 12",
                "Later connectors arrive one at a time in "
                    + "Phase 12, in the order picked for them. "
                    + "Telegram is not named there yet, so this "
                    + "row is a slot until it is picked.")));
        sections.add(integrations);

        Section look = new Section("Look & feel");
        look.rows.add(new RowData(R.drawable.ic_image,
            "Appearance",
            "Workspace layout, theme and colors",
            () -> SlotActivity.open(host, "Appearance", NO_PHASE,
                "Layout, theme, and color choices are not in "
                    + "the plan yet. This screen already follows "
                    + "the reference light face; the rest of the "
                    + "app keeps its dark face until a theme "
                    + "choice is built.")));
        look.rows.add(new RowData(R.drawable.ic_speak,
            "App language",
            "Choose a language or help translate the app",
            () -> SlotActivity.open(host, "App language", NO_PHASE,
                "Language choices and translation help are not "
                    + "in the plan yet. The app ships in English "
                    + "today.")));
        look.rows.add(new RowData(R.drawable.ic_bolt,
            "AH Rumble",
            "Haptic pulses as chats think, call tools and finish",
            () -> SlotActivity.open(host, "AH Rumble", NO_PHASE,
                "Haptic pulses during chats are not in the plan "
                    + "yet. This is about vibration you feel, not "
                    + "the diagnostic pulse, which has its own "
                    + "switch in Device & privacy.")));
        sections.add(look);

        Section device = new Section("Device & privacy");
        device.rows.add(new RowData(R.drawable.ic_shield,
            "Approvals and blocked apps",
            "The permission rung, standing answers and the "
                + "apps the assistant may never use",
            () -> host.startActivity(new Intent(host,
                ApprovalsActivity.class))));
        device.rows.add(new RowData(R.drawable.ic_shield,
            "Privacy & security",
            "App lock, biometrics and screenshot access",
            () -> SlotActivity.open(host, "Privacy & security",
                NO_PHASE,
                "App lock, biometrics, and screenshot access are "
                    + "not in the plan yet. The approvals fence in "
                    + "Phase 7 covers what the assistant may do, "
                    + "not locking the app itself.")));
        device.rows.add(new RowData(R.drawable.ic_clock,
            "Background & notifications",
            "Background work and notifications, and where "
                + "they are set",
            () -> SlotActivity.open(host,
                "Background & notifications", NO_PHASE,
                "The hands' background work switch and battery "
                    + "floor are on the Hands and acting screen. "
                    + "Notifications are controlled by Android: "
                    + "the app asks for the notification "
                    + "permission during setup, and the system "
                    + "app settings hold the switch. Downloads "
                    + "and voice sessions run as foreground "
                    + "services with their own notifications.")));
        device.rows.add(new RowData(R.drawable.ic_shield,
            "Privilege bridge",
            "Pair from inside Alpha83 and start its own "
                + "privileged server, with the restart after "
                + "a reboot and the honest limits",
            () -> host.startActivity(new Intent(host,
                PrivilegeActivity.class))));
        device.rows.add(new RowData(R.drawable.ic_folder,
            "Storage",
            "Shared tools, file usage and safe cleanup",
            () -> SlotActivity.open(host, "Storage", NO_PHASE,
                "A storage screen for shared tools, file usage, "
                    + "and safe cleanup is not in the plan yet. "
                    + "The Phase 3 storage gate only checks that "
                    + "a model file fits before it downloads.")));
        // Deliberate deviation, kept by standing rule: the
        // telemetry pulse opt-out stays reachable here.
        device.rows.add(new RowData(R.drawable.ic_privacy_pulse,
            "Auto pulse",
            "Small diagnostic pings to our own collector. "
                + "Never chat content.",
            this::togglePulse, true));
        sections.add(device);

        Section data = new Section("Data & sync");
        data.rows.add(new RowData(R.drawable.ic_archive,
            "Backups",
            "Settings and chat backup and restore",
            () -> host.startActivity(new Intent(host,
                BackupsActivity.class))));
        data.rows.add(new RowData(R.drawable.ic_branch,
            "FTP / SFTP sync",
            "Preview uploads and downloads between a local "
                + "workspace and a remote folder",
            () -> SlotActivity.open(host, "FTP / SFTP sync",
                NO_PHASE,
                "Syncing a workspace with a remote folder over "
                    + "FTP or SFTP is not in the plan yet.")));
        data.rows.add(new RowData(R.drawable.ic_layers,
            "FTP server",
            "Share a selected workspace with an FTP client",
            () -> SlotActivity.open(host, "FTP server", NO_PHASE,
                "Sharing a workspace from the phone with an FTP "
                    + "client is not in the plan yet.")));
        data.rows.add(new RowData(R.drawable.ic_context,
            "Usage",
            "Token usage, costs and activity over time",
            () -> host.startActivity(new android.content.Intent(
                host, UsageActivity.class))));
        sections.add(data);

        Section help = new Section("Help & about");
        help.rows.add(new RowData(R.drawable.ic_gear,
            "Troubleshooting",
            "Check connections, permissions and device tools",
            () -> SlotActivity.open(host, "Troubleshooting",
                NO_PHASE,
                "A troubleshooting screen that checks "
                    + "connections, permissions, and device tools "
                    + "is not in the plan yet. The diagnostic log "
                    + "share at the bottom of this section is the "
                    + "check that exists today.")));
        help.rows.add(new RowData(R.drawable.ic_terminal,
            "Provider request log",
            "Capture what is sent to your providers, inspect "
                + "errors and streaming responses.",
            () -> SlotActivity.open(host, "Provider request log",
                NO_PHASE,
                "The provider request log surface is not built "
                    + "yet. Provider requests are written to the "
                    + "on-device diagnostics with secrets "
                    + "redacted, and the Share debug log row below "
                    + "sends that log.")));
        help.rows.add(new RowData(R.drawable.ic_check,
            "Setup guide",
            "Revisit the app setup steps",
            () -> host.startActivity(new Intent(host,
                OnboardingActivity.class))));
        updatesFeedSubtitle = updatesSubtitle();
        help.rows.add(new RowData(R.drawable.ic_download,
            "Updates",
            updatesFeedSubtitle,
            this::checkForUpdates, false, true));
        // The install-method choice (NG35): the original's
        // dropdown under the update surface, with its four
        // values and labels. Since 0.36.149 the row is a
        // picker in the Gemini shape: the subtitle describes
        // it and the current pick shows at the right.
        help.rows.add(new RowData(R.drawable.ic_download,
            UpdateInstallMethod.HEADER,
            "How updates are installed on this phone",
            this::chooseInstallMethod,
            UpdateInstallMethod.get(host).label));
        help.rows.add(new RowData(R.drawable.ic_star,
            "About",
            "Version, license, credits and links",
            () -> SlotActivity.open(host, "About", NO_PHASE,
                aboutBody())));
        // Deliberate deviation, kept by standing rule: the
        // debug log share stays reachable here.
        help.rows.add(new RowData(R.drawable.ic_file,
            "Share debug log",
            "Send the on-device diagnostic log",
            () -> DiagShare.share(host)));
        sections.add(help);

        // Custom sections (NG31): the user's own sections,
        // from the settings store, beside the built ins.
        try {
            org.json.JSONObject all = new org.json.JSONObject(
                Core.nativeCustomSectionsJson());
            org.json.JSONArray arr = all.optJSONArray("sections");
            if (arr != null && arr.length() > 0) {
                Section yours = new Section("Your sections");
                for (int i = 0; i < arr.length(); i++) {
                    org.json.JSONObject s = arr.getJSONObject(i);
                    final String id = s.optString("id");
                    String name = s.optString("name");
                    org.json.JSONArray entries = s.optJSONArray("entries");
                    int n = entries == null ? 0 : entries.length();
                    yours.rows.add(new RowData(R.drawable.ic_star,
                        name,
                        n + (n == 1 ? " entry" : " entries"),
                        () -> CustomSectionActivity.open(host, id)));
                }
                sections.add(yours);
            }
        } catch (Exception e) {
            Core.nativeDiag("settings: custom sections read failed: "
                + e.getClass().getSimpleName());
        }
    }

    private String aboutBody() {
        String version = "";
        try {
            PackageInfo info = host.getPackageManager()
                .getPackageInfo(host.getPackageName(), 0);
            if (info.versionName != null
                    && !info.versionName.isEmpty()) {
                version = " This build is Alpha83 "
                    + info.versionName + ".";
            }
        } catch (Exception ignored) {}
        return "A full About screen with version, license, "
            + "credits, and links is not in the plan yet."
            + version;
    }

    private void rebuildList(String query) {
        if (listHost == null) return;
        listHost.removeAllViews();
        pulseSwitch = null;
        reopenSwitch = null;
        updatesSub = null;
        updatesState = null;
        updatesBar = null;
        // Deep settings search (KG40, 0.36.96): with a
        // query and the deep index switched on, the list
        // renders the index's results (pages plus the
        // controls inside them) instead of filtering the
        // top-level rows. With the switch off, the list
        // keeps the old filter behavior below.
        if (query != null && !query.trim().isEmpty()
                && SettingsSearchIndex.config().enabled) {
            rebuildSearchResults(query.trim());
            return;
        }
        for (Section section : sections) {
            boolean headerHit = section.headerMatches(query);
            List<RowData> visible = new ArrayList<>();
            for (RowData row : section.rows) {
                if (headerHit || row.matches(query)) {
                    visible.add(row);
                }
            }
            if (visible.isEmpty()) continue;
            if (!section.header.isEmpty()) {
                TextView header = UiTheme.text(host,
                    UiTheme.TEXT_NOTE,
                    SettingsPalette.COLOR_MUTED, false);
                header.setText(section.header);
                LinearLayout.LayoutParams hlp =
                    new LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT,
                        LinearLayout.LayoutParams.WRAP_CONTENT);
                hlp.setMargins(UiTheme.dp(host, UiTheme.PAD_CARD),
                    UiTheme.dp(host,
                        SettingsPalette.SECTION_HEAD_TOP),
                    0, UiTheme.dp(host,
                        SettingsPalette.SECTION_HEAD_BOTTOM));
                header.setLayoutParams(hlp);
                listHost.addView(header);
            }
            LinearLayout group = new LinearLayout(host);
            group.setOrientation(LinearLayout.VERTICAL);
            group.setBackground(UiTheme.rounded(host,
                SettingsPalette.COLOR_GROUP,
                SettingsPalette.GROUP_RADIUS));
            LinearLayout.LayoutParams glp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            glp.setMargins(0, section.header.isEmpty()
                    ? UiTheme.dp(host, UiTheme.GAP) : 0,
                0, UiTheme.dp(host, UiTheme.GAP));
            group.setLayoutParams(glp);
            for (int i = 0; i < visible.size(); i++) {
                if (i > 0) group.addView(hairline());
                group.addView(buildRow(visible.get(i)));
            }
            listHost.addView(group);
        }
    }

    // The deep search index, built once per sections
    // build: page entries from the sections' own rows (the
    // row's title, subtitle, and tap action, read off the
    // row as built, plus a picker row's current value),
    // plus the derived and declared control
    // entries SettingsSearchIndex adds.
    private SettingsSearchIndex searchIndex() {
        if (searchIndex != null) return searchIndex;
        List<SettingsDestination> pages = new ArrayList<>();
        for (Section section : sections) {
            for (RowData row : section.rows) {
                // A picker row's searchable text carries its
                // current value, as it did when the value was
                // the row's subtitle before 0.36.149: searching
                // the value's name still finds the row.
                String searchable = row.pickerValue != null
                    ? row.subtitle + " \u00b7 " + row.pickerValue
                    : row.subtitle;
                pages.add(SettingsDestination.actionEntry(
                    row.title, searchable, pageKeyFor(row),
                    row.title, row.action));
            }
        }
        searchIndex = SettingsSearchIndex.build(pages);
        return searchIndex;
    }

    // The page key a top-level row opens, by row title.
    // Only used to group a control entry with its page
    // (so the page steps aside when its own control
    // matched) and to name the destination on diag counts;
    // the row's own action stays the authority for what a
    // tap does.
    private String pageKeyFor(RowData row) {
        switch (row.title) {
            case "Chat tools":
                return SettingsDestination.PAGE_TOOLS;
            case "Voice & speech":
                return SettingsDestination.PAGE_VOICE;
            case "Models & providers":
                return SettingsDestination.PAGE_MODELS;
            case "Local models":
            case "Setup guide":
                return SettingsDestination.PAGE_ONBOARDING;
            case "Pros":
                return SettingsDestination.PAGE_PALS;
            case "Eyes and screen reading":
                return SettingsDestination.PAGE_PERCEPTION;
            case "Hands and acting":
                return SettingsDestination.PAGE_HANDS;
            case "Memory":
                return SettingsDestination.PAGE_MEMORY;
            case "Workspace config":
                return SettingsDestination.PAGE_WORKSPACE_CONFIG;
            case "Playbooks":
                return SettingsDestination.PAGE_SKILLS;
            case "Approvals and blocked apps":
                return SettingsDestination.PAGE_APPROVALS;
            case "GitHub":
                return SettingsDestination.PAGE_GITHUB;
            case "GitLab":
                return SettingsDestination.PAGE_GITLAB;
            case "Forgejo":
                return SettingsDestination.PAGE_FORGEJO;
            case "Bitbucket":
                return SettingsDestination.PAGE_BITBUCKET;
            case "Azure DevOps":
                return SettingsDestination.PAGE_AZURE;
            case "SourceHut":
                return SettingsDestination.PAGE_SOURCEHUT;
            default:
                return SettingsDestination.PAGE_SLOT;
        }
    }

    // Render the deep index's results for a query: one
    // grouped block of result rows, each showing its
    // title and, for a control, its path (page, then the
    // sections holding it) with its description, the
    // original's result shape. Choosing a control opens
    // its page with the anchor and within extras; choosing
    // a page runs the row's own action.
    private void rebuildSearchResults(String query) {
        List<SettingsDestination> results =
            searchIndex().search(query);
        Core.nativeDiag("settings search: " + results.size()
            + " results");
        if (results.isEmpty()) {
            TextView empty = UiTheme.text(host, UiTheme.TEXT_BODY,
                SettingsPalette.COLOR_MUTED, false);
            empty.setText("No settings match your search.");
            LinearLayout.LayoutParams elp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            elp.setMargins(UiTheme.dp(host, UiTheme.GAP),
                UiTheme.dp(host, UiTheme.GAP), 0, 0);
            empty.setLayoutParams(elp);
            listHost.addView(empty);
            return;
        }
        LinearLayout group = new LinearLayout(host);
        group.setOrientation(LinearLayout.VERTICAL);
        group.setBackground(UiTheme.rounded(host,
            SettingsPalette.COLOR_GROUP,
            SettingsPalette.GROUP_RADIUS));
        LinearLayout.LayoutParams glp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        glp.setMargins(0, UiTheme.dp(host, UiTheme.GAP), 0,
            UiTheme.dp(host, UiTheme.GAP));
        group.setLayoutParams(glp);
        for (int i = 0; i < results.size(); i++) {
            if (i > 0) group.addView(hairline());
            group.addView(buildSearchRow(results.get(i)));
        }
        listHost.addView(group);
    }

    // One hairline between two rows inside a card: a single
    // pixel line in the palette's hairline color, starting
    // under the labels so the icons keep a clean column.
    private View hairline() {
        View line = new View(host);
        line.setBackgroundColor(SettingsPalette.COLOR_HAIRLINE);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 1);
        lp.setMargins(UiTheme.dp(host,
            SettingsPalette.HAIRLINE_LEFT), 0, 0, 0);
        line.setLayoutParams(lp);
        return line;
    }

    // A row's leading icon: the plain drawn glyph, no tile
    // behind it, in the menu's text color, the Gemini shape.
    private ImageView rowIcon(int iconRes) {
        ImageView icon = UiTheme.iconView(host, iconRes,
            UiTheme.ICON_GLYPH, SettingsPalette.COLOR_TEXT);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
            UiTheme.dp(host, UiTheme.ICON_GLYPH),
            UiTheme.dp(host, UiTheme.ICON_GLYPH));
        ilp.setMargins(0, 0, UiTheme.dp(host, UiTheme.GAP), 0);
        icon.setLayoutParams(ilp);
        return icon;
    }

    // A switch row's switch: it shows the setting's state
    // and nothing more. The row itself takes the tap and
    // runs the toggle, so the switch is not clickable; its
    // state is set from the core value when the row is built
    // and again by the toggle when the value changes.
    private Switch switchFor(boolean on) {
        Switch sw = new Switch(host);
        sw.setChecked(on);
        sw.setClickable(false);
        sw.setFocusable(false);
        return sw;
    }

    // One search result row: plain search icon, title and
    // subtitle (the path for a control), chevron.
    private View buildSearchRow(final SettingsDestination dest) {
        LinearLayout card = new LinearLayout(host);
        card.setOrientation(LinearLayout.HORIZONTAL);
        card.setGravity(Gravity.CENTER_VERTICAL);
        int h = UiTheme.dp(host, UiTheme.PAD_CARD);
        int v = UiTheme.dp(host, UiTheme.ROW_PAD_V);
        card.setPadding(h, v, h, v);
        card.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));

        card.addView(rowIcon(R.drawable.ic_search));

        LinearLayout col = new LinearLayout(host);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView title = UiTheme.text(host, UiTheme.TEXT_BODY,
            SettingsPalette.COLOR_TEXT, false);
        title.setText(dest.title);
        col.addView(title);
        TextView sub = UiTheme.text(host, UiTheme.TEXT_SMALL,
            SettingsPalette.COLOR_MUTED, false);
        sub.setText(dest.subtitle);
        col.addView(sub);
        card.addView(col);

        card.addView(UiTheme.iconView(host,
            R.drawable.ic_chev_right, UiTheme.ICON_GLYPH,
            SettingsPalette.COLOR_MUTED));
        card.setOnClickListener(view -> {
            Core.nativeDiag("settings search: result chosen");
            Core.nativePulse("settings_search_open");
            dest.open(host);
        });
        return card;
    }

    // One row inside its section's card, in the Gemini
    // shape: plain drawn icon at the left, title and
    // subtitle column, and the row's control at the right:
    // a switch for the two switch rows, the current value
    // and a chevron for a picker row, a chevron for a row
    // that opens a page.
    private View buildRow(final RowData row) {
        LinearLayout card = new LinearLayout(host);
        card.setOrientation(LinearLayout.HORIZONTAL);
        card.setGravity(Gravity.CENTER_VERTICAL);
        int h = UiTheme.dp(host, UiTheme.PAD_CARD);
        int v = UiTheme.dp(host, UiTheme.ROW_PAD_V);
        card.setPadding(h, v, h, v);
        card.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));

        card.addView(rowIcon(row.iconRes));

        LinearLayout col = new LinearLayout(host);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView title = UiTheme.text(host, UiTheme.TEXT_BODY,
            SettingsPalette.COLOR_TEXT, false);
        title.setText(row.title);
        col.addView(title);
        TextView sub = UiTheme.text(host, UiTheme.TEXT_SMALL,
            SettingsPalette.COLOR_MUTED, false);
        sub.setText(row.subtitle);
        col.addView(sub);
        if (row.isUpdates) {
            // The mirrored updater state: a state line and a
            // real progress bar under the feed door subtitle,
            // updated in place by refreshUpdatesRow(). Hidden
            // while the updater is idle.
            updatesSub = sub;
            updatesState = UiTheme.text(host, UiTheme.TEXT_SMALL,
                SettingsPalette.COLOR_TEXT, false);
            updatesState.setVisibility(View.GONE);
            col.addView(updatesState);
            // The percent rides on the bar itself
            // (0.36.146), same as the update dialog.
            updatesBar = new PercentBar(host);
            updatesBar.setProgressTintList(
                android.content.res.ColorStateList.valueOf(
                    UiTheme.COLOR_ACCENT));
            LinearLayout.LayoutParams blp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            blp.topMargin = UiTheme.dp(host, UiTheme.GAP);
            updatesBar.setLayoutParams(blp);
            updatesBar.setVisibility(View.GONE);
            col.addView(updatesBar);
            refreshUpdatesRow();
        }
        card.addView(col);

        if (row.isPulse) {
            pulseSwitch = switchFor(Core.nativePulseIsOn());
            card.addView(pulseSwitch);
        } else if (row.isReopen) {
            reopenSwitch = switchFor(
                Core.nativeReopenLastConversationEnabled());
            card.addView(reopenSwitch);
        } else if (row.pickerValue != null) {
            TextView value = UiTheme.text(host, UiTheme.TEXT_BODY,
                SettingsPalette.COLOR_MUTED, false);
            value.setText(row.pickerValue);
            card.addView(value);
            ImageView chev = UiTheme.iconView(host,
                R.drawable.ic_chev_right, UiTheme.ICON_GLYPH,
                SettingsPalette.COLOR_MUTED);
            LinearLayout.LayoutParams clp =
                new LinearLayout.LayoutParams(
                    UiTheme.dp(host, UiTheme.ICON_GLYPH),
                    UiTheme.dp(host, UiTheme.ICON_GLYPH));
            clp.setMargins(UiTheme.dp(host, 4), 0, 0, 0);
            chev.setLayoutParams(clp);
            card.addView(chev);
        } else {
            card.addView(UiTheme.iconView(host,
                R.drawable.ic_chev_right, UiTheme.ICON_GLYPH,
                SettingsPalette.COLOR_MUTED));
        }

        card.setOnClickListener(view -> row.action.run());
        return card;
    }

    // The reopen last conversation switch (0.36.114): the
    // pulse toggle shape over the named core setting
    // reopen_last_conversation_enabled. A refused save
    // leaves the shown state at the core's value and says
    // so, never the other way around.
    private void toggleReopen() {
        boolean want = !Core.nativeReopenLastConversationEnabled();
        boolean saved =
            Core.nativeSetReopenLastConversationEnabled(want);
        boolean on = Core.nativeReopenLastConversationEnabled();
        Core.nativeDiag("reopen switch set to " + on
            + (saved ? "" : " (save refused)"));
        if (reopenSwitch != null) {
            reopenSwitch.setChecked(on);
        }
        Toast.makeText(host,
            "Reopen last conversation: " + (on ? "ON" : "OFF"),
            Toast.LENGTH_SHORT).show();
    }

    private void togglePulse() {
        boolean on = !Core.nativePulseIsOn();
        Core.nativePulseSetOn(on);
        Core.nativeDiag("pulse switch set to " + on);
        if (on) Core.nativePulse("pulse_on");
        if (pulseSwitch != null) {
            pulseSwitch.setChecked(on);
        }
        Toast.makeText(host, "Auto pulse: " + (on ? "ON" : "OFF"),
            Toast.LENGTH_SHORT).show();
    }

    // The Updates row subtitle follows the configured update
    // feed (the feed_url setting): since 0.36.8 the check goes
    // to that door, not always to GitHub Releases. A host that
    // contains "github" keeps the GitHub wording; any other
    // host is named; an empty or unparseable URL falls back to
    // a plain line that names no door.
    private String updatesSubtitle() {
        String feed = null;
        try {
            feed = Core.nativeFeedUrl();
        } catch (Throwable t) {
            Core.nativeDiag("settings: feed url read failed: "
                + t.getClass().getSimpleName());
        }
        if (feed != null && !feed.trim().isEmpty()) {
            try {
                String host = new URI(feed.trim()).getHost();
                if (host != null && !host.isEmpty()) {
                    if (host.toLowerCase(Locale.US)
                            .contains("github")) {
                        return "Check GitHub Releases for a "
                            + "newer build";
                    }
                    return "Check " + host + " for a newer build";
                }
            } catch (Exception ignored) {}
        }
        return "Check for a newer build";
    }

    // Mirror the updater's real state on the Updates row, from
    // the same persisted record plus live fields the pop-up
    // surface reads. Idle keeps the feed door subtitle and
    // hides the state line and bar; an active phase shows its
    // state, and downloading shows the bar with percent and MB
    // of total. A downloading record with nothing running (the
    // process died mid download) reads as stopped at the part
    // file's byte count: tapping the row continues it through
    // check(). Paused is its own phase (0.36.111), written
    // only by a real user pause, and it alone reads as paused
    // here: tapping the row resumes it through check().
    private void refreshUpdatesRow() {
        if (updatesState == null || updatesBar == null) return;
        UpdatePrompt.Eff e = UpdatePrompt.effective(host, "");
        long mb = 1_000_000;
        if (e.phase.equals(UpdateState.PHASE_PAUSED)) {
            updatesState.setVisibility(View.VISIBLE);
            updatesState.setText("Download paused for " + e.name
                + ": " + e.percent() + "%, " + (e.done / mb)
                + " of " + (e.total / mb) + " MB. Tap to resume.");
            updatesBar.setVisibility(View.VISIBLE);
            updatesBar.setFraction(e.done, e.total);
        } else if (e.phase.equals(UpdateState.PHASE_DOWNLOADING)) {
            updatesState.setVisibility(View.VISIBLE);
            if (e.running) {
                updatesState.setText("Downloading " + e.name + ": "
                    + e.percent() + "%, " + (e.done / mb) + " of "
                    + (e.total / mb) + " MB");
            } else {
                updatesState.setText("Download stopped for " + e.name
                    + ": " + e.percent() + "%, " + (e.done / mb)
                    + " of " + (e.total / mb) + " MB. Tap to continue.");
            }
            updatesBar.setVisibility(View.VISIBLE);
            updatesBar.setFraction(e.done, e.total);
        } else if (e.phase.equals(UpdateState.PHASE_VERIFYING)) {
            updatesState.setVisibility(View.VISIBLE);
            updatesState.setText("Checking the update file for "
                + e.name + "...");
            updatesBar.setVisibility(View.VISIBLE);
            updatesBar.setIndeterminate(true);
        } else if (e.phase.equals(UpdateState.PHASE_READY)) {
            updatesState.setVisibility(View.VISIBLE);
            updatesState.setText("Version " + e.name
                + " is ready to install. Tap to install.");
            updatesBar.setVisibility(View.VISIBLE);
            if (e.total > 0) {
                updatesBar.setFraction(e.total, e.total);
            } else {
                updatesBar.setPercent(100);
            }
        } else if (e.phase.equals(UpdateState.PHASE_REFUSED)
                || e.phase.equals(UpdateState.PHASE_FAILED)) {
            updatesState.setVisibility(View.VISIBLE);
            updatesState.setText(e.reason.isEmpty()
                ? "The last update did not finish." : e.reason);
            updatesBar.setVisibility(View.GONE);
        } else {
            updatesState.setVisibility(View.GONE);
            updatesBar.setVisibility(View.GONE);
            if (updatesSub != null) {
                updatesSub.setText(updatesFeedSubtitle);
            }
        }
    }

    // The install-method dropdown (NG35): a sheet headed by
    // the original's "Installation method", one row per value
    // in declaration order with the original's labels, the
    // current pick marked, and the original's hint under the
    // rows. While a download or install is in flight the rows
    // are disabled and a tap changes nothing, matching the
    // original's disabled dropdown in those steps; the setter
    // itself refuses in that window too.
    private void chooseInstallMethod() {
        Core.nativeDiag("settings: install method choice opened, "
            + "current " + UpdateInstallMethod.get(host).name());
        final boolean inFlight = Updater.isUpdateInFlight();
        final android.app.Dialog[] box = {null};

        LinearLayout content = new LinearLayout(host);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(host, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(host, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(UpdateInstallMethod.HEADER);
        content.addView(title);

        UpdateInstallMethod current = UpdateInstallMethod.get(host);
        for (UpdateInstallMethod m : UpdateInstallMethod.values()) {
            TextView row = UiTheme.text(host, UiTheme.TEXT_BODY,
                inFlight ? UiTheme.COLOR_MUTED : UiTheme.COLOR_TEXT,
                m == current);
            String label = m.label;
            if (m == current) label = label + "  (current)";
            row.setText(label);
            row.setContentDescription(m.label);
            int p = UiTheme.dp(host, UiTheme.GAP);
            row.setPadding(p, p, p, p);
            if (!inFlight) {
                row.setOnClickListener(v -> {
                    if (UpdateInstallMethod.set(host, m)) {
                        sections.clear();
                        searchIndex = null;
                        buildSections();
                        rebuildList("");
                    }
                    if (box[0] != null) box[0].dismiss();
                });
            }
            content.addView(row);
        }

        TextView hint = UiTheme.text(host, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        hint.setText(UpdateInstallMethod.HINT);
        LinearLayout.LayoutParams hintLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        hintLp.topMargin = UiTheme.dp(host, UiTheme.GAP);
        hint.setLayoutParams(hintLp);
        content.addView(hint);

        box[0] = SheetUi.cardSheet(host, content);
    }

    // The update check: info first, then the persisted record
    // is consulted before anything is offered, so an in-flight,
    // ready, refused, or failed state for the offered version
    // opens the pop-up in that shape instead of a fresh offer.
    // A fresh offer's "Update now" runs the full check() flow;
    // while the pop-up surface is open it owns the ready shape
    // and its Install button, otherwise onUpdateReady hands
    // the APK to the installer. Outcomes land in the
    // diagnostics log as well as in toasts.
    private void checkForUpdates() {
        Core.nativeDiag("settings: update check requested");
        updater = new Updater(host, new Updater.Callback() {
            @Override public void onStatus(String msg) {
                Core.nativeDiag("settings update: " + msg);
                Toast.makeText(host, msg,
                    Toast.LENGTH_LONG).show();
            }
            @Override public void onUpToDate() {
                Core.nativeDiag("update check: up to date");
                Toast.makeText(host,
                    "Alpha83 is up to date",
                    Toast.LENGTH_SHORT).show();
            }
            @Override public void onUpdateReady(File apk,
                    String versionName) {
                Core.nativeDiag("update ready: " + versionName
                    + " at " + apk.getAbsolutePath());
                refreshUpdatesRow();
                if (!UpdatePrompt.isStateSurfaceOpen()
                        && updater != null) {
                    updater.install(apk);
                }
            }
        });
        updater.fetchInfo(new Updater.InfoCallback() {
            @Override public void onInfo(boolean available,
                    String versionName, String notes) {
                onInfoDetail(available, versionName, notes, 0, "");
            }
            @Override public void onInfoDetail(boolean available,
                    String versionName, String notes, long bytes,
                    String releaseUrl) {
                if (!available) {
                    Core.nativeDiag("update check: up to date");
                    refreshUpdatesRow();
                    Toast.makeText(host,
                        "Alpha83 is up to date",
                        Toast.LENGTH_SHORT).show();
                    return;
                }
                Core.nativeDiag("update available: " + versionName);
                final String name = versionName;
                // The record first: a real state for this
                // version opens in its own shape, never as a
                // second fresh offer.
                UpdateState.Snapshot state = UpdateState.forFeed(
                    host, name, 0);
                if (state != null) {
                    if (updater != null) updater.bind();
                    UpdatePrompt.showState(host,
                        state,
                        () -> {
                            Core.nativeDiag("update pop-up: resume "
                                + "for " + name);
                            if (updater != null) updater.check();
                        },
                        () -> {
                            Core.nativeDiag("update pop-up: install "
                                + "for " + name);
                            if (updater != null) {
                                updater.install(UpdateState.finalFile(
                                    host));
                            }
                        },
                        () -> Core.nativeDiag("update pop-up: later "
                            + "for " + name));
                    return;
                }
                UpdatePrompt.show(host, name,
                    notes == null ? "" : notes, bytes,
                    releaseUrl == null ? "" : releaseUrl,
                    () -> {
                        Core.nativeDiag("update pop-up: update now "
                            + "for " + name);
                        if (updater != null) updater.check();
                    },
                    () -> {
                        Core.nativeDiag("update pop-up: install "
                            + "for " + name);
                        if (updater != null) {
                            updater.install(UpdateState.finalFile(
                                host));
                        }
                    },
                    () -> Core.nativeDiag("update pop-up: later "
                        + "for " + name));
            }
            @Override public void onInfoError(String error) {
                Core.nativeDiag("update check failed: " + error);
                Toast.makeText(host,
                    "Update check failed. You may be offline.",
                    Toast.LENGTH_LONG).show();
            }
        });
    }
}
