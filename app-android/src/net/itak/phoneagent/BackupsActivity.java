package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * Backups (KG41): the real settings and chat backup and
 * restore screen, replacing the slot. One package, one
 * restore path, through the system file door: Back up
 * builds the package in the Rust core (pa-backup) and
 * writes it to the document the user picks; Restore reads
 * a picked document, shows what a restore would do, and
 * only runs after the user confirms on a dialog that says
 * settings will be replaced and existing chats are kept.
 *
 * The exclusion wording on this screen comes from the
 * named settings (backup_included_note and
 * backup_exclusion_note): what a backup holds, and what
 * it never holds, stated on the surface itself. No
 * credential ever enters a package, so there is nothing
 * to unlock after a restore; the user signs in again
 * where the app asks.
 */
public class BackupsActivity extends Activity {

    private static final int REQ_CREATE_BACKUP = 97;
    private static final int REQ_OPEN_BACKUP = 98;

    /**
     * Read cap for a picked backup file, in bytes. The
     * named setting backup_max_package_bytes in the Rust
     * core is the real gate and re-checks every package;
     * this cap only keeps a hostile or mistaken pick from
     * exhausting memory before the core sees it. It
     * mirrors the setting's default.
     */
    private static final int READ_CAP_BYTES = 268_435_456;

    private TextView status;
    private String pendingBackupText;
    private boolean backupsEnabled = true;
    private String fileExtension = "alpha83backup";
    private String filePrefix = "alpha83-backup";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        TextView back = UiTheme.text(this, UiTheme.TEXT_HEADLINE,
            UiTheme.COLOR_TEXT, false);
        back.setText("<");
        int backPad = UiTheme.dp(this, UiTheme.GAP);
        back.setPadding(0, 0, backPad, 0);
        back.setOnClickListener(v -> finish());
        top.addView(back);
        TextView titleView = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        titleView.setText("Backups");
        top.addView(titleView);
        root.addView(top);

        ScrollView scroll = new ScrollView(this);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        slp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        scroll.setLayoutParams(slp);
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(content);
        root.addView(scroll);

        String included = "";
        String exclusion = "";
        try {
            JSONObject config = new JSONObject(
                Core.nativeBackupConfigJson());
            backupsEnabled = config.optBoolean("enabled", true);
            fileExtension = config.optString("extension",
                fileExtension);
            filePrefix = config.optString("prefix", filePrefix);
            included = config.optString("includedNote", "");
            exclusion = config.optString("exclusionNote", "");
        } catch (Throwable t) {
            Core.nativeDiag("backups: config read failed: "
                + t.getClass().getSimpleName());
        }

        content.addView(noteCard(included), gapLp());
        content.addView(noteCard(exclusion), gapLp());

        status = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        status.setText(backupsEnabled
            ? "No backup has been made from this screen yet."
            : "Backups are turned off in settings.");
        content.addView(status, gapLp());

        TextView backupBtn = pillButton("Back up settings and chats");
        backupBtn.setOnClickListener(v -> startBackup());
        content.addView(backupBtn, gapLp());

        TextView restoreBtn = pillButton("Restore from a backup file");
        restoreBtn.setOnClickListener(v -> startRestorePick());
        content.addView(restoreBtn, gapLp());

        if (!backupsEnabled) {
            backupBtn.setEnabled(false);
            restoreBtn.setEnabled(false);
        }

        setContentView(root);
    }

    private LinearLayout.LayoutParams gapLp() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        return lp;
    }

    private View noteCard(String text) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackgroundColor(UiTheme.COLOR_SURFACE);
        int p = UiTheme.dp(this, UiTheme.PAD_CARD);
        card.setPadding(p, p, p, p);
        TextView body = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        body.setText(text);
        card.addView(body);
        return card;
    }

    private TextView pillButton(String label) {
        TextView btn = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        btn.setText(label);
        btn.setContentDescription(label);
        int h = UiTheme.dp(this, UiTheme.GAP);
        btn.setPadding(h, h, h, h);
        return btn;
    }

    private void showNote(String text) {
        status.setText(text);
    }

    /** Build the package first; only a built package opens
     *  the save door, so a refusal never leaves an empty
     *  file behind. */
    private void startBackup() {
        String out;
        try {
            out = Core.nativeBackupExport(
                System.currentTimeMillis());
        } catch (Throwable t) {
            Core.nativeDiag("backups: export failed: "
                + t.getClass().getSimpleName());
            showNote("The backup could not be made.");
            return;
        }
        JSONObject result = parse(out);
        if (result == null || !result.optBoolean("ok", false)) {
            String error = result == null ? ""
                : result.optString("error", "");
            try { Core.nativePulse("backup.refused"); }
            catch (Throwable ignored) {}
            showNote(error.isEmpty()
                ? "The backup could not be made." : error);
            return;
        }
        pendingBackupText = result.optString("text", "");
        if (pendingBackupText.isEmpty()) {
            showNote("The backup could not be made.");
            return;
        }
        String date = new SimpleDateFormat("yyyy-MM-dd",
            Locale.US).format(new Date());
        Intent create = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        create.addCategory(Intent.CATEGORY_OPENABLE);
        create.setType("application/json");
        create.putExtra(Intent.EXTRA_TITLE,
            filePrefix + "-" + date + "." + fileExtension);
        startActivityForResult(create, REQ_CREATE_BACKUP);
    }

    private void startRestorePick() {
        Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        pick.addCategory(Intent.CATEGORY_OPENABLE);
        pick.setType("*/*");
        startActivityForResult(pick, REQ_OPEN_BACKUP);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode,
                                      Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (resultCode != RESULT_OK || data == null
                || data.getData() == null) {
            pendingBackupText = null;
            return;
        }
        Uri uri = data.getData();
        if (requestCode == REQ_CREATE_BACKUP) {
            writeBackup(uri);
        } else if (requestCode == REQ_OPEN_BACKUP) {
            previewRestore(uri);
        }
    }

    private void writeBackup(Uri uri) {
        String text = pendingBackupText;
        pendingBackupText = null;
        if (text == null) return;
        try (OutputStream out = getContentResolver()
                .openOutputStream(uri, "wt")) {
            if (out == null) {
                showNote("The backup file could not be opened "
                    + "for writing.");
                return;
            }
            out.write(text.getBytes(StandardCharsets.UTF_8));
        } catch (Throwable t) {
            Core.nativeDiag("backups: write failed: "
                + t.getClass().getSimpleName());
            showNote("The backup could not be written to the "
                + "place you picked.");
            return;
        }
        try { Core.nativePulse("backup.export"); }
        catch (Throwable ignored) {}
        showNote("Backup written. Keep the file private: "
            + "anyone who opens it can read your chats.");
        Toast.makeText(this, "Backup written.",
            Toast.LENGTH_SHORT).show();
    }

    /** Read the picked file, preview it in the core, and
     *  only restore after the user confirms what the
     *  preview says. */
    private void previewRestore(final Uri uri) {
        final String text = readUriText(uri);
        if (text == null) {
            showNote("The picked file could not be read. "
                + "Nothing was restored.");
            return;
        }
        String out;
        try {
            out = Core.nativeBackupPreview(text);
        } catch (Throwable t) {
            Core.nativeDiag("backups: preview failed: "
                + t.getClass().getSimpleName());
            showNote("That file could not be read as a backup. "
                + "Nothing was restored.");
            return;
        }
        JSONObject result = parse(out);
        if (result == null || !result.optBoolean("ok", false)) {
            String error = result == null ? ""
                : result.optString("error", "");
            try { Core.nativePulse("backup.refused"); }
            catch (Throwable ignored) {}
            showNote(error.isEmpty()
                ? "That file is not a backup. Nothing was restored."
                : "Restore refused: " + error
                    + " Nothing was restored.");
            return;
        }
        String report = result.optString("report", "");
        new AlertDialog.Builder(this)
            .setTitle("Restore this backup?")
            .setMessage(report + "\n\nRestoring replaces your "
                + "settings with the backup settings. Chats "
                + "already on this phone are kept and are "
                + "never overwritten.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Restore", (dialog, which) ->
                runRestore(text))
            .show();
    }

    private void runRestore(String text) {
        String out;
        try {
            out = Core.nativeBackupRestore(text);
        } catch (Throwable t) {
            Core.nativeDiag("backups: restore failed: "
                + t.getClass().getSimpleName());
            showNote("The restore could not be finished. "
                + "Nothing was changed.");
            return;
        }
        JSONObject result = parse(out);
        if (result == null || !result.optBoolean("ok", false)) {
            String error = result == null ? ""
                : result.optString("error", "");
            try { Core.nativePulse("backup.refused"); }
            catch (Throwable ignored) {}
            showNote(error.isEmpty()
                ? "The restore was refused. Nothing was changed."
                : "Restore refused: " + error
                    + " Nothing was changed.");
            return;
        }
        try { Core.nativePulse("backup.restore"); }
        catch (Throwable ignored) {}
        showNote(result.optString("report", "Restore finished."));
        Toast.makeText(this, "Restore finished.",
            Toast.LENGTH_SHORT).show();
    }

    private String readUriText(Uri uri) {
        try (InputStream in = getContentResolver()
                .openInputStream(uri)) {
            if (in == null) return null;
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[64 * 1024];
            while (true) {
                int n = in.read(buffer);
                if (n < 0) break;
                if (out.size() + n > READ_CAP_BYTES) return null;
                out.write(buffer, 0, n);
            }
            return out.toString("UTF-8");
        } catch (Throwable t) {
            Core.nativeDiag("backups: read failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    private static JSONObject parse(String out) {
        if (out == null || out.trim().isEmpty()) return null;
        try {
            return new JSONObject(out.trim());
        } catch (Throwable t) {
            return null;
        }
    }
}
