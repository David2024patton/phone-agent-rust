package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.media.projection.MediaProjectionManager;
import android.os.Bundle;

/**
 * The consent door for screen seeing (Phase 8): a translucent
 * activity with no screen of its own whose only job is to run
 * the system's media projection prompt. When a grant already
 * exists for this session it just makes sure the capture
 * helper is running. The result lands in ProjectionHolder
 * (memory only), and the activity finishes on every path.
 */
public class CaptureConsentActivity extends Activity {

    private static final int REQ_CAPTURE = 1;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        if (ProjectionHolder.hasGrant()) {
            ProjectionCaptureService.start(this);
            finish();
            return;
        }
        MediaProjectionManager mpm = (MediaProjectionManager)
            getSystemService(Context.MEDIA_PROJECTION_SERVICE);
        if (mpm == null) {
            diag("screen seeing: the consent prompt could not "
                + "be opened on this phone.");
            finish();
            return;
        }
        startActivityForResult(mpm.createScreenCaptureIntent(),
            REQ_CAPTURE);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode,
                                    Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_CAPTURE) {
            if (resultCode == RESULT_OK && data != null) {
                ProjectionHolder.set(resultCode, data);
                ProjectionCaptureService.start(this);
            } else {
                diag("screen seeing: the go-ahead was refused");
            }
        }
        finish();
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }
}
