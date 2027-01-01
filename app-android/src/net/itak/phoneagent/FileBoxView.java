package net.itak.phoneagent;

import android.content.Context;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.File;

/**
 * The generic file box (0.36.139): any file in a
 * conversation that has no more specific box. The
 * header carries the file's mark, its name, and its
 * kind and size; tapping the box opens the file
 * through the system viewer, and the doors row
 * carries Open and Share. Nothing about a file is
 * invented: a kind the phone cannot name beyond
 * "File" is labeled just that.
 */
public class FileBoxView {

    private final LinearLayout root;
    private final TextView nameView;

    public FileBoxView(Context ctx, File file,
            String displayName, String kindLabel) {
        root = FileBoxShell.card(ctx);
        String name = displayName == null
            || displayName.isEmpty()
            ? file.getName() : displayName;
        String kind = kindLabel == null || kindLabel.isEmpty()
            ? "File" : kindLabel;
        String facts = kind + " · "
            + FileAttach.humanBytes(file.length());
        nameView = FileBoxShell.header(ctx, root,
            R.drawable.ic_file, name, facts);
        root.setOnClickListener(v -> FileDoors.open(ctx, file));
        FileBoxShell.doors(ctx, root, file);
    }

    public View view() {
        return root;
    }

    /** The name view, so find-in-chat can read it. */
    public TextView nameView() {
        return nameView;
    }
}
