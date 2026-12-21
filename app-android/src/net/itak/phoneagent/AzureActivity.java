package net.itak.phoneagent;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The Azure DevOps connector screen: a personal access
 * token door only. The user creates a PAT on the user
 * settings page of their Azure DevOps organization and
 * pastes it here with the organization name. The
 * organization is a plain preference (pref key azure_org);
 * the token lives only in KeyVault under the record
 * "azuredevops". Azure DevOps calls issues work items; the
 * screen says so in plain words.
 */
public class AzureActivity extends ForgeTokenActivity {

    public static final String TOKEN_RECORD = "azuredevops";
    public static final String PREFS_FILE = "azure_connector";
    public static final String PREF_ORG = "azure_org";
    public static final String PREF_LOGIN = "azure_login";

    public static final String INTRO_TEXT =
        "Azure DevOps sign-in here is a personal access "
            + "token door. Create a personal access token on "
            + "the user settings page of your Azure DevOps "
            + "organization (your picture or initials at the "
            + "top right, then Personal access tokens), choose "
            + "its scopes and expiry there, and paste it here "
            + "with your organization name. The app can then "
            + "read your repositories, files, pull requests, "
            + "pipelines, and work items. Azure DevOps calls "
            + "issues work items, so the read tools say work "
            + "items too. This app builds no writing tools.";

    public static final String DISCONNECT_NOTE =
        "Disconnecting deletes the copy of the token stored "
            + "on this phone. The token itself is revoked on "
            + "the Personal access tokens page in your Azure "
            + "DevOps organization settings.";

    @Override protected String screenTitle() { return "Azure DevOps"; }
    @Override protected String tokenRecord() { return TOKEN_RECORD; }
    @Override protected String prefsFile() { return PREFS_FILE; }
    @Override protected String loginKey() { return PREF_LOGIN; }
    @Override protected String introText() { return INTRO_TEXT; }
    @Override protected String disconnectNote() { return DISCONNECT_NOTE; }
    @Override protected String connectedPulse() { return "azure_connected"; }
    @Override protected String healthOkPulse() { return "azure_health_ok"; }
    @Override protected String healthFailPulse() { return "azure_health_fail"; }
    @Override protected String disconnectedPulse() { return "azure_disconnected"; }

    @Override protected List<FieldSpec> extraFields() {
        List<FieldSpec> fields = new ArrayList<>();
        fields.add(new FieldSpec(PREF_ORG, "Organization name", true));
        return fields;
    }

    @Override protected JSONObject callHealth(String token,
            Map<String, String> fields) throws Exception {
        String org = fields.get(PREF_ORG);
        String out = Core.nativeAzureHealth(token,
            org == null ? "" : org);
        return new JSONObject(out == null ? "" : out);
    }
}
