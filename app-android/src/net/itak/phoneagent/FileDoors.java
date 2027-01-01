package net.itak.phoneagent;

import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.webkit.MimeTypeMap;
import android.widget.Toast;

import java.io.File;

/**
 * The open and share doors every file box uses
 * (0.36.139): hand a file to the system's viewer, or
 * to the share sheet, through the ShareFileProvider
 * URI so the receiving app gets a real read grant.
 * A file outside the served roots, or a door no app
 * answers, refuses plainly (a toast and a diag line),
 * never a crash and never a silent nothing.
 */
public final class FileDoors {
    private FileDoors() {}

    /** The mime type a file opens as, by extension. */
    public static String mimeFor(File file) {
        if (file == null) return "application/octet-stream";
        String mime = MimeTypeMap.getSingleton()
            .getMimeTypeFromExtension(
                ContentBoxes.extensionOf(file.getName()));
        return mime == null ? "application/octet-stream" : mime;
    }

    /**
     * Opens the file in whatever app views its kind.
     * Returns true when some app took it. Callers with
     * an in-app fallback (the site box's preview) use
     * the answer to decide whether to show it.
     */
    public static boolean open(Context ctx, File file) {
        return openAs(ctx, file, mimeFor(file));
    }

    /** Opens the file as a named mime type. The site
     *  box opens its cached page as text/html so a
     *  browser, not a download manager, takes it. */
    public static boolean openAs(Context ctx, File file,
            String mime) {
        Uri uri = ShareFileProvider.uriFor(ctx, file);
        if (uri == null) {
            Core.nativeDiag("file doors: file outside the "
                + "served roots, open refused: "
                + (file == null ? "null" : file.getPath()));
            Toast.makeText(ctx, "That file cannot be opened "
                + "from here", Toast.LENGTH_SHORT).show();
            return false;
        }
        Intent view = new Intent(Intent.ACTION_VIEW);
        view.setDataAndType(uri, mime);
        view.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        try {
            ctx.startActivity(view);
            return true;
        } catch (ActivityNotFoundException e) {
            Core.nativeDiag("file doors: no app views "
                + mime + " for " + file.getName());
            Toast.makeText(ctx, "No app on this phone opens "
                + "that kind of file", Toast.LENGTH_SHORT).show();
            return false;
        }
    }

    /** Shares the file through the system share sheet,
     *  the DiagShare shape: a SEND intent with the
     *  provider URI and a read grant for the receiver. */
    public static void share(Context ctx, File file) {
        Uri uri = ShareFileProvider.uriFor(ctx, file);
        if (uri == null) {
            Core.nativeDiag("file doors: file outside the "
                + "served roots, share refused: "
                + (file == null ? "null" : file.getPath()));
            Toast.makeText(ctx, "That file cannot be shared "
                + "from here", Toast.LENGTH_SHORT).show();
            return;
        }
        Intent send = new Intent(Intent.ACTION_SEND);
        send.setType(mimeFor(file));
        send.putExtra(Intent.EXTRA_STREAM, uri);
        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        try {
            ctx.startActivity(
                Intent.createChooser(send, "Share file"));
        } catch (ActivityNotFoundException e) {
            Core.nativeDiag("file doors: no share target for "
                + file.getName());
            Toast.makeText(ctx, "No app on this phone takes "
                + "a shared file", Toast.LENGTH_SHORT).show();
        }
    }
}
