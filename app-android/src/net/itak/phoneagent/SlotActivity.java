package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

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

        View note = SlotNote.build(this, phase, body);
        LinearLayout.LayoutParams nlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        nlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        note.setLayoutParams(nlp);
        root.addView(note);

        setContentView(root);
    }

    private static String orEmpty(String s) {
        return s == null ? "" : s;
    }
}
