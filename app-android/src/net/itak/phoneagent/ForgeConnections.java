package net.itak.phoneagent;

import android.content.Context;

import java.util.ArrayList;
import java.util.List;

/**
 * Live forge connection state, read for display only.
 *
 * One job: answer "which forges is this phone signed in
 * to, and as whom" from the state the forge screens
 * already keep. A forge counts as signed in exactly the
 * way its own screen decides it: a token stored in
 * KeyVault under the forge's record. The account label
 * is the login the connector's health check returned at
 * sign-in time and on every later health check, stored
 * as plain data in the forge's own preferences file,
 * beside its connection state and never with the token
 * (tokens live only in KeyVault). A label can be empty
 * when a sign-in predates the label capture or a health
 * check never landed; callers then show the forge name
 * alone rather than a guessed account.
 *
 * Reads are local preferences and vault lookups only.
 * Nothing here touches the network, so a menu can open
 * on this without waiting.
 */
public final class ForgeConnections {
    private ForgeConnections() {}

    /** One signed-in forge, as a menu needs it. */
    public static final class Link {
        public final int iconRes;
        public final String forgeName;
        /** Stored account label, or "" when none is held. */
        public final String login;
        public final Class<?> target;

        Link(int iconRes, String forgeName, String login,
             Class<?> target) {
            this.iconRes = iconRes;
            this.forgeName = forgeName;
            this.login = login == null ? "" : login;
            this.target = target;
        }
    }

    /**
     * Every forge with a stored sign-in, in the fixed
     * order the sign-in list uses. Empty when nothing is
     * signed in.
     */
    public static List<Link> signedIn(Context ctx) {
        List<Link> out = new ArrayList<>();
        if (GithubActivity.isSignedIn(ctx)) {
            out.add(new Link(R.drawable.ic_logo_github, "GitHub",
                GithubActivity.savedLogin(ctx), GithubActivity.class));
        }
        if (GitlabActivity.isSignedIn(ctx)) {
            out.add(new Link(R.drawable.ic_logo_gitlab, "GitLab",
                GitlabActivity.savedLogin(ctx), GitlabActivity.class));
        }
        if (ForgejoActivity.isSignedIn(ctx)) {
            out.add(new Link(R.drawable.ic_logo_forgejo, "Forgejo",
                ForgejoActivity.savedLogin(ctx), ForgejoActivity.class));
        }
        if (KeyVault.get(ctx, BitbucketActivity.TOKEN_RECORD) != null) {
            out.add(new Link(R.drawable.ic_logo_bitbucket, "Bitbucket",
                plainLogin(ctx, BitbucketActivity.PREFS_FILE,
                    BitbucketActivity.PREF_LOGIN),
                BitbucketActivity.class));
        }
        if (KeyVault.get(ctx, AzureActivity.TOKEN_RECORD) != null) {
            out.add(new Link(R.drawable.ic_logo_azuredevops,
                "Azure DevOps",
                plainLogin(ctx, AzureActivity.PREFS_FILE,
                    AzureActivity.PREF_LOGIN),
                AzureActivity.class));
        }
        if (KeyVault.get(ctx, SourcehutActivity.TOKEN_RECORD) != null) {
            out.add(new Link(R.drawable.ic_logo_sourcehut, "SourceHut",
                plainLogin(ctx, SourcehutActivity.PREFS_FILE,
                    SourcehutActivity.PREF_LOGIN),
                SourcehutActivity.class));
        }
        return out;
    }

    private static String plainLogin(Context ctx, String prefsFile,
                                     String loginKey) {
        return ctx.getSharedPreferences(prefsFile, Context.MODE_PRIVATE)
            .getString(loginKey, "");
    }
}
