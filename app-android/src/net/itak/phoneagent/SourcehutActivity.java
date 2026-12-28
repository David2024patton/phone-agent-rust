package net.itak.phoneagent;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The SourceHut connector screen: a personal access token
 * door, minimal like its family. The user creates a token
 * in the OAuth settings on meta.sr.ht and pastes it here.
 * The family reads the account profile and git
 * repositories only, and the screen says exactly that. The
 * token lives only in KeyVault under the record
 * "sourcehut".
 */
public class SourcehutActivity extends ForgeTokenActivity {

    public static final String TOKEN_RECORD = "sourcehut";
    public static final String PREFS_FILE = "sourcehut_connector";
    public static final String PREF_LOGIN = "sourcehut_login";

    public static final String INTRO_TEXT =
        "SourceHut sign-in here is a personal access token "
            + "door. Create a token in the OAuth settings on "
            + "meta.sr.ht and paste it here. This family reads "
            + "your profile and your git repositories only. "
            + "It has no issue, ticket, or mailing list tools, "
            + "and no writing tools.";

    public static final String DISCONNECT_NOTE =
        "Disconnecting deletes the copy of the token stored "
            + "on this phone. The token itself is removed in "
            + "the OAuth settings on meta.sr.ht.";

    @Override protected String screenTitle() { return "SourceHut"; }
    @Override protected String tokenRecord() { return TOKEN_RECORD; }
    @Override protected String prefsFile() { return PREFS_FILE; }
    @Override protected String loginKey() { return PREF_LOGIN; }
    @Override protected String introText() { return INTRO_TEXT; }
    @Override protected String disconnectNote() { return DISCONNECT_NOTE; }
    @Override protected String connectedPulse() { return "sourcehut_connected"; }
    @Override protected String healthOkPulse() { return "sourcehut_health_ok"; }
    @Override protected String healthFailPulse() { return "sourcehut_health_fail"; }
    @Override protected String disconnectedPulse() { return "sourcehut_disconnected"; }

    @Override protected List<FieldSpec> extraFields() {
        return new ArrayList<>();
    }

    @Override protected JSONObject callHealth(String token,
            Map<String, String> fields) throws Exception {
        String out = Core.nativeSourcehutHealth(token);
        return new JSONObject(out == null ? "" : out);
    }
}
