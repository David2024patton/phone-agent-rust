package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/**
 * The sign-in list: one screen whose whole content is the
 * list of everything the user can sign in to. It carries
 * exactly the six forge rows the Settings screen's
 * Integrations section lists, with the same labels,
 * sublabels, icons, and target screens, so the chat
 * toolbar's sign-in button lands on the list itself
 * instead of on the whole Settings home with the list
 * buried inside it. The Settings screen keeps its own
 * Integrations section unchanged; this screen is the
 * dedicated door the toolbar button asked for.
 *
 * The visual language is the Settings screen's: the
 * SettingsPalette colors, the shared BackBar titled
 * plainly "Sign in", one grouped row block, and blob icon
 * tiles in the section's pale blue.
 */
public class SignInListActivity extends Activity {

    /** One sign-in row, as data. The list is the screen. */
    static final class RowData {
        final int iconRes;
        final String title;
        final String subtitle;
        final Class<? extends Activity> target;

        RowData(int iconRes, String title, String subtitle,
                Class<? extends Activity> target) {
            this.iconRes = iconRes;
            this.title = title;
            this.subtitle = subtitle;
            this.target = target;
        }
    }

    /** The sign-in rows, shared with the Discover
     *  surface (0.36.150), whose forge catalog is
     *  generated from this same list so the two can
     *  never disagree about which forges exist. */
    static RowData[] rows() {
        return ROWS;
    }

    private static final RowData[] ROWS = {
        new RowData(R.drawable.ic_logo_github,
            "GitHub",
            "Sign-in and read tools are here. Writing stays "
                + "locked until approvals.",
            GithubActivity.class),
        new RowData(R.drawable.ic_logo_gitlab,
            "GitLab",
            "Device sign-in and read tools. Works with "
                + "gitlab.com or your own instance.",
            GitlabActivity.class),
        new RowData(R.drawable.ic_logo_forgejo,
            "Forgejo",
            "Forgejo, Gitea and Codeberg. Browser or token "
                + "sign-in, read tools only.",
            ForgejoActivity.class),
        new RowData(R.drawable.ic_logo_bitbucket,
            "Bitbucket",
            "API token sign-in and read tools. No OAuth "
                + "secret ships in this app.",
            BitbucketActivity.class),
        new RowData(R.drawable.ic_logo_azuredevops,
            "Azure DevOps",
            "Personal access token sign-in. Reads repos and "
                + "work items.",
            AzureActivity.class),
        new RowData(R.drawable.ic_logo_sourcehut,
            "SourceHut",
            "Token sign-in. Reads your profile and git "
                + "repositories only.",
            SourcehutActivity.class),
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("sign in list opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(SettingsPalette.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(SettingsPalette.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, "Sign in",
            SettingsPalette.COLOR_TEXT));

        LinearLayout group = new LinearLayout(this);
        group.setOrientation(LinearLayout.VERTICAL);
        group.setBackground(UiTheme.rounded(this,
            SettingsPalette.COLOR_GROUP,
            SettingsPalette.GROUP_RADIUS));
        int gp = UiTheme.dp(this, SettingsPalette.GROUP_PAD);
        group.setPadding(gp, gp, gp, gp);
        LinearLayout.LayoutParams glp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        glp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0,
            UiTheme.dp(this, UiTheme.GAP));
        group.setLayoutParams(glp);
        for (RowData row : ROWS) {
            group.addView(buildRow(row));
        }
        root.addView(group);

        setContentView(scroll);
    }

    // One row inside the grouped block, built the same way
    // the Settings screen builds its rows: blob icon tile,
    // title and subtitle column, and a chevron on the
    // right. Tapping a row opens its connector screen,
    // exactly as the Settings row for it does.
    private View buildRow(final RowData row) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.HORIZONTAL);
        card.setGravity(Gravity.CENTER_VERTICAL);
        int h = UiTheme.dp(this, UiTheme.PAD_CARD);
        int v = UiTheme.dp(this, UiTheme.ROW_PAD_V);
        card.setPadding(h, v, h, v);
        card.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));

        LinearLayout tile = new LinearLayout(this);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(SettingsPalette.blob(
            SettingsPalette.COLOR_TILE_BLUE,
            row.title.hashCode()));
        int tileSize = UiTheme.dp(this, UiTheme.ICON_TILE);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            tileSize, tileSize);
        tlp.setMargins(0, 0, UiTheme.dp(this, UiTheme.GAP), 0);
        tile.setLayoutParams(tlp);
        tile.addView(UiTheme.iconView(this, row.iconRes,
            UiTheme.ICON_GLYPH, SettingsPalette.COLOR_TILE_GLYPH));
        card.addView(tile);

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            SettingsPalette.COLOR_TEXT, false);
        title.setText(row.title);
        col.addView(title);
        TextView sub = UiTheme.text(this, UiTheme.TEXT_SMALL,
            SettingsPalette.COLOR_MUTED, false);
        sub.setText(row.subtitle);
        col.addView(sub);
        card.addView(col);

        card.addView(UiTheme.iconView(this,
            R.drawable.ic_chev_right, UiTheme.ICON_GLYPH,
            SettingsPalette.COLOR_MUTED));

        card.setOnClickListener(view -> startActivity(
            new Intent(this, row.target)));
        return card;
    }
}
