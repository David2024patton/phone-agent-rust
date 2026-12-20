package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.os.Bundle;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The Settings screen: a guide card at the top, a search field
 * that filters the rows under it, and data-driven sections of
 * rows. Every row either opens a real screen, opens an honest
 * SlotActivity naming the phase that brings the real thing, or
 * runs a real action (update check, pulse switch, log share).
 * There is deliberately no "New section" button: the reference
 * settings screen has one for user-created sections, and this
 * app has no user-section system, so the button would be fake.
 * All colors and sizes come from UiTheme.
 */
public class SettingsActivity extends Activity {

    /** One settings row, as data. The list is the screen. */
    private static final class RowData {
        final int iconRes;
        final String title;
        final String subtitle;
        final Runnable action;
        final boolean isPulse;

        RowData(int iconRes, String title, String subtitle,
                Runnable action) {
            this(iconRes, title, subtitle, action, false);
        }

        RowData(int iconRes, String title, String subtitle,
                Runnable action, boolean isPulse) {
            this.iconRes = iconRes;
            this.title = title;
            this.subtitle = subtitle;
            this.action = action;
            this.isPulse = isPulse;
        }

        boolean matches(String query) {
            if (query.isEmpty()) return true;
            String q = query.toLowerCase(Locale.US);
            return title.toLowerCase(Locale.US).contains(q)
                || subtitle.toLowerCase(Locale.US).contains(q);
        }
    }

    /** One named section: a header plus its rows. */
    private static final class Section {
        final String header;
        final List<RowData> rows = new ArrayList<>();

        Section(String header) {
            this.header = header;
        }
    }

    private final List<Section> sections = new ArrayList<>();
    private LinearLayout listHost;
    private TextView pulseState;
    private Updater updater;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("settings opened");
        buildSections();

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(topBar("Settings"));
        root.addView(guideCard());
        root.addView(searchRow());

        listHost = new LinearLayout(this);
        listHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(listHost);
        rebuildList("");

        setContentView(scroll);
    }

    // Shared screen chrome: back glyph plus the screen title.
    private LinearLayout topBar(String title) {
        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);
        TextView back = UiTheme.text(this, UiTheme.TEXT_HEADLINE,
            UiTheme.COLOR_TEXT, false);
        back.setText("<");
        back.setGravity(Gravity.CENTER);
        int backSize = UiTheme.dp(this, UiTheme.ICON_BTN);
        back.setLayoutParams(new LinearLayout.LayoutParams(
            backSize, backSize));
        back.setOnClickListener(v -> finish());
        top.addView(back);
        TextView titleView = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        titleView.setText(title);
        top.addView(titleView);
        return top;
    }

    private LinearLayout guideCard() {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_USER_BUBBLE, UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(this, UiTheme.PAD_CARD);
        card.setPadding(p, p, p, p);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
        card.setLayoutParams(clp);

        LinearLayout topRow = new LinearLayout(this);
        topRow.setOrientation(LinearLayout.HORIZONTAL);
        topRow.setGravity(Gravity.CENTER_VERTICAL);

        LinearLayout circle = new LinearLayout(this);
        circle.setGravity(Gravity.CENTER);
        circle.setBackground(UiTheme.pill(this, UiTheme.COLOR_BADGE_BG));
        int circleSize = UiTheme.dp(this, 44);
        circle.setLayoutParams(new LinearLayout.LayoutParams(
            circleSize, circleSize));
        circle.addView(UiTheme.iconView(this, R.drawable.ic_book,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        topRow.addView(circle);

        TextView pace = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_ON_ACCENT, false);
        pace.setText("Your guide, at your pace");
        LinearLayout.LayoutParams paceLp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        paceLp.setMargins(UiTheme.dp(this, UiTheme.GAP), 0, 0, 0);
        pace.setLayoutParams(paceLp);
        topRow.addView(pace);

        topRow.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_ON_ACCENT));
        card.addView(topRow);

        TextView headline = UiTheme.text(this, 24f,
            UiTheme.COLOR_ON_ACCENT, true);
        headline.setText("Learn AlphaAide");
        LinearLayout.LayoutParams hlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        hlp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
        headline.setLayoutParams(hlp);
        card.addView(headline);

        TextView body = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_BADGE_TEXT, false);
        body.setText("Friendly, step-by-step guides to everything "
            + "you can do here.");
        body.setLineSpacing(0, 1.3f);
        card.addView(body);

        card.setOnClickListener(v -> {
            Core.nativeDiag("settings: guide card tapped");
            startActivity(new Intent(this, GuideActivity.class));
        });
        return card;
    }

    private LinearLayout searchRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setBackground(UiTheme.pill(this, UiTheme.COLOR_SURFACE));
        int h = UiTheme.dp(this, 14);
        int v = UiTheme.dp(this, 6);
        row.setPadding(h, v, h, v);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
        row.setLayoutParams(rlp);

        ImageView searchIcon = UiTheme.iconView(this,
            R.drawable.ic_search, UiTheme.ICON_GLYPH,
            UiTheme.COLOR_MUTED);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
            UiTheme.dp(this, UiTheme.ICON_GLYPH),
            UiTheme.dp(this, UiTheme.ICON_GLYPH));
        ilp.setMargins(0, 0, UiTheme.dp(this, UiTheme.GAP), 0);
        searchIcon.setLayoutParams(ilp);
        row.addView(searchIcon);

        EditText input = new EditText(this);
        input.setHint("Search settings");
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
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

    private void buildSections() {
        Section ai = new Section("AI & models");
        ai.rows.add(new RowData(R.drawable.ic_nodes,
            "Models & providers",
            "Connections, models and fallback routing",
            () -> startActivity(new Intent(this,
                ProvidersActivity.class))));
        ai.rows.add(new RowData(R.drawable.ic_person,
            "Connected accounts",
            "Accounts arrive as connectors land",
            () -> SlotActivity.open(this, "Connected accounts",
                "Phase 12",
                "Accounts connect one connector at a time, starting "
                    + "with GitHub in Phase 11 and the rest in "
                    + "Phase 12. Nothing is connected yet.")));
        ai.rows.add(new RowData(R.drawable.ic_chip,
            "Local models",
            "Choose and manage models that run on your phone",
            () -> {
                Intent i = new Intent(this, OnboardingActivity.class);
                i.putExtra(OnboardingActivity.EXTRA_PICK_ONLY, true);
                startActivity(i);
            }));
        ai.rows.add(new RowData(R.drawable.ic_router,
            "Router",
            "Send each chat to the best available model",
            () -> SlotActivity.open(this, "Router", "Phase 2",
                "The router picks the best available model for each "
                    + "chat and steps to the next one when a limit "
                    + "hits, logging every switch. It arrives in "
                    + "Phase 2. Today every chat runs on this phone.")));
        sections.add(ai);

        Section assistant = new Section("Your assistant");
        assistant.rows.add(new RowData(R.drawable.ic_chat,
            "Chat settings",
            "Chat instructions, images and startup",
            () -> SlotActivity.open(this, "Chat settings", "Phase 9",
                "Standing instructions for the assistant, image "
                    + "handling and startup behavior land with "
                    + "memory in Phase 9.")));
        assistant.rows.add(new RowData(R.drawable.ic_code,
            "Coding",
            "Agent, tools, workspace and device settings for coding",
            () -> SlotActivity.open(this, "Coding", "Phase 5",
                "Coding settings arrive with the agent loop in "
                    + "Phase 5.")));
        assistant.rows.add(new RowData(R.drawable.ic_brain,
            "Memory",
            "Review and manage what the assistant remembers",
            () -> SlotActivity.open(this, "Memory", "Phase 9",
                "Memory arrives in Phase 9: what the assistant "
                    + "remembers, shown honestly and under your "
                    + "control. Nothing is remembered yet.")));
        assistant.rows.add(new RowData(R.drawable.ic_mic,
            "Voice & speech",
            "Speech recognition, text-to-speech and voice providers",
            () -> SlotActivity.open(this, "Voice & speech",
                "Phase 13",
                "Speech recognition, text-to-speech and voice "
                    + "providers arrive with voice in Phase 13.")));
        assistant.rows.add(new RowData(R.drawable.ic_wave,
            "Live Mode",
            "Hands-free voice planning on a fast model",
            () -> SlotActivity.open(this, "Live Mode", "Phase 13",
                "Live Mode is hands-free voice on a fast model. "
                    + "It arrives with voice in Phase 13.")));
        sections.add(assistant);

        Section app = new Section("App");
        app.rows.add(new RowData(R.drawable.ic_download,
            "Updates", updatesSubtitle(),
            this::checkForUpdates));
        app.rows.add(new RowData(R.drawable.ic_privacy_pulse,
            "Auto pulse",
            "Small diagnostic pings to our own collector. "
                + "Never chat content.",
            this::togglePulse, true));
        app.rows.add(new RowData(R.drawable.ic_file,
            "Share debug log",
            "Send the on-device diagnostic log",
            () -> DiagShare.share(this)));
        sections.add(app);
    }

    private String updatesSubtitle() {
        try {
            PackageInfo info = getPackageManager()
                .getPackageInfo(getPackageName(), 0);
            if (info.versionName != null
                    && !info.versionName.isEmpty()) {
                return "AlphaAide " + info.versionName;
            }
        } catch (Exception ignored) {}
        return "Check for a newer AlphaAide";
    }

    private void rebuildList(String query) {
        if (listHost == null) return;
        listHost.removeAllViews();
        pulseState = null;
        for (Section section : sections) {
            List<RowData> visible = new ArrayList<>();
            for (RowData row : section.rows) {
                if (row.matches(query)) visible.add(row);
            }
            if (visible.isEmpty()) continue;
            TextView header = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_BADGE_TEXT, true);
            header.setText(section.header);
            LinearLayout.LayoutParams hlp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            hlp.setMargins(0, UiTheme.dp(this, UiTheme.GAP + 6),
                0, UiTheme.dp(this, UiTheme.GAP));
            header.setLayoutParams(hlp);
            listHost.addView(header);
            for (RowData row : visible) {
                listHost.addView(buildRow(row));
            }
        }
    }

    // The one row builder: icon tile, title and subtitle column,
    // and a chevron on the right. The pulse row swaps the chevron
    // for its live ON or OFF state text.
    private View buildRow(final RowData row) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.HORIZONTAL);
        card.setGravity(Gravity.CENTER_VERTICAL);
        card.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(this, UiTheme.PAD_CARD);
        card.setPadding(p, p, p, p);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.setMargins(0, 0, 0, UiTheme.dp(this, UiTheme.GAP));
        card.setLayoutParams(clp);

        LinearLayout tile = new LinearLayout(this);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_TILE_BG, 12));
        int tileSize = UiTheme.dp(this, UiTheme.ICON_TILE);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            tileSize, tileSize);
        tlp.setMargins(0, 0, UiTheme.dp(this, UiTheme.GAP), 0);
        tile.setLayoutParams(tlp);
        tile.addView(UiTheme.iconView(this, row.iconRes,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_ON_ACCENT));
        card.addView(tile);

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        title.setText(row.title);
        col.addView(title);
        TextView sub = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText(row.subtitle);
        col.addView(sub);
        card.addView(col);

        if (row.isPulse) {
            pulseState = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_TEXT, true);
            pulseState.setText(Core.nativePulseIsOn() ? "ON" : "OFF");
            card.addView(pulseState);
        } else {
            card.addView(UiTheme.iconView(this,
                R.drawable.ic_chev_right, UiTheme.ICON_GLYPH,
                UiTheme.COLOR_MUTED));
        }

        card.setOnClickListener(v -> row.action.run());
        return card;
    }

    private void togglePulse() {
        boolean on = !Core.nativePulseIsOn();
        Core.nativePulseSetOn(on);
        Core.nativeDiag("pulse switch set to " + on);
        if (on) Core.nativePulse("pulse_on");
        if (pulseState != null) {
            pulseState.setText(on ? "ON" : "OFF");
        }
        Toast.makeText(this, "Auto pulse: " + (on ? "ON" : "OFF"),
            Toast.LENGTH_SHORT).show();
    }

    // The update check, mirroring MainActivity: info first, and
    // an available update announces itself in the pop-up. "Update
    // now" there runs the full check() flow, whose onUpdateReady
    // hands the APK to the installer. Outcomes land in the
    // diagnostics log as well as in toasts.
    private void checkForUpdates() {
        Core.nativeDiag("settings: update check requested");
        updater = new Updater(this, new Updater.Callback() {
            @Override public void onStatus(String msg) {
                Core.nativeDiag("settings update: " + msg);
                Toast.makeText(SettingsActivity.this, msg,
                    Toast.LENGTH_LONG).show();
            }
            @Override public void onUpToDate() {
                Core.nativeDiag("update check: up to date");
                Toast.makeText(SettingsActivity.this,
                    "AlphaAide is up to date",
                    Toast.LENGTH_SHORT).show();
            }
            @Override public void onUpdateReady(File apk,
                    String versionName) {
                Core.nativeDiag("update ready: " + versionName
                    + " at " + apk.getAbsolutePath());
                if (updater != null) updater.install(apk);
            }
        });
        updater.fetchInfo(new Updater.InfoCallback() {
            @Override public void onInfo(boolean available,
                    String versionName, String notes) {
                if (!available) {
                    Core.nativeDiag("update check: up to date");
                    Toast.makeText(SettingsActivity.this,
                        "AlphaAide is up to date",
                        Toast.LENGTH_SHORT).show();
                    return;
                }
                Core.nativeDiag("update available: " + versionName);
                final String name = versionName;
                UpdatePrompt.show(SettingsActivity.this, name,
                    notes == null ? "" : notes,
                    () -> {
                        Core.nativeDiag("update pop-up: update now "
                            + "for " + name);
                        if (updater != null) updater.check();
                    },
                    () -> Core.nativeDiag("update pop-up: later "
                        + "for " + name));
            }
            @Override public void onInfoError(String error) {
                Core.nativeDiag("update check failed: " + error);
                Toast.makeText(SettingsActivity.this,
                    "Update check failed. You may be offline.",
                    Toast.LENGTH_LONG).show();
            }
        });
    }
}
