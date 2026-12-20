package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

/**
 * Shares the debug log through the system chooser: the last step
 * marker plus the diag log from the app files dir, as plain text.
 * This is the one home for that behavior; MainActivity's menu and
 * any later screen call here.
 */
public final class DiagShare {
    private DiagShare() {}

    public static void share(Activity act) {
        String body = "Last step: " + readFile(stepFile(act))
            + "\n\n" + readFile(diagFile(act));
        Intent send = new Intent(Intent.ACTION_SEND);
        send.setType("text/plain");
        send.putExtra(Intent.EXTRA_SUBJECT, "AlphaAide debug log");
        send.putExtra(Intent.EXTRA_TEXT, body);
        act.startActivity(Intent.createChooser(send, "Send debug log"));
    }

    private static File diagFile(Activity act) {
        return new File(act.getFilesDir(), "diag.log");
    }

    private static File stepFile(Activity act) {
        return new File(act.getFilesDir(), "last-step.txt");
    }

    private static String readFile(File f) {
        try {
            return new String(Files.readAllBytes(f.toPath()),
                StandardCharsets.UTF_8).trim();
        } catch (Exception e) {
            return "";
        }
    }
}
