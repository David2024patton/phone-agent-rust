package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import net.itak.phoneagent.runui.RunPreview;

/**
 * Full-screen placeholder for a later-phase feature. The manifest
 * declares it with the NoActionBar theme, so it draws its own
 * chrome: a back glyph, the title, and a SlotNote card saying
 * which phase brings the real thing.
 */
public class SlotActivity extends Activity {

    public static final String EXTRA_TITLE = "slot_title";
    public static final String EXTRA_PHASE = "slot_phase";
    public static final String EXTRA_BODY = "slot_body";

    public static void open(Context ctx, String title, String phase,
                            String body) {
        Intent i = new Intent(ctx, SlotActivity.class);
        i.putExtra(EXTRA_TITLE, title);
        i.putExtra(EXTRA_PHASE, phase);
        i.putExtra(EXTRA_BODY, body);
        ctx.startActivity(i);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);

        Intent i = getIntent();
        String title = orEmpty(i.getStringExtra(EXTRA_TITLE));
        String phase = orEmpty(i.getStringExtra(EXTRA_PHASE));
        String body = orEmpty(i.getStringExtra(EXTRA_BODY));
        Core.nativeDiag("slot opened: " + title);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);

        TextView back = UiTheme.text(this, UiTheme.TEXT_HEADLINE,
            UiTheme.COLOR_TEXT, false);
        back.setText("<");
        int backPad = UiTheme.dp(this, UiTheme.GAP);
        back.setPadding(0, 0, backPad, 0);
        back.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                finish();
            }
        });
        top.addView(back);

        TextView titleView = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        titleView.setText(title);
        top.addView(titleView);
        root.addView(top);

        // The note and any preview live in a scrolling column
        // under the fixed header, so a long preview never pushes
        // the back control off screen.
        ScrollView scroll = new ScrollView(this);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        slp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        scroll.setLayoutParams(slp);
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(content);
        root.addView(scroll);

        View note = SlotNote.build(this, phase, body);
        content.addView(note);

        // Run owning phases (5, 6, 7) also show the run shape
        // preview under the note. It is a design preview only;
        // RunPreview labels it as one on screen.
        if (RunPreview.isRunPhase(phase)) {
            View preview = RunPreview.build(this);
            LinearLayout.LayoutParams plp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            plp.topMargin = UiTheme.dp(this, UiTheme.GAP);
            preview.setLayoutParams(plp);
            content.addView(preview);
        }

        setContentView(root);
    }

    private static String orEmpty(String s) {
        return s == null ? "" : s;
    }
}
