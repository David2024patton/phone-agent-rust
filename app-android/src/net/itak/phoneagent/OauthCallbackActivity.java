package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;

/**
 * The landing spot for the Forgejo browser sign-in redirect
 * (alphaaide://oauth, declared in the manifest). It stores
 * the returned code, or the error when the instance sent
 * one or the code is missing, in the Forgejo connector
 * preferences and opens ForgejoActivity, which runs the
 * exchange. The code is a one-time sign-in code, not a
 * token; it is deleted by ForgejoActivity as soon as it is
 * read, and it is never logged.
 */
public class OauthCallbackActivity extends Activity {

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Uri data = getIntent() == null ? null : getIntent().getData();
        String code = data == null ? null
            : data.getQueryParameter("code");
        String error = data == null ? null
            : data.getQueryParameter("error");
        if (code != null && !code.isEmpty() && error == null) {
            ForgejoActivity.prefs(this).edit()
                .putString(ForgejoActivity.PREF_OAUTH_CODE, code)
                .remove(ForgejoActivity.PREF_OAUTH_ERROR)
                .apply();
            try { Core.nativeDiag("forgejo: oauth code received"); }
            catch (Throwable ignored) {}
        } else {
            ForgejoActivity.prefs(this).edit()
                .putString(ForgejoActivity.PREF_OAUTH_ERROR,
                    error == null || error.isEmpty() ? "denied" : error)
                .remove(ForgejoActivity.PREF_OAUTH_CODE)
                .apply();
            try { Core.nativeDiag("forgejo: oauth return had no code"); }
            catch (Throwable ignored) {}
        }
        Intent open = new Intent(this, ForgejoActivity.class);
        open.addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP
            | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        startActivity(open);
        finish();
    }
}
