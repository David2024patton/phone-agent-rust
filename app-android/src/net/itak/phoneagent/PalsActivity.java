package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.widget.LinearLayout;

/**
 * The Pros screen as a standalone activity (0.36.134):
 * a thin wrapper hosting ProsModule for callers that
 * open it directly (the settings doors, the chat quick
 * menu). The primary surface is the same module pulled
 * into AppShell's content socket; this wrapper exists so
 * a direct open still lands on the identical surface,
 * with the same BottomNav module under it. The wrapper
 * owns nothing but the frame around the module: scroll
 * area above, bar below, lifecycle forwarded.
 */
public class PalsActivity extends Activity {

    private ProsModule module;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("pals opened");
        module = new ProsModule(this);
        LinearLayout shell = new LinearLayout(this);
        shell.setOrientation(LinearLayout.VERTICAL);
        shell.setBackgroundColor(UiTheme.COLOR_BG);
        shell.addView(module.view(), new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        shell.addView(BottomNav.attach(this,
            BottomNav.Section.PROS).view());
        setContentView(shell);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (module != null) module.onShow();
    }

    @Override
    protected void onPause() {
        if (module != null) module.onHide();
        super.onPause();
    }

    /** Kept for callers that open the manager by intent. */
    public static void open(android.content.Context ctx) {
        ctx.startActivity(new Intent(ctx, PalsActivity.class));
    }
}
