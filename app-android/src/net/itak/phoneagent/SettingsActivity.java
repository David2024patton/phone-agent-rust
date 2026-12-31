package net.itak.phoneagent;

import android.app.Activity;
import android.os.Bundle;
import android.widget.LinearLayout;

/**
 * The Settings screen as a standalone activity
 * (0.36.134): a thin wrapper hosting SettingsModule for
 * callers that open it directly (the home drawer's
 * Settings door, the home surface's sign-in door with
 * EXTRA_TITLE). The primary surface is the same module
 * pulled into AppShell's content socket; this wrapper
 * exists so a direct open still lands on the identical
 * surface, with the same BottomNav module under it. The
 * wrapper owns nothing but the frame around the module
 * and the title extra: scroll area above, bar below,
 * lifecycle forwarded.
 */
public class SettingsActivity extends Activity {

    /** Intent extra carrying the title this screen opens
     *  under. The home surface's sign-in button opens this
     *  screen (its Integrations section is the one list of
     *  everything the user can sign in to) with the title
     *  "Sign in"; with no extra the screen keeps its plain
     *  "Settings" title. The chat toolbar's sign-in button
     *  no longer uses this extra: it opens the dedicated
     *  SignInListActivity instead. */
    public static final String EXTRA_TITLE = "extra_title";

    private SettingsModule module;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("settings opened");
        String title = getIntent() == null ? null
            : getIntent().getStringExtra(EXTRA_TITLE);
        module = new SettingsModule(this, title);
        LinearLayout shell = new LinearLayout(this);
        shell.setOrientation(LinearLayout.VERTICAL);
        shell.setBackgroundColor(SettingsPalette.COLOR_BG);
        shell.addView(module.view(), new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        shell.addView(BottomNav.attach(this,
            BottomNav.Section.SETTINGS).view());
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
}
