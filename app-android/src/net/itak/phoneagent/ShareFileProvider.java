package net.itak.phoneagent;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;

/**
 * Hands the app's own files to other apps (0.36.139):
 * the content box family's open and share doors. A
 * browser opening a site box's page, a system viewer
 * opening a PDF box, a share sheet taking a file box:
 * all of them need a content URI with a read grant,
 * and modern Android refuses file:// URIs for that.
 * No androidx FileProvider ships in this build, so
 * this is the same road written by hand: a provider
 * that serves read-only descriptors for files under
 * the app's own files and cache folders, and nothing
 * else. Every path is canonicalized and checked
 * against those two roots before a descriptor is
 * opened, so a crafted URI cannot reach outside them.
 *
 * URI shape: content://net.itak.phoneagent.share/
 *   <root>/<relative path>, root "files" or "cache".
 */
public class ShareFileProvider extends ContentProvider {

    public static final String AUTHORITY =
        "net.itak.phoneagent.share";

    private static final String ROOT_FILES = "files";
    private static final String ROOT_CACHE = "cache";

    /** The content URI for a file under the app's
     *  files or cache folder, or null when the file
     *  lives anywhere else (the doors then refuse
     *  plainly rather than leaking a path). */
    public static Uri uriFor(Context ctx, File file) {
        if (ctx == null || file == null) return null;
        try {
            String path = file.getCanonicalPath();
            String filesRoot =
                ctx.getFilesDir().getCanonicalPath();
            String cacheRoot =
                ctx.getCacheDir().getCanonicalPath();
            String root;
            String rel;
            if (path.startsWith(filesRoot + File.separator)) {
                root = ROOT_FILES;
                rel = path.substring(filesRoot.length() + 1);
            } else if (path.startsWith(cacheRoot + File.separator)) {
                root = ROOT_CACHE;
                rel = path.substring(cacheRoot.length() + 1);
            } else {
                return null;
            }
            Uri.Builder b = new Uri.Builder()
                .scheme("content")
                .authority(AUTHORITY)
                .appendPath(root);
            for (String part : rel.split("/")) {
                b.appendPath(part);
            }
            return b.build();
        } catch (IOException e) {
            Core.nativeDiag("share provider: uri failed: " + e);
            return null;
        }
    }

    /** The file a URI names, after the same root check
     *  in reverse; null when the URI steps outside. */
    private File resolve(Uri uri) {
        if (getContext() == null) return null;
        java.util.List<String> parts = uri.getPathSegments();
        if (parts.size() < 2) return null;
        File base;
        try {
            if (ROOT_FILES.equals(parts.get(0))) {
                base = getContext().getFilesDir();
            } else if (ROOT_CACHE.equals(parts.get(0))) {
                base = getContext().getCacheDir();
            } else {
                return null;
            }
            File f = base;
            for (int i = 1; i < parts.size(); i++) {
                f = new File(f, parts.get(i));
            }
            String canon = f.getCanonicalPath();
            String root = base.getCanonicalPath();
            if (!canon.startsWith(root + File.separator)) {
                return null;
            }
            return new File(canon);
        } catch (IOException e) {
            return null;
        }
    }

    @Override public boolean onCreate() {
        return true;
    }

    @Override public ParcelFileDescriptor openFile(Uri uri,
            String mode) throws FileNotFoundException {
        if (mode != null && !"r".equals(mode)
                && !"rt".equals(mode) && !"rb".equals(mode)) {
            throw new FileNotFoundException(
                "share provider is read-only");
        }
        File f = resolve(uri);
        if (f == null || !f.isFile()) {
            throw new FileNotFoundException(
                "not a served file: " + uri);
        }
        return ParcelFileDescriptor.open(f,
            ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override public String getType(Uri uri) {
        File f = resolve(uri);
        if (f == null) return "application/octet-stream";
        String ext = ContentBoxes.extensionOf(f.getName());
        String mime = MimeTypeMap.getSingleton()
            .getMimeTypeFromExtension(ext);
        return mime == null ? "application/octet-stream" : mime;
    }

    @Override public Cursor query(Uri uri, String[] projection,
            String selection, String[] selectionArgs,
            String sortOrder) {
        File f = resolve(uri);
        if (f == null || !f.isFile()) return null;
        MatrixCursor cursor = new MatrixCursor(new String[]{
            OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
        cursor.addRow(new Object[]{f.getName(), f.length()});
        return cursor;
    }

    @Override public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override public int delete(Uri uri, String selection,
            String[] selectionArgs) {
        return 0;
    }

    @Override public int update(Uri uri, ContentValues values,
            String selection, String[] selectionArgs) {
        return 0;
    }
}
