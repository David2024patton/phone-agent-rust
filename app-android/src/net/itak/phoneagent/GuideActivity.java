package net.itak.phoneagent;

import android.app.Activity;
import android.os.Bundle;
import android.view.Gravity;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/**
 * The Learn AlphaAide guide: plain text blocks that say what
 * the app is, what works today, how the honest labels work, and
 * the road ahead, one line per phase from docs/HARNESS-PLAN.md.
 * Nothing here promises a feature the build does not have. All
 * colors and sizes come from UiTheme.
 */
public class GuideActivity extends Activity {

    // One line per phase, phases 1 to 15, compressed from the
    // phase headers in docs/HARNESS-PLAN.md.
    private static final String[] ROAD_LINES = {
        "Phase 1: Provider system. One door to every brain, local and cloud.",
        "Phase 2: Router. Switches models when limits hit, no seam.",
        "Phase 3: Model library and catalog. Full shelf, paste a repo, fit gates.",
        "Phase 4: Chat home. Model chip, context meter, greetings, settings.",
        "Phase 5: Agent loop. Plan, act, verify, repeat inside budget.",
        "Phase 6: Tools. Small useful work in chat, drafts only.",
        "Phase 7: Approvals. Permission ladder, app tiers, blocked floor proven.",
        "Phase 8: Hands. See screen, act verified, background virtual display.",
        "Phase 9: Memory. Remembers what you approve, shown and forgettable.",
        "Phase 10: Skills. Playbooks loaded on demand, one folder each.",
        "Phase 11: GitHub connector. Read repos, prepare pull requests with approval.",
        "Phase 12: Later connectors. Shelf grows one proven door at a time.",
        "Phase 13: Voice in and out. Dictate on device, hear answers spoken aloud.",
        "Phase 14: Cloud brain. Server offload for big jobs, results return.",
        "Phase 15: Local API. Localhost brain for other apps, off by default.",
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("guide opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(topBar("Learn AlphaAide"));

        root.addView(block("What AlphaAide is",
            "AlphaAide is an aide that lives on your phone. The "
                + "model runs on the device, and chats are saved "
                + "on the device. It is built to do real work for "
                + "you, one proven step at a time, without sending "
                + "your words off to someone else's server."));

        root.addView(block("Working today",
            "On-device chat with three models sized for your "
                + "phone. A home screen with your saved chats. "
                + "The model picker with favourites. Updates that "
                + "announce themselves. A permissions ladder saved "
                + "and waiting for tools. Diagnostic pulses you "
                + "can switch off in Settings."));

        root.addView(block("Honest labels",
            "Anything not built yet says so in the app, with the "
                + "phase it arrives in. No button pretends. When "
                + "a screen is a placeholder, it names the phase "
                + "that brings the real thing, so you always know "
                + "what is real today and what is still on the "
                + "road."));

        StringBuilder road = new StringBuilder();
        for (int i = 0; i < ROAD_LINES.length; i++) {
            if (i > 0) road.append("\n");
            road.append(ROAD_LINES[i]);
        }
        root.addView(block("The road", road.toString()));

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

    private LinearLayout block(String title, String body) {
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.setMargins(0, UiTheme.dp(this, UiTheme.GAP + 6), 0, 0);
        col.setLayoutParams(clp);

        TextView titleView = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        titleView.setText(title);
        col.addView(titleView);

        TextView bodyView = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        bodyView.setText(body);
        bodyView.setLineSpacing(0, 1.4f);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.setMargins(0, UiTheme.dp(this, 6), 0, 0);
        bodyView.setLayoutParams(blp);
        col.addView(bodyView);
        return col;
    }
}
