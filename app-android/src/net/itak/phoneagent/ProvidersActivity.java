package net.itak.phoneagent;

import android.app.Activity;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.util.ArrayList;
import java.util.List;

/**
 * The Models & providers screen: what is working now (the local
 * models actually downloaded on this phone, plus the on-device
 * engine note), then honest slot cards for the provider system,
 * fallback routing, and the server door, each naming the phase
 * that brings it. A model counts as downloaded only when its
 * file exists at exactly the catalog byte size. All colors and
 * sizes come from UiTheme.
 */
public class ProvidersActivity extends Activity {

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("providers opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(topBar("Models & providers"));
        root.addView(sectionHeader("Working now"));

        List<ModelEntry> downloaded = new ArrayList<>();
        for (ModelEntry e : ModelCatalog.load(this)) {
            File f = new File(getFilesDir(), e.fileName);
            if (f.exists() && f.length() == e.bytes) {
                downloaded.add(e);
            }
        }
        Core.nativeDiag("providers: downloaded models="
            + downloaded.size());

        if (downloaded.isEmpty()) {
            LinearLayout card = UiTheme.rowCard(this);
            TextView note = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            note.setText("No local model downloaded yet. Open Local "
                + "models in Settings to fetch one.");
            note.setLineSpacing(0, 1.3f);
            card.addView(note);
            root.addView(withGap(card));
        } else {
            for (ModelEntry e : downloaded) {
                root.addView(withGap(modelCard(e)));
            }
        }

        root.addView(withGap(engineCard()));

        root.addView(withGap(slotCard("Providers", "Phase 1",
            "Providers",
            "Outside providers arrive in Phase 1: OpenAI-style "
                + "doors, your own keys, and free models with the "
                + "router watching limits.")));
        root.addView(withGap(slotCard("Fallback routing", "Phase 2",
            "Fallback routing",
            "When a provider hits a limit, the router steps to "
                + "the next one and logs the switch. Arrives in "
                + "Phase 2.")));
        root.addView(withGap(slotCard("Server door", "Phase 14",
            "Server door",
            "Your own server as a brain, AlphaSi on the big card, "
                + "arrives as the cloud brain in Phase 14. The "
                + "tailnet door and the public door will both be "
                + "settings, never wired in.")));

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

    private TextView sectionHeader(String label) {
        TextView header = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_BADGE_TEXT, true);
        header.setText(label);
        LinearLayout.LayoutParams hlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        hlp.setMargins(0, UiTheme.dp(this, UiTheme.GAP + 6),
            0, UiTheme.dp(this, UiTheme.GAP));
        header.setLayoutParams(hlp);
        return header;
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, 0, 0, UiTheme.dp(this, UiTheme.GAP));
        v.setLayoutParams(lp);
        return v;
    }

    private LinearLayout modelCard(ModelEntry e) {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);

        LinearLayout tile = new LinearLayout(this);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_TILE_BG, 12));
        int tileSize = UiTheme.dp(this, UiTheme.ICON_TILE);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            tileSize, tileSize);
        tlp.setMargins(0, 0, UiTheme.dp(this, UiTheme.GAP), 0);
        tile.setLayoutParams(tlp);
        tile.addView(UiTheme.iconView(this, R.drawable.ic_chip,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_ON_ACCENT));
        row.addView(tile);

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        title.setText(e.title);
        col.addView(title);
        String size = e.sizeText != null && !e.sizeText.isEmpty()
            ? e.sizeText
            : (e.bytes / 1_000_000) + " MB";
        TextView sub = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText("On this phone - " + size);
        col.addView(sub);
        row.addView(col);

        card.addView(row);
        return card;
    }

    private LinearLayout engineCard() {
        LinearLayout card = UiTheme.rowCard(this);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText("On-device engine");
        card.addView(title);
        TextView sub = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText("Every chat in this build runs on this phone. "
            + "Nothing leaves the device except the diagnostic "
            + "pulses you control.");
        sub.setLineSpacing(0, 1.3f);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        slp.setMargins(0, UiTheme.dp(this, 4), 0, 0);
        sub.setLayoutParams(slp);
        card.addView(sub);
        return card;
    }

    private LinearLayout slotCard(String title, String phase,
                                  String slotTitle, String slotBody) {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView titleView = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        titleView.setText(title);
        row.addView(titleView, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView phaseView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_BADGE_TEXT, false);
        phaseView.setText(phase);
        row.addView(phaseView);
        row.addView(UiTheme.iconView(this, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        card.addView(row);
        card.setOnClickListener(v ->
            SlotActivity.open(this, slotTitle, phase, slotBody));
        return card;
    }
}
