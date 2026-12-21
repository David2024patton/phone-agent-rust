package net.itak.phoneagent;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The Bitbucket connector screen: a token door only, on
 * purpose. Bitbucket's OAuth flow needs a consumer secret to
 * complete, and this app holds no service secrets, so there
 * is no OAuth door here. The user creates an API token in
 * their Atlassian account and pastes it with their account
 * email. The email is a plain preference (pref key
 * bitbucket_email); the token lives only in KeyVault under
 * the record "bitbucket".
 */
public class BitbucketActivity extends ForgeTokenActivity {

    public static final String TOKEN_RECORD = "bitbucket";
    public static final String PREFS_FILE = "bitbucket_connector";
    public static final String PREF_EMAIL = "bitbucket_email";
    public static final String PREF_LOGIN = "bitbucket_login";

    public static final String INTRO_TEXT =
        "Bitbucket sign-in here is a token door, on purpose. "
            + "Bitbucket's OAuth wants a secret inside the app "
            + "to finish, and this app will not hold a service "
            + "secret, because a secret that ships in an app is "
            + "not a secret. So there is no OAuth door here. "
            + "Create an API token in your Atlassian account "
            + "(Atlassian account settings, Security, API "
            + "tokens), then paste it here with the email on "
            + "that account. The app can then read your "
            + "repositories, files, issues, pull requests, and "
            + "pipelines, and the agent can use those read "
            + "tools in a run when you mention Bitbucket. "
            + "This app builds no writing tools.";

    public static final String DISCONNECT_NOTE =
        "Disconnecting deletes the copy of the token stored "
            + "on this phone. The token itself is removed in "
            + "your Atlassian account, under Security, API "
            + "tokens.";

    @Override protected String screenTitle() { return "Bitbucket"; }
    @Override protected String tokenRecord() { return TOKEN_RECORD; }
    @Override protected String prefsFile() { return PREFS_FILE; }
    @Override protected String loginKey() { return PREF_LOGIN; }
    @Override protected String introText() { return INTRO_TEXT; }
    @Override protected String disconnectNote() { return DISCONNECT_NOTE; }
    @Override protected String connectedPulse() { return "bitbucket_connected"; }
    @Override protected String healthOkPulse() { return "bitbucket_health_ok"; }
    @Override protected String healthFailPulse() { return "bitbucket_health_fail"; }
    @Override protected String disconnectedPulse() { return "bitbucket_disconnected"; }

    @Override protected List<FieldSpec> extraFields() {
        List<FieldSpec> fields = new ArrayList<>();
        fields.add(new FieldSpec(PREF_EMAIL, "Account email", true));
        return fields;
    }

    @Override protected JSONObject callHealth(String token,
            Map<String, String> fields) throws Exception {
        String email = fields.get(PREF_EMAIL);
        String out = Core.nativeBitbucketHealth(
            email == null ? "" : email, token);
        return new JSONObject(out == null ? "" : out);
    }
}
